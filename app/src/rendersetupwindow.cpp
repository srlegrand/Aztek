// The Render Setup window (Mantis, Lighting 6.1d3b3): the scene's render setup as a tree on the left (the scene, then
// each setup layer with its collections and overrides in their order) and what the selected item holds on the right.
// It reads the core's "renderSetup" snapshot and changes the setup only through the reference's render setup model in
// Python (maya.app.renderSetup.model), so a change made here is the same undo step a script's call is. Its selection is
// the scene's, through renderSetupSelect, so the Lighting context and scripts see the same thing.
#include "host.h"
#include "icons.h"

#include <QCheckBox>
#include <QColor>
#include <QComboBox>
#include <QDoubleSpinBox>
#include <QFormLayout>
#include <QHBoxLayout>
#include <QHeaderView>
#include <QInputDialog>
#include <QJsonArray>
#include <QJsonDocument>
#include <QKeyEvent>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QMenu>
#include <QPushButton>
#include <QScrollArea>
#include <QSet>
#include <QSignalBlocker>
#include <QSpinBox>
#include <QSplitter>
#include <QToolBar>
#include <QTimer>
#include <QTreeWidget>
#include <QVBoxLayout>

#include <algorithm>
#include <functional>
#include <memory>

namespace az {

namespace {

constexpr int kName = Qt::UserRole;      // the node's name
constexpr int kKind = Qt::UserRole + 1;  // layer, collection, renderSettingsCollection, absOverride, ..., scene

// A Python string literal for any text: JSON's string form is one.
QString pyq(const QString& s) {
    const QByteArray j = QJsonDocument(QJsonArray{s}).toJson(QJsonDocument::Compact);
    return QString::fromUtf8(j.mid(1, j.size() - 2));
}

// Runs a call on the render setup model: `rs` is the renderSetup module, `node(name)` the object for a setup node.
void model(const QString& body) {
    python("import maya.app.renderSetup.model.renderSetup as rs\n"
           "from maya.app.renderSetup.model import utils as _rsu\n"
           "def node(n):\n"
           "    o = _rsu.nameToUserNode(n)\n"
           "    if o is None:\n"
           "        raise RuntimeError('Render Setup: %s is not in the render setup' % n)\n"
           "    return o\n" +
           body + "\n");
}

QString kind_label(const QString& kind) {
    if (kind == "layer") return "Render layer";
    if (kind == "collection") return "Collection";
    if (kind == "renderSettingsCollection") return "Render settings collection";
    if (kind == "lightsCollection") return "Lights collection";
    if (kind == "lightsChildCollection") return "Collection of one light";
    if (kind == "aovCollection") return "AOV collection";
    if (kind == "aovChildCollection") return "Collection of one AOV";
    if (kind == "absOverride") return "Absolute override";
    if (kind == "absUniqueOverride") return "Absolute override of one node";
    if (kind == "relOverride") return "Relative override";
    if (kind == "relUniqueOverride") return "Relative override of one node";
    if (kind == "scene") return "Scene";
    return "Kept from the file";
}

bool is_collection(const QString& kind) {
    return kind == "collection" || kind == "renderSettingsCollection" || kind == "lightsCollection" || kind == "lightsChildCollection" ||
           kind == "aovCollection" || kind == "aovChildCollection";
}
bool is_override(const QString& kind) {
    return kind == "absOverride" || kind == "absUniqueOverride" || kind == "relOverride" || kind == "relUniqueOverride";
}

// A name not yet taken in the scene: base1, base2, ...
QString fresh_name(const QString& base) {
    for (int i = 1; i < 100000; ++i) {
        const QString n = base + QString::number(i);
        if (!ask("objExists", QJsonObject{{"args", QJsonArray{n}}}).toBool()) return n;
    }
    return base;
}

class SetupTree : public QTreeWidget {
public:
    using QTreeWidget::QTreeWidget;
    std::function<void()> on_delete;
    bool editing() const { return state() == QAbstractItemView::EditingState; }
protected:
    void keyPressEvent(QKeyEvent* e) override {
        if ((e->key() == Qt::Key_Delete || e->key() == Qt::Key_Backspace) && state() != QAbstractItemView::EditingState && on_delete) {
            on_delete();
            return;
        }
        QTreeWidget::keyPressEvent(e);
    }
};

class SetupWin : public QWidget {
public:
    using QWidget::QWidget;
    std::function<void()> on_show;
protected:
    void showEvent(QShowEvent* e) override {
        QWidget::showEvent(e);
        if (on_show) on_show();
    }
};

struct Window {
    QWidget* win = nullptr;
    SetupTree* tree = nullptr;
    QScrollArea* props = nullptr;
    QLabel* status = nullptr;
    QByteArray last;               // the snapshot shown
    QByteArray props_for;          // the item the property editor was built for, as JSON
    QSet<QString> collapsed;       // items the user closed, by name
    QHash<QString, QJsonObject> items;
    bool building = false;
    bool pending = false;

    // Rebuilds later, outside the signal that changed the scene: a change made from a row's tick or a button on the
    // property page must not delete that row or button while its own signal is running.
    void schedule(bool force = false) {
        force_next = force_next || force;
        if (pending) return;
        pending = true;
        QTimer::singleShot(0, win, [this] {
            pending = false;
            const bool f = force_next;
            force_next = false;
            if (win->isVisible()) refresh(f);
        });
    }
    bool force_next = false;

    QStringList selected_names() const {
        QStringList out;
        for (auto* it : tree->selectedItems())
            if (it->data(0, kKind).toString() != "scene") out << it->data(0, kName).toString();
        return out;
    }

    QJsonObject current_item() const {
        auto* it = tree->currentItem();
        if (!it || !it->isSelected()) return QJsonObject();
        if (it->data(0, kKind).toString() == "scene") return QJsonObject{{"kind", "scene"}};
        return items.value(it->data(0, kName).toString());
    }

    void add_item(QTreeWidgetItem* parent, const QJsonObject& o) {
        const QString name = o["name"].toString(), kind = o["kind"].toString();
        auto* it = new QTreeWidgetItem(parent);
        items[name] = o;
        it->setText(0, name);
        it->setData(0, kName, name);
        it->setData(0, kKind, kind);
        it->setFlags(it->flags() | Qt::ItemIsEditable);
        QString tip = kind_label(kind);
        if (kind == "layer") {
            it->setCheckState(1, o["visible"].toBool() ? Qt::Checked : Qt::Unchecked);
            it->setToolTip(1, "Visible: the layer the scene shows and renders now");
            it->setCheckState(2, o["renderable"].toBool() ? Qt::Checked : Qt::Unchecked);
            it->setToolTip(2, "Renderable: rendered by a batch render of the layers");
            if (o["legacy"].isNull()) tip += ", drives no render layer";
            QFont f = it->font(0);
            f.setBold(o["visible"].toBool());
            it->setFont(0, f);
        } else {
            it->setCheckState(2, o["on"].toBool() ? Qt::Checked : Qt::Unchecked);
            it->setToolTip(2, "Enabled");
        }
        if (is_collection(kind)) {
            it->setText(3, QString("picks %1").arg(o["picks"].toInt()));
            if (o["selector"].isNull()) it->setText(3, "no selector");
        } else if (is_override(kind)) {
            QString what = o["attribute"].toString();
            if (!o["target"].isNull()) what = o["target"].toString() + "." + what;
            auto text_of = [](const QJsonValue& v) {
                if (v.isBool()) return QString(v.toBool() ? "on" : "off");
                if (v.isDouble()) return QString::number(v.toDouble(), 'g', 6);
                if (v.isString()) return "\"" + v.toString() + "\"";
                if (v.isArray()) {
                    QStringList p;
                    for (const QJsonValue& x : v.toArray()) p << QString::number(x.toDouble(), 'g', 4);
                    return p.join(" ");
                }
                return QString("no value");
            };
            // As the Lighting context says it: intensity = 3.5, intensity × 0.5 + 0.05.
            const QString value = kind.startsWith("rel") ? QString("× %1 + %2").arg(text_of(o["multiply"]), text_of(o["offset"]))
                                                         : "= " + text_of(o["value"]);
            it->setText(3, what.isEmpty() ? QString("no attribute") : what + " " + value);
        } else if (kind == "notApplied") {
            it->setText(3, o["type"].toString() + ", not applied");
        }
        if (!o["enabled"].toBool(true)) {
            for (int c = 0; c < 4; ++c) it->setForeground(c, QColor(128, 128, 128));
            tip += o["on"].toBool() ? ", off above" : ", off";
        }
        if (o["highlighted"].toBool()) {
            // Picks an object renderSetupHighlight named (the Outliner's Find in Render Layers): marked, and shown.
            for (int c = 0; c < 4; ++c) it->setBackground(c, QColor(120, 100, 30));
            tip += ", picks a highlighted object";
            for (auto* up = it->parent(); up; up = up->parent()) collapsed.remove(up->data(0, kName).toString());
        }
        it->setToolTip(0, tip);
        for (const QJsonValue& c : o["children"].toArray()) add_item(it, c.toObject());
        it->setExpanded(!collapsed.contains(name));
        for (auto* up = it->parent(); up && o["highlighted"].toBool(); up = up->parent()) up->setExpanded(true);
    }

    void refresh(bool force = false) {
        const QJsonObject st = query("renderSetup", QString()).toObject();
        const QByteArray now = QJsonDocument(st).toJson(QJsonDocument::Compact);
        if (!force && now == last) return;
        if (tree->editing() && !force) return;
        last = now;
        building = true;
        const QString cur = tree->currentItem() ? tree->currentItem()->data(0, kName).toString() : QString();
        {
            QSignalBlocker b(tree);
            tree->clear();
            items.clear();
            auto* scene = new QTreeWidgetItem(tree);
            scene->setText(0, "Scene");
            scene->setData(0, kKind, "scene");
            scene->setToolTip(0, "The scene outside the render setup's layers: every object, no overrides");
            scene->setCheckState(1, st["sceneVisible"].toBool() ? Qt::Checked : Qt::Unchecked);
            scene->setToolTip(1, "Visible: show the scene outside the setup's layers");
            QFont f = scene->font(0);
            f.setBold(st["sceneVisible"].toBool());
            scene->setFont(0, f);
            for (const QJsonValue& l : st["layers"].toArray()) {
                auto* holder = tree->invisibleRootItem();
                add_item(holder, l.toObject());
            }
            QSet<QString> sel;
            for (const QJsonValue& v : st["selected"].toArray()) sel.insert(v.toString());
            QTreeWidgetItemIterator i(tree);
            for (; *i; ++i) {
                const QString n = (*i)->data(0, kName).toString();
                if (sel.contains(n)) (*i)->setSelected(true);
                if (!n.isEmpty() && n == cur) tree->setCurrentItem(*i, 0, QItemSelectionModel::NoUpdate);
            }
            if (!tree->currentItem() || !tree->currentItem()->isSelected()) {
                for (QTreeWidgetItemIterator j(tree); *j; ++j)
                    if ((*j)->isSelected()) {
                        tree->setCurrentItem(*j, 0, QItemSelectionModel::NoUpdate);
                        break;
                    }
            }
        }
        const int n_layers = st["layers"].toArray().size();
        status->setText(!st["hasSetup"].toBool() ? "No render setup in the scene: Create Render Layer makes one."
                        : n_layers == 0          ? "The render setup has no layers."
                                                 : QString("%1 render layer%2. Visible: %3").arg(n_layers).arg(n_layers == 1 ? "" : "s")
                                                       .arg(st["sceneVisible"].toBool() ? QString("Scene") : st["currentRenderLayer"].toString()));
        building = false;
        show_props();
    }

    // ---- changes, all through the model --------------------------------------------------------------------------

    void create_layer() {
        model(QString("rs.instance().createRenderLayer(%1)").arg(pyq(fresh_name("layer"))));
    }

    void create_collection(const QString& in) {
        model(QString("node(%1).createCollection(%2)").arg(pyq(in), pyq(fresh_name("collection"))));
    }

    void delete_items(const QStringList& names) {
        if (names.isEmpty()) return;
        QStringList lines;
        // Overrides first, then collections, then layers, so a name is not gone before its turn.
        for (const QString& want : {QString("override"), QString("collection"), QString("layer")})
            for (const QString& n : names) {
                const QString k = items.value(n)["kind"].toString();
                const bool take = want == "override" ? is_override(k) : want == "collection" ? is_collection(k) : k == "layer";
                if (!take) continue;
                if (k == "layer") lines << QString("_o = _rsu.nameToUserNode(%1)\nif _o is not None: rs.delete(_o)").arg(pyq(n));
                else if (is_collection(k)) lines << QString("_o = _rsu.nameToUserNode(%1)\nif _o is not None: rs.deleteCollection(_o)").arg(pyq(n));
                else lines << QString("_o = _rsu.nameToUserNode(%1)\nif _o is not None: rs.deleteOverride(_o)").arg(pyq(n));
            }
        if (lines.isEmpty()) return;
        // One undo step for the lot.
        model("import maya.cmds as _c\n_c.undoInfo(openChunk=True, chunkName='renderSetupWindow.delete')\ntry:\n    " +
              lines.join("\n").replace("\n", "\n    ") + "\nfinally:\n    _c.undoInfo(closeChunk=True)");
    }

    void rename(const QString& name, const QString& to) {
        const QString t = to.trimmed();
        if (t.isEmpty() || t == name) return;
        model(QString("node(%1).setName(%2)").arg(pyq(name), pyq(t)));
    }

    void set_visible(const QString& layer) {
        if (layer.isEmpty()) model("rs.instance().switchToLayer(None)");
        else model(QString("rs.instance().switchToLayer(node(%1))").arg(pyq(layer)));
    }

    void set_on(const QString& name, const QString& kind, bool on) {
        const QString b = on ? "True" : "False";
        if (kind == "layer") model(QString("node(%1).setRenderable(%2)").arg(pyq(name), b));
        else model(QString("node(%1).setSelfEnabled(%2)").arg(pyq(name), b));
    }

    void select_in_scene(const QJsonArray& names) {
        exec("select", QJsonObject{{"args", names}, {"replace", true}});
    }

    // An absolute or relative override of an attribute on a collection, from the first object it picks that has the
    // attribute; on the render settings collection the attribute is node.attr.
    void create_override(const QString& coll, bool relative = false) {
        const QString method = relative ? "createRelativeOverride" : "createAbsoluteOverride";
        const QJsonObject c = items.value(coll);
        const bool settings = c["kind"].toString() == "renderSettingsCollection";
        bool ok = false;
        const QString attr = QInputDialog::getText(win, relative ? "Create Relative Override" : "Create Absolute Override",
                                                   settings ? "Node and attribute (defaultResolution.width):" : "Attribute (castsShadows, intensity):",
                                                   QLineEdit::Normal, QString(), &ok).trimmed();
        if (!ok || attr.isEmpty()) return;
        if (settings) {
            const QString node = attr.section('.', 0, 0), a = attr.section('.', 1);
            if (node.isEmpty() || a.isEmpty()) {
                mel(QString("warning \"Render Setup: give the node and the attribute, as defaultResolution.width\";"));
                return;
            }
            model(QString("node(%1).%2(%3, %4)").arg(pyq(coll), method, pyq(node), pyq(a)));
            return;
        }
        for (const QJsonValue& v : c["picked"].toArray()) {
            const QString n = v.toString();
            if (ask("attributeQuery", QJsonObject{{"args", QJsonArray{attr}}, {"node", n}, {"exists", true}}).toBool()) {
                model(QString("node(%1).%2(%3, %4)").arg(pyq(coll), method, pyq(n), pyq(attr)));
                return;
            }
        }
        mel(QString("warning \"Render Setup: nothing %1 picks has an attribute %2\";")
                .arg(coll, QString(attr).replace('\\', "\\\\").replace('"', "\\\"")));
    }

    // ---- the property editor ---------------------------------------------------------------------------------------

    QWidget* row(QWidget* parent, std::initializer_list<QWidget*> ws) {
        auto* w = new QWidget(parent);
        auto* h = new QHBoxLayout(w);
        h->setContentsMargins(0, 0, 0, 0);
        for (QWidget* x : ws) h->addWidget(x);
        h->addStretch(1);
        return w;
    }

    void show_props() {
        const QJsonObject o = current_item();
        const QByteArray key = QJsonDocument(o).toJson(QJsonDocument::Compact) + QByteArray::number(tree->selectedItems().size());
        if (key == props_for && props->widget()) return;
        props_for = key;
        auto* page = new QWidget;
        auto* v = new QVBoxLayout(page);
        auto* form = new QFormLayout;
        v->addLayout(form);
        const QString kind = o["kind"].toString(), name = o["name"].toString();
        auto* title = new QLabel(page);
        QFont tf = title->font();
        tf.setBold(true);
        title->setFont(tf);
        v->insertWidget(0, title);
        if (o.isEmpty()) {
            title->setText(tree->selectedItems().size() > 1 ? QString("%1 items selected").arg(tree->selectedItems().size())
                                                            : QString("Nothing selected"));
            auto* hint = new QLabel("Select a layer, collection or override to see what it holds. Right-click for what can be made.", page);
            hint->setWordWrap(true);
            v->addWidget(hint);
        } else if (kind == "scene") {
            title->setText("Scene");
            auto* hint = new QLabel("Every object, with no overrides: the scene outside the render setup's layers.", page);
            hint->setWordWrap(true);
            v->addWidget(hint);
            auto* show = new QPushButton("Make Visible", page);
            QObject::connect(show, &QPushButton::clicked, page, [this] { set_visible(QString()); });
            v->addWidget(row(page, {show}));
        } else {
            title->setText(kind_label(kind) + ": " + name);
            auto* name_edit = new QLineEdit(name, page);
            QObject::connect(name_edit, &QLineEdit::editingFinished, page, [this, name, name_edit] { rename(name, name_edit->text()); });
            form->addRow("Name", name_edit);
            if (kind == "layer") build_layer(page, form, v, o);
            else if (is_collection(kind)) build_collection(page, form, v, o);
            else if (is_override(kind)) build_override(page, form, v, o);
            else {
                auto* hint = new QLabel(QString("A %1, kept from the file and saved back as it was. Aztek does not apply it yet.").arg(o["type"].toString()), page);
                hint->setWordWrap(true);
                v->addWidget(hint);
            }
        }
        v->addStretch(1);
        if (QWidget* old = props->takeWidget()) {
            for (QWidget* c : old->findChildren<QWidget*>()) c->blockSignals(true);
            old->hide();
            old->deleteLater();
        }
        props->setWidget(page);
    }

    void build_layer(QWidget* page, QFormLayout* form, QVBoxLayout* v, const QJsonObject& o) {
        const QString name = o["name"].toString();
        form->addRow("Render layer", new QLabel(o["legacy"].isNull() ? QString("none") : o["legacy"].toString(), page));
        auto* rend = new QCheckBox("Renderable", page);
        rend->setChecked(o["renderable"].toBool());
        QObject::connect(rend, &QCheckBox::toggled, page, [this, name](bool b) { set_on(name, "layer", b); });
        form->addRow("", rend);
        auto* on = new QCheckBox("Enabled", page);
        on->setChecked(o["on"].toBool());
        QObject::connect(on, &QCheckBox::toggled, page, [this, name](bool b) { set_on(name, "collection", b); });
        form->addRow("", on);
        form->addRow("Collections", new QLabel(QString::number(o["children"].toArray().size()), page));
        auto* show = new QPushButton(o["visible"].toBool() ? "Visible" : "Make Visible", page);
        show->setEnabled(!o["visible"].toBool() && !o["legacy"].isNull());
        QObject::connect(show, &QPushButton::clicked, page, [this, name] { set_visible(name); });
        auto* add = new QPushButton("Create Collection", page);
        QObject::connect(add, &QPushButton::clicked, page, [this, name] { create_collection(name); });
        v->addWidget(row(page, {show, add}));
    }

    void build_collection(QWidget* page, QFormLayout* form, QVBoxLayout* v, const QJsonObject& o) {
        const QString name = o["name"].toString();
        auto* on = new QCheckBox("Enabled", page);
        on->setChecked(o["on"].toBool());
        QObject::connect(on, &QCheckBox::toggled, page, [this, name](bool b) { set_on(name, "collection", b); });
        form->addRow("", on);
        const QJsonValue sel = o["selector"];
        const bool settings = o["kind"].toString() == "renderSettingsCollection";
        if (sel.isNull()) {
            form->addRow("Selector", new QLabel("none: the collection picks nothing", page));
        } else if (sel.toObject().contains("aov")) {
            // A collection of one AOV: the AOV node its selector names.
            const QString was = sel.toObject()["aov"].toString();
            auto* aov = new QLineEdit(was, page);
            aov->setPlaceholderText("the AOV node, aiAOV_diffuse");
            QObject::connect(aov, &QLineEdit::editingFinished, page, [this, name, aov, was] {
                if (aov->text() != was) model(QString("node(%1).getSelector().setAOVNodeName(%2)").arg(pyq(name), pyq(aov->text())));
            });
            form->addRow("AOV", aov);
        } else if (!settings) {
            const QJsonObject s = sel.toObject();
            auto* filter = new QComboBox(page);
            filter->addItems({"All", "Transforms", "Shapes", "Shaders", "Lights"});
            const int f = s["typeFilter"].toInt();
            if (f >= 0 && f <= 4) filter->setCurrentIndex(f);
            else {
                filter->addItem(QString("Unknown (%1)").arg(f));
                filter->setCurrentIndex(5);
            }
            QObject::connect(filter, &QComboBox::activated, page, [this, name](int i) {
                if (i <= 4) model(QString("node(%1).getSelector().setFilterType(%2)").arg(pyq(name)).arg(i));
            });
            form->addRow("Collection Filters", filter);
            auto* pattern = new QLineEdit(s["pattern"].toString(), page);
            pattern->setPlaceholderText("names with * and ?, split by commas; -name leaves out");
            QObject::connect(pattern, &QLineEdit::editingFinished, page, [this, name, pattern, s] {
                if (pattern->text() != s["pattern"].toString())
                    model(QString("node(%1).getSelector().setPattern(%2)").arg(pyq(name), pyq(pattern->text())));
            });
            form->addRow("Include", pattern);
            auto* list = new QListWidget(page);
            list->setSelectionMode(QAbstractItemView::ExtendedSelection);
            for (const QJsonValue& n : s["staticSelection"].toArray()) list->addItem(n.toString());
            list->setMaximumHeight(140);
            form->addRow("Named", list);
            auto* add = new QPushButton("Add", page);
            add->setToolTip("Add the objects selected in the scene");
            QObject::connect(add, &QPushButton::clicked, page, [this, name] {
                QJsonArray objs;
                for (const QJsonValue& x : state()["selection"].toArray()) {
                    const QString n = x.toString().section('.', 0, 0);
                    if (!n.isEmpty() && !items.contains(n)) objs.append(n);
                }
                if (objs.isEmpty()) {
                    mel("warning \"Render Setup: select the objects to add to the collection\";");
                    return;
                }
                const QByteArray j = QJsonDocument(objs).toJson(QJsonDocument::Compact);
                model(QString("node(%1).getSelector().staticSelection.add(%2)").arg(pyq(name), QString::fromUtf8(j)));
            });
            auto* remove = new QPushButton("Remove", page);
            QObject::connect(remove, &QPushButton::clicked, page, [this, name, list] {
                QJsonArray objs;
                for (auto* it : list->selectedItems()) objs.append(it->text());
                if (objs.isEmpty()) return;
                const QByteArray j = QJsonDocument(objs).toJson(QJsonDocument::Compact);
                model(QString("node(%1).getSelector().staticSelection.remove(%2)").arg(pyq(name), QString::fromUtf8(j)));
            });
            form->addRow("", row(page, {add, remove}));
        }
        const int picks = o["picks"].toInt();
        QStringList shown;
        for (const QJsonValue& n : o["picked"].toArray()) shown << n.toString();
        QString text = picks == 0 ? QString("nothing") : shown.mid(0, 12).join(", ");
        if (picks > 12) text += QString(" and %1 more").arg(picks - 12);
        auto* picked = new QLabel(text, page);
        picked->setWordWrap(true);
        form->addRow(QString("Picks %1").arg(picks), picked);
        auto* select = new QPushButton("Select Members", page);
        select->setEnabled(picks > 0);
        const QJsonArray all = o["picked"].toArray();
        QObject::connect(select, &QPushButton::clicked, page, [this, all] { select_in_scene(all); });
        auto* sub = new QPushButton("Create Collection", page);
        sub->setVisible(!settings);
        QObject::connect(sub, &QPushButton::clicked, page, [this, name] { create_collection(name); });
        auto* ov = new QPushButton("Create Absolute Override...", page);
        QObject::connect(ov, &QPushButton::clicked, page, [this, name] { create_override(name); });
        v->addWidget(row(page, {select, sub, ov}));
    }

    // A row editing one of an override's values (a tick, a number, text or three numbers with a swatch), set by the
    // model's method on commit.
    void value_row(QWidget* page, QFormLayout* form, const QString& label, const QJsonValue& val, const QString& type,
                   const QString& name, const QString& method) {
        auto set = [name, method](const QString& py) { model(QString("node(%1).%2(%3)").arg(pyq(name), method, py)); };
        if (val.isBool()) {
            auto* b = new QCheckBox(page);
            b->setChecked(val.toBool());
            QObject::connect(b, &QCheckBox::toggled, page, [set](bool x) { set(x ? "True" : "False"); });
            form->addRow(label, b);
        } else if (val.isDouble()) {
            const double d = val.toDouble();
            auto* spin = new QDoubleSpinBox(page);
            spin->setRange(-1e9, 1e9);
            // A whole-number attribute takes no decimals; a float holding 400 still does.
            spin->setDecimals(type == "int" ? 0 : 4);
            spin->setValue(d);
            spin->setKeyboardTracking(false);
            QObject::connect(spin, &QDoubleSpinBox::editingFinished, page, [set, spin, d] {
                if (spin->value() != d) set(spin->decimals() == 0 ? QString::number(qint64(spin->value())) : QString::number(spin->value(), 'g', 12));
            });
            form->addRow(label, spin);
        } else if (val.isString()) {
            auto* e = new QLineEdit(val.toString(), page);
            QObject::connect(e, &QLineEdit::editingFinished, page, [set, e, val] {
                if (e->text() != val.toString()) set(pyq(e->text()));
            });
            form->addRow(label, e);
        } else if (val.isArray() && val.toArray().size() == 3) {
            const QJsonArray a = val.toArray();
            auto* w = new QWidget(page);
            auto* h = new QHBoxLayout(w);
            h->setContentsMargins(0, 0, 0, 0);
            auto* swatch = new QLabel(w);
            swatch->setFixedSize(28, 18);
            auto clamp = [](double x) { return int(std::clamp(x, 0.0, 1.0) * 255.0 + 0.5); };
            swatch->setStyleSheet(QString("background: rgb(%1,%2,%3); border: 1px solid #222;")
                                      .arg(clamp(a[0].toDouble())).arg(clamp(a[1].toDouble())).arg(clamp(a[2].toDouble())));
            h->addWidget(swatch);
            auto spins = std::make_shared<std::vector<QDoubleSpinBox*>>();
            for (int i = 0; i < 3; ++i) {
                auto* s = new QDoubleSpinBox(w);
                s->setRange(-1e9, 1e9);
                s->setDecimals(3);
                s->setSingleStep(0.05);
                s->setValue(a[i].toDouble());
                s->setKeyboardTracking(false);
                spins->push_back(s);
                h->addWidget(s);
            }
            for (auto* s : *spins)
                QObject::connect(s, &QDoubleSpinBox::editingFinished, page, [set, spins, a] {
                    bool changed = false;
                    QStringList p;
                    for (int i = 0; i < 3; ++i) {
                        changed |= (*spins)[i]->value() != a[i].toDouble();
                        p << QString::number((*spins)[i]->value(), 'g', 12);
                    }
                    if (changed) set("(" + p.join(", ") + ")");
                });
            form->addRow(label, w);
        } else {
            form->addRow(label, new QLabel("none", page));
        }
    }

    void build_override(QWidget* page, QFormLayout* form, QVBoxLayout* v, const QJsonObject& o) {
        const QString name = o["name"].toString();
        auto* on = new QCheckBox("Enabled", page);
        on->setChecked(o["on"].toBool());
        QObject::connect(on, &QCheckBox::toggled, page, [this, name](bool b) { set_on(name, "override", b); });
        form->addRow("", on);
        if (!o["target"].isNull()) form->addRow("Node", new QLabel(o["target"].toString(), page));
        form->addRow("Attribute", new QLabel(o["attribute"].toString().isEmpty() ? QString("none") : o["attribute"].toString(), page));
        if (o["kind"].toString().startsWith("rel")) {
            // value before the layer x multiply + offset
            value_row(page, form, "Multiply", o["multiply"], o["multiplyType"].toString(), name, "setMultiplyVal");
            value_row(page, form, "Offset", o["offset"], o["offsetType"].toString(), name, "setOffsetVal");
        } else {
            value_row(page, form, "Value", o["value"], o["valueType"].toString(), name, "setAttrValue");
        }
        if (!o["target"].isNull()) {
            auto* sel = new QPushButton("Select Node", page);
            const QString t = o["target"].toString();
            QObject::connect(sel, &QPushButton::clicked, page, [this, t] { select_in_scene(QJsonArray{t}); });
            v->addWidget(row(page, {sel}));
        }
    }

    // ---- the tree's menu -------------------------------------------------------------------------------------------

    void context_menu(const QPoint& at) {
        auto* it = tree->itemAt(at);
        QMenu m(win);
        const QString kind = it ? it->data(0, kKind).toString() : QString();
        const QString name = it ? it->data(0, kName).toString() : QString();
        if (!it || kind == "scene") {
            m.addAction("Create Render Layer", win, [this] { create_layer(); });
            if (kind == "scene") m.addAction("Set Visible Layer", win, [this] { set_visible(QString()); });
        } else if (kind == "layer") {
            m.addAction("Create Collection", win, [this, name] { create_collection(name); });
            m.addAction("Create Render Settings Collection", win, [name] { model(QString("node(%1).renderSettingsCollectionInstance()").arg(pyq(name))); });
            m.addSeparator();
            auto* vis = m.addAction("Set Visible Layer", win, [this, name] { set_visible(name); });
            vis->setEnabled(!items.value(name)["visible"].toBool());
        } else if (kind == "collection") {
            m.addAction("Create Collection", win, [this, name] { create_collection(name); });
            m.addAction("Create Absolute Override...", win, [this, name] { create_override(name); });
            m.addAction("Create Relative Override...", win, [this, name] { create_override(name, true); });
            m.addSeparator();
            const QJsonArray picked = items.value(name)["picked"].toArray();
            m.addAction("Select Members", win, [this, picked] { select_in_scene(picked); })->setEnabled(!picked.isEmpty());
        } else if (kind == "renderSettingsCollection") {
            m.addAction("Create Absolute Override...", win, [this, name] { create_override(name); });
            m.addAction("Create Relative Override...", win, [this, name] { create_override(name, true); });
        } else if (kind == "absUniqueOverride" || kind == "relUniqueOverride") {
            const QString t = items.value(name)["target"].toString();
            m.addAction("Select Node", win, [this, t] { select_in_scene(QJsonArray{t}); })->setEnabled(!t.isEmpty());
        }
        if (it && kind != "scene" && kind != "notApplied") {
            m.addSeparator();
            // By name: the tree may be rebuilt while the menu is open, and the row with it.
            m.addAction("Rename", win, [this, name] {
                for (QTreeWidgetItemIterator i(tree); *i; ++i)
                    if ((*i)->data(0, kName).toString() == name) {
                        tree->editItem(*i, 0);
                        return;
                    }
            });
            m.addAction("Delete", win, [this] { delete_items(selected_names()); });
        }
        m.exec(tree->viewport()->mapToGlobal(at));
    }
};

}  // namespace

QWidget* render_setup_window(QWidget* parent) {
    auto* w = new Window;
    auto* win = new SetupWin(parent, editor_window_flags());
    w->win = win;
    win->on_show = [w] { w->schedule(); };
    win->setObjectName("renderSetupWindow");
    win->setWindowTitle("Render Setup");
    win->resize(860, 560);
    QObject::connect(win, &QObject::destroyed, [w] { delete w; });
    auto* v = new QVBoxLayout(win);
    v->setContentsMargins(4, 4, 4, 4);

    auto* bar = new QToolBar(win);
    bar->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
    bar->addAction(icon("layer", 16), "Create Render Layer", win, [w] { w->create_layer(); });
    bar->addSeparator();
    bar->addAction(icon("renderSettings", 16), "Render Settings", win, [] { mel("RenderGlobalsWindow;"); });
    bar->addAction(icon("renderView", 16), "Render View", win, [] { mel("RenderViewWindow;"); });
    v->addWidget(bar);

    auto* split = new QSplitter(Qt::Horizontal, win);
    v->addWidget(split, 1);
    w->tree = new SetupTree(split);
    w->tree->setObjectName("renderSetupTree");
    w->tree->setColumnCount(4);
    w->tree->setHeaderLabels({"Name", "Visible", "On", "Holds"});
    w->tree->header()->setStretchLastSection(true);
    w->tree->header()->setSectionResizeMode(0, QHeaderView::Interactive);
    w->tree->setColumnWidth(0, 220);
    w->tree->setColumnWidth(1, 56);
    w->tree->setColumnWidth(2, 40);
    w->tree->setSelectionMode(QAbstractItemView::ExtendedSelection);
    w->tree->setEditTriggers(QAbstractItemView::EditKeyPressed | QAbstractItemView::DoubleClicked);
    w->tree->setContextMenuPolicy(Qt::CustomContextMenu);
    w->tree->on_delete = [w] { w->delete_items(w->selected_names()); };
    w->props = new QScrollArea(split);
    w->props->setObjectName("renderSetupProperties");
    w->props->setWidgetResizable(true);
    split->setStretchFactor(0, 3);
    split->setStretchFactor(1, 2);
    w->status = new QLabel(win);
    v->addWidget(w->status);

    QObject::connect(w->tree, &QTreeWidget::customContextMenuRequested, win, [w](const QPoint& p) { w->context_menu(p); });
    QObject::connect(w->tree, &QTreeWidget::itemSelectionChanged, win, [w] {
        if (w->building) return;
        QJsonArray names;
        for (const QString& n : w->selected_names()) names.append(n);
        exec("renderSetupSelect", QJsonObject{{"args", names}});
        w->show_props();
    });
    QObject::connect(w->tree, &QTreeWidget::itemChanged, win, [w](QTreeWidgetItem* it, int col) {
        if (w->building) return;
        const QString kind = it->data(0, kKind).toString(), name = it->data(0, kName).toString();
        const bool checked = it->checkState(col) == Qt::Checked;
        if (col == 0 && kind != "scene") w->rename(name, it->text(0));
        else if (col == 1 && kind == "scene") {
            if (checked) w->set_visible(QString());
        } else if (col == 1 && kind == "layer") {
            // One layer is visible at a time: unticking the visible one goes back to the scene.
            w->set_visible(checked ? name : QString());
        } else if (col == 2 && kind != "scene") w->set_on(name, kind, checked);
        w->schedule(true);
    });
    QObject::connect(w->tree, &QTreeWidget::itemCollapsed, win, [w](QTreeWidgetItem* it) { if (!w->building) w->collapsed.insert(it->data(0, kName).toString()); });
    QObject::connect(w->tree, &QTreeWidget::itemExpanded, win, [w](QTreeWidgetItem* it) { if (!w->building) w->collapsed.remove(it->data(0, kName).toString()); });
    QObject::connect(Host::get(), &Host::sceneChanged, win, [w] {
        if (w->win->isVisible()) w->schedule();
    });
    w->refresh(true);
    return win;
}

}  // namespace az
