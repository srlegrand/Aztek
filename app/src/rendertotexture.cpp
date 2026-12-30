// Render to Texture: the dialog over haroldBake and haroldBakeInfo. Every setting lives on the scene's
// haroldBakeSettings node, never in application preferences, and the AOV list is the bake's own, not the aiAOV nodes.
#include "renderui.h"
#include "host.h"
#include "icons.h"
#include "panels.h"

#include <QAbstractItemView>
#include <QBrush>
#include <QCheckBox>
#include <QColor>
#include <QColorDialog>
#include <QComboBox>
#include <QDesktopServices>
#include <QDragEnterEvent>
#include <QDropEvent>
#include <QFileDialog>
#include <QFormLayout>
#include <QGridLayout>
#include <QGroupBox>
#include <QHBoxLayout>
#include <QHeaderView>
#include <QHideEvent>
#include <QInputDialog>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QMap>
#include <QPointer>
#include <QProgressBar>
#include <QPushButton>
#include <QSet>
#include <QSignalBlocker>
#include <QSpinBox>
#include <QStringList>
#include <QTableWidget>
#include <QTimer>
#include <QTreeWidget>
#include <QUrl>
#include <QVBoxLayout>
#include <QVariant>

namespace az {

namespace {

const char* kNode = "haroldBakeSettings";
const char* kDefaultAttributes =
    "baseColor,baseMetalness,baseDiffuseRoughness,specularColor,specularRoughness,specularIOR,coatRoughness,emissionColor,emissionLuminance,geometryOpacity";

QJsonObject one(const QString& a) {
    return QJsonObject{{"args", QJsonArray{a}}};
}

QJsonValue get(const QString& plug) {
    return ask("getAttr", one(plug));
}

void set(const QString& plug, const QJsonValue& v) {
    QJsonObject c{{"args", QJsonArray{plug, v}}};
    if (v.isString()) c["type"] = "string";
    exec("setAttr", c);
}

double number(const QJsonValue& v) {
    if (v.isBool()) return v.toBool() ? 1 : 0;
    if (v.isArray()) return number(v.toArray().at(0));
    return v.toDouble();
}

QStringList split_names(const QString& s) {
    QString t = s;
    t.replace(',', ' ');
    return t.split(' ', Qt::SkipEmptyParts);
}

QString join_names(const QStringList& names) {
    return names.join(',');
}

QStringList formats() {
    return {"exr", "png", "tif", "jpg", "tga"};
}

/// The visible name of a stored DAG path: the last component, without the group chain.
QString short_path_name(const QString& path) {
    const int at = path.lastIndexOf('|');
    return at >= 0 ? path.mid(at + 1) : path;
}

/// A typed name as its full DAG path, when it names exactly one object.
QString resolve_path(const QString& name) {
    const QJsonArray found = ask("ls", QJsonObject{{"args", QJsonArray{name}}, {"long", true}}).toArray();
    return found.size() == 1 ? found.first().toString() : QString();
}

QStringList depths_for(const QString& format) {
    if (format == "exr") return {"16", "32"};
    if (format == "png") return {"8", "16"};
    if (format == "tif") return {"8", "16", "32"};
    return {"8"};
}

QString group_of(const QString& name) {
    if (name.startsWith("transmission")) return "Transmission";
    if (name.startsWith("subsurface")) return "Subsurface";
    if (name.startsWith("specular")) return "Specular";
    if (name.startsWith("emission")) return "Emission";
    if (name.startsWith("geometry")) return "Geometry";
    if (name.startsWith("thinFilm")) return "Thin Film";
    if (name.startsWith("fuzz")) return "Fuzz";
    if (name.startsWith("coat")) return "Coat";
    if (name.startsWith("base")) return "Base";
    return "Other";
}

QMap<QString, QString> parse_pairs(const QString& text) {
    QMap<QString, QString> out;
    for (const QString& item : split_names(text)) {
        int k = item.indexOf('=');
        if (k > 0) out[item.left(k)] = item.mid(k + 1);
    }
    return out;
}

QString pairs_text(const QMap<QString, QString>& pairs) {
    QStringList parts;
    for (auto it = pairs.begin(); it != pairs.end(); ++it) parts << it.key() + "=" + it.value();
    return parts.join(',');
}

void fill_combo(QComboBox* combo, const QStringList& items, const QString& current) {
    QSignalBlocker block(combo);
    combo->clear();
    combo->addItems(items);
    int i = combo->findText(current);
    combo->setCurrentIndex(i >= 0 ? i : 0);
}

struct ObjectRow {
    QString path;
    QString parent;
    QString source_uv;
    int source_index = 0;
    QString target_uv;
    int target_index = 0;
};

/// One level of hierarchy: drops onto a head or onto a child attach to the head; drops on empty space detach a child.
class ObjectTree : public QTreeWidget {
    Q_OBJECT
public:
    explicit ObjectTree(QWidget* parent) : QTreeWidget(parent) {
        setDragEnabled(true);
        setAcceptDrops(true);
        setDropIndicatorShown(true);
        setDragDropMode(QAbstractItemView::InternalMove);
        setSelectionMode(QAbstractItemView::SingleSelection);
        setUniformRowHeights(true);
    }
signals:
    void moveRequested(const QString& path, const QString& newParent);
    void dropRejected(const QString& reason);
protected:
    void dropEvent(QDropEvent* event) override {
        QTreeWidgetItem* dragged = currentItem();
        if (!dragged) {
            event->ignore();
            return;
        }
        const QString path = dragged->data(0, Qt::UserRole).toString();
        const QString from = dragged->parent() ? dragged->parent()->data(0, Qt::UserRole).toString() : QString();
        QTreeWidgetItem* target = itemAt(event->position().toPoint());
        QString to;
        if (!target) {
            if (!dragged->parent()) {
                event->ignore();
                return;
            }
        } else if (target == dragged) {
            event->ignore();
            return;
        } else if (target->parent()) {
            to = target->parent()->data(0, Qt::UserRole).toString();
        } else {
            to = target->data(0, Qt::UserRole).toString();
        }
        if (dragged->childCount() > 0 && !to.isEmpty()) {
            emit dropRejected("Only one level of hierarchy: a head object cannot become a child.");
            event->ignore();
            return;
        }
        if (to == from) {
            event->ignore();
            return;
        }
        event->acceptProposedAction();
        emit moveRequested(path, to);
    }
};

} // namespace

class RenderToTexture : public Panel {
    Q_OBJECT
public:
    explicit RenderToTexture(QWidget* parent) : Panel(parent) {
        setWindowTitle("Render to Texture");
        setObjectName("renderToTextureWindow");
        auto* v = new QVBoxLayout(this);
        auto* columns = new QHBoxLayout();
        auto* left = new QVBoxLayout();

        auto* objects_box = new QGroupBox("Objects", this);
        auto* ov = new QVBoxLayout(objects_box);
        object_tree_ = new ObjectTree(objects_box);
        object_tree_->setColumnCount(3);
        object_tree_->setHeaderLabels({"Object", "Source UV", "Target UV"});
        object_tree_->header()->setSectionResizeMode(0, QHeaderView::Stretch);
        object_tree_->header()->setSectionResizeMode(1, QHeaderView::ResizeToContents);
        object_tree_->header()->setSectionResizeMode(2, QHeaderView::ResizeToContents);
        object_tree_->setSelectionBehavior(QAbstractItemView::SelectRows);
        object_tree_->setMinimumHeight(150);
        ov->addWidget(object_tree_);
        auto* ob = new QHBoxLayout();
        auto* add = new QPushButton("Add...", objects_box);
        auto* use = new QPushButton("Use Selection", objects_box);
        auto* remove = new QPushButton("Remove", objects_box);
        ob->addWidget(add);
        ob->addWidget(use);
        ob->addWidget(remove);
        ob->addStretch(1);
        ov->addLayout(ob);
        consolidated_ = new QCheckBox("Consolidated baking", objects_box);
        consolidated_->setToolTip("Bake a head object and its children into one image per pass per compartment.");
        ov->addWidget(consolidated_);
        auto* compat = new QHBoxLayout();
        compat_status_ = new QLabel("", objects_box);
        compat_status_->setWordWrap(true);
        compat_refresh_ = new QPushButton(objects_box);
        compat_refresh_->setIcon(icon("bakeRefresh", 16));
        compat_refresh_->setFixedSize(24, 24);
        compat_refresh_->setToolTip("Re-run the UV compatibility check on all compartments.");
        compat->addWidget(compat_status_, 1);
        compat->addWidget(compat_refresh_);
        compat_row_ = new QWidget(objects_box);
        compat_row_->setLayout(compat);
        ov->addWidget(compat_row_);
        auto* unavailable = new QHBoxLayout();
        auto* cage = new QCheckBox("Use cage", objects_box);
        cage->setEnabled(false);
        cage->setToolTip("Not implemented yet");
        auto* link_editor = new QPushButton("UV Link Editor...", objects_box);
        link_editor->setEnabled(false);
        link_editor->setToolTip("Not implemented yet");
        unavailable->addWidget(cage);
        unavailable->addWidget(link_editor);
        unavailable->addStretch(1);
        compat_row_->setVisible(false);
        ov->addLayout(unavailable);
        left->addWidget(objects_box);

        auto* passes_box = new QGroupBox("Passes", this);
        auto* pv = new QVBoxLayout(passes_box);
        auto* top = new QHBoxLayout();
        beauty_ = new QCheckBox("Beauty", passes_box);
        beauty_->setChecked(true);
        beauty_->setToolTip("Write the shaded beauty pass; checked by default.");
        top->addWidget(beauty_);
        top->addStretch(1);
        search_ = new QLineEdit(passes_box);
        search_->setPlaceholderText("Search attributes");
        top->addWidget(search_, 1);
        pv->addLayout(top);
        auto* split = new QHBoxLayout();
        auto* aov_col = new QVBoxLayout();
        aov_col->addWidget(new QLabel("AOVs", passes_box));
        aovs_ = new QListWidget(passes_box);
        aovs_->setMinimumWidth(180);
        aov_col->addWidget(aovs_, 1);
        auto* attribute_col = new QVBoxLayout();
        attribute_col->addWidget(new QLabel("OpenPBR attributes", passes_box));
        attributes_ = new QTreeWidget(passes_box);
        attributes_->setHeaderLabel("Attribute");
        attributes_->setUniformRowHeights(true);
        attributes_->setMinimumWidth(260);
        attribute_col->addWidget(attributes_, 1);
        split->addLayout(aov_col, 1);
        split->addLayout(attribute_col, 1);
        pv->addLayout(split, 1);
        auto* pb = new QHBoxLayout();
        auto* all = new QPushButton("Select All", passes_box);
        auto* none = new QPushButton("Select None", passes_box);
        pb->addWidget(all);
        pb->addWidget(none);
        pb->addStretch(1);
        pv->addLayout(pb);
        passes_box->setMinimumHeight(290);
        left->addWidget(passes_box, 1);

        auto* format_box = new QGroupBox("Format and depth", this);
        auto* fv = new QVBoxLayout(format_box);
        auto* global = new QHBoxLayout();
        global_format_ = new QComboBox(format_box);
        global_format_->addItems(formats());
        global_depth_ = new QComboBox(format_box);
        global->addWidget(new QLabel("Global format", format_box));
        global->addWidget(global_format_);
        global->addSpacing(12);
        global->addWidget(new QLabel("Global depth", format_box));
        global->addWidget(global_depth_);
        global->addStretch(1);
        fv->addLayout(global);
        pass_table_ = new QTableWidget(0, 5, format_box);
        pass_table_->setHorizontalHeaderLabels({"Pass", "Format", "Depth", "Source UV", "Target UV"});
        pass_table_->horizontalHeader()->setStretchLastSection(true);
        pass_table_->setSelectionBehavior(QAbstractItemView::SelectRows);
        pass_table_->setMinimumHeight(120);
        fv->addWidget(pass_table_);
        left->addWidget(format_box);
        columns->addLayout(left, 1);

        auto* settings = new QGroupBox("Settings", this);
        auto* grid = new QGridLayout(settings);
        grid->setHorizontalSpacing(8);
        grid->setVerticalSpacing(7);
        grid->setColumnStretch(1, 1);
        int row = 0;
        folder_ = new QLineEdit(settings);
        auto* browse = new QPushButton("...", settings);
        browse->setFixedWidth(34);
        browse->setToolTip("Choose the output folder");
        auto* folder_row = new QHBoxLayout();
        folder_row->addWidget(folder_, 1);
        folder_row->addWidget(browse);
        grid->addWidget(new QLabel("Folder", settings), row, 0);
        grid->addLayout(folder_row, row, 1);
        ++row;
        name_ = new QLineEdit(settings);
        grid->addWidget(new QLabel("Name prefix", settings), row, 0);
        grid->addWidget(name_, row, 1);
        ++row;
        width_ = new QSpinBox(settings);
        height_ = new QSpinBox(settings);
        for (QSpinBox* box : {width_, height_}) {
            box->setRange(1, 1000000);
            box->setMaximumWidth(88);
        }
        auto* resolution = new QHBoxLayout();
        resolution->addWidget(width_);
        resolution->addWidget(new QLabel("x", settings));
        resolution->addWidget(height_);
        resolution->addStretch(1);
        grid->addWidget(new QLabel("Resolution", settings), row, 0);
        grid->addLayout(resolution, row, 1);
        ++row;
        samples_ = new QSpinBox(settings);
        aa_ = new QSpinBox(settings);
        padding_ = new QSpinBox(settings);
        samples_->setRange(1, 1000000);
        samples_->setToolTip("Total path samples per texel, shared across the AA coverage subpixels.");
        aa_->setRange(1, 4);
        aa_->setSingleStep(3);
        aa_->setToolTip("Coverage subpixels per texel: 1 or 4 for a 2x2 stratified grid.");
        padding_->setRange(0, 1024);
        for (QSpinBox* box : {samples_, aa_, padding_}) box->setMaximumWidth(64);
        auto* sampling = new QHBoxLayout();
        sampling->addWidget(samples_);
        sampling->addWidget(new QLabel("AA", settings));
        sampling->addWidget(aa_);
        sampling->addWidget(new QLabel("Padding", settings));
        sampling->addWidget(padding_);
        sampling->addStretch(1);
        grid->addWidget(new QLabel("Samples", settings), row, 0);
        grid->addLayout(sampling, row, 1);
        ++row;
        view_ = new QComboBox(settings);
        view_->addItems({"normal", "camera"});
        grid->addWidget(new QLabel("View", settings), row, 0);
        grid->addWidget(view_, row, 1);
        ++row;
        background_ = new QPushButton(settings);
        background_->setMinimumHeight(28);
        background_color_ = QColor(0, 0, 0, 0);
        update_background_button();
        grid->addWidget(new QLabel("Background", settings), row, 0);
        grid->addWidget(background_, row, 1);
        ++row;
        isolate_ = new QCheckBox("Isolate geometry", settings);
        isolate_->setToolTip("Remove the contribution of surrounding geometry; keep lights, IBL, sky and atmosphere.");
        merge_ = new QCheckBox("Merge passes", settings);
        merge_->setToolTip("Write one EXR per object with every pass as channels.");
        auto* checks = new QHBoxLayout();
        checks->addWidget(isolate_);
        checks->addWidget(merge_);
        checks->addStretch(1);
        grid->addLayout(checks, row, 0, 1, 2);
        grid->setRowStretch(row + 1, 1);
        settings->setMinimumWidth(390);
        settings->setMaximumWidth(450);
        columns->addWidget(settings, 0);
        v->addLayout(columns, 1);

        auto* bottom = new QHBoxLayout();
        bake_ = new QPushButton("Bake", this);
        cancel_ = new QPushButton("Cancel", this);
        cancel_->setEnabled(false);
        open_ = new QPushButton("Open Folder", this);
        bottom->addWidget(bake_);
        bottom->addWidget(cancel_);
        bottom->addWidget(open_);
        bottom->addStretch(1);
        v->addLayout(bottom);
        progress_ = new QProgressBar(this);
        progress_->setRange(0, 100);
        progress_->setValue(0);
        v->addWidget(progress_);
        status_ = new QLabel("Idle", this);
        status_->setWordWrap(true);
        v->addWidget(status_);
        warnings_ = new QListWidget(this);
        warnings_->setMaximumHeight(90);
        v->addWidget(warnings_);

        connect(add, &QPushButton::clicked, this, &RenderToTexture::add_object);
        connect(use, &QPushButton::clicked, this, &RenderToTexture::use_selection);
        connect(remove, &QPushButton::clicked, this, &RenderToTexture::remove_object);
        connect(browse, &QPushButton::clicked, this, [this] {
            const QString chosen = QFileDialog::getExistingDirectory(this, "Output folder", folder_->text());
            if (!chosen.isEmpty()) folder_->setText(chosen);
        });
        connect(background_, &QPushButton::clicked, this, &RenderToTexture::pick_background);
        connect(search_, &QLineEdit::textChanged, this, &RenderToTexture::filter_attributes);
        connect(all, &QPushButton::clicked, this, [this] { set_all(true); });
        connect(none, &QPushButton::clicked, this, [this] { set_all(false); });
        connect(global_format_, &QComboBox::currentTextChanged, this, &RenderToTexture::global_format_changed);
        connect(beauty_, &QCheckBox::toggled, this, &RenderToTexture::rebuild_passes);
        connect(consolidated_, &QCheckBox::toggled, this, [this](bool on) {
            compat_row_->setVisible(on);
            if (!loading_ && on) run_compatibility_check();
            else if (!loading_) compat_status_->clear();
            update_bake_enabled();
        });
        connect(compat_refresh_, &QPushButton::clicked, this, &RenderToTexture::run_compatibility_check);
        connect(object_tree_, &ObjectTree::moveRequested, this, &RenderToTexture::move_object);
        connect(object_tree_, &ObjectTree::dropRejected, this, [this](const QString& reason) { status_->setText(reason); });
        connect(bake_, &QPushButton::clicked, this, &RenderToTexture::bake);
        connect(cancel_, &QPushButton::clicked, this, [this] { exec("haroldBake", QJsonObject{{"cancel", true}}); });
        connect(open_, &QPushButton::clicked, this, &RenderToTexture::open_folder);
        connect(aovs_, &QListWidget::itemChanged, this, &RenderToTexture::rebuild_passes);
        connect(attributes_, &QTreeWidget::itemChanged, this, &RenderToTexture::rebuild_passes);
        timer_ = new QTimer(this);
        connect(timer_, &QTimer::timeout, this, &RenderToTexture::poll);
        resize(1180, 800);
    }

protected:
    void refresh() override {
        if (loaded_) return;
        load();
        loaded_ = true;
    }
    void hideEvent(QHideEvent*) override {
        if (loaded_) save();
    }

private:
    void load() {
        loading_ = true;
        QString objects = get(QString(kNode) + ".objects").toString();
        saved_aovs_ = split_names(get(QString(kNode) + ".aovs").toString());
        saved_attributes_ = split_names(get(QString(kNode) + ".attributes").toString());
        pass_format_ = parse_pairs(get(QString(kNode) + ".passFormat").toString());
        pass_depth_ = parse_pairs(get(QString(kNode) + ".passDepth").toString());
        pass_uv_source_ = parse_pairs(get(QString(kNode) + ".passUvSource").toString());
        pass_uv_target_ = parse_pairs(get(QString(kNode) + ".passUvTarget").toString());
        folder_->setText(get(QString(kNode) + ".folder").toString());
        name_->setText(get(QString(kNode) + ".name").toString());
        set_background_text(get(QString(kNode) + ".background").toString());
        width_->setValue(int(number(get(QString(kNode) + ".width"))));
        height_->setValue(int(number(get(QString(kNode) + ".height"))));
        samples_->setValue(int(number(get(QString(kNode) + ".samples"))));
        aa_->setValue(int(number(get(QString(kNode) + ".aa"))));
        padding_->setValue(int(number(get(QString(kNode) + ".padding"))));
        view_->setCurrentIndex(int(number(get(QString(kNode) + ".view"))));
        isolate_->setChecked(number(get(QString(kNode) + ".isolate")) != 0);
        merge_->setChecked(number(get(QString(kNode) + ".mergePasses")) != 0);
        QJsonValue beauty = get(QString(kNode) + ".beauty");
        beauty_->setChecked(beauty.isNull() ? true : number(beauty) != 0);
        consolidated_->setChecked(number(get(QString(kNode) + ".consolidated")) != 0);
        compat_row_->setVisible(consolidated_->isChecked());
        fill_combo(global_format_, formats(), get(QString(kNode) + ".format").toString());
        fill_combo(global_depth_, depths_for(global_format_->currentText()), QString::number(int(number(get(QString(kNode) + ".depth")))));

        QVector<ObjectRow> rows;
        QJsonDocument doc = QJsonDocument::fromJson(objects.toUtf8());
        if (doc.isArray()) {
            for (const QJsonValue& value : doc.array()) {
                QJsonObject o = value.toObject();
                QString path = o["path"].toString();
                const QString stored = o["name"].toString();
                if (path.isEmpty() && !stored.isEmpty()) {
                    const QString resolved = resolve_path(stored);
                    path = resolved.isEmpty() ? stored : resolved;
                }
                ObjectRow r;
                r.path = path;
                r.parent = o["parent"].toString();
                r.target_uv = o["uvSet"].toString();
                r.target_index = o["uvIndex"].toInt();
                r.source_uv = o["sourceUvSet"].toString();
                r.source_index = o["sourceUvIndex"].toInt();
                rows.append(r);
            }
        }
        rebuild_object_tree(rows);
        refresh_info();
        loading_ = false;
        rebuild_passes();
        update_global_depths();
        if (consolidated_->isChecked()) run_compatibility_check();
    }

    void save() {
        if (loading_) return;
        QJsonArray objects;
        for (const ObjectRow& r : collect_rows()) {
            if (r.path.isEmpty()) continue;
            QJsonObject o{{"path", r.path}, {"uvSet", r.target_uv}, {"uvIndex", r.target_index},
                          {"sourceUvSet", r.source_uv}, {"sourceUvIndex", r.source_index}};
            if (!r.parent.isEmpty()) o["parent"] = r.parent;
            objects.append(o);
        }
        set(QString(kNode) + ".objects", QString::fromUtf8(QJsonDocument(objects).toJson(QJsonDocument::Compact)));
        set(QString(kNode) + ".beauty", beauty_->isChecked());
        set(QString(kNode) + ".consolidated", consolidated_->isChecked());
        set(QString(kNode) + ".aovs", join_names(selected_aovs()));
        set(QString(kNode) + ".attributes", join_names(selected_attributes()));
        set(QString(kNode) + ".passFormat", pairs_text(pass_format_));
        set(QString(kNode) + ".passDepth", pairs_text(pass_depth_));
        set(QString(kNode) + ".passUvSource", pairs_text(pass_uv_source_));
        set(QString(kNode) + ".passUvTarget", pairs_text(pass_uv_target_));
        set(QString(kNode) + ".folder", folder_->text());
        set(QString(kNode) + ".name", name_->text());
        set(QString(kNode) + ".background", background_text());
        set(QString(kNode) + ".width", width_->value());
        set(QString(kNode) + ".height", height_->value());
        set(QString(kNode) + ".samples", samples_->value());
        set(QString(kNode) + ".aa", aa_->value());
        set(QString(kNode) + ".padding", padding_->value());
        set(QString(kNode) + ".view", view_->currentIndex());
        set(QString(kNode) + ".isolate", isolate_->isChecked());
        set(QString(kNode) + ".mergePasses", merge_->isChecked());
        set(QString(kNode) + ".format", global_format_->currentText());
        set(QString(kNode) + ".depth", global_depth_->currentText().toInt());
    }

    QVector<ObjectRow> collect_rows() const {
        QVector<ObjectRow> rows;
        for (int i = 0; i < object_tree_->topLevelItemCount(); ++i) {
            QTreeWidgetItem* top = object_tree_->topLevelItem(i);
            ObjectRow r = row_of(top, QString());
            rows.append(r);
            for (int k = 0; k < top->childCount(); ++k) {
                QTreeWidgetItem* child = top->child(k);
                ObjectRow cr = row_of(child, r.path);
                // Children inherit the compartment's UV rule from their head.
                cr.source_uv = r.source_uv;
                cr.source_index = r.source_index;
                cr.target_uv = r.target_uv;
                cr.target_index = r.target_index;
                rows.append(cr);
            }
        }
        return rows;
    }

    ObjectRow row_of(QTreeWidgetItem* item, const QString& parent) const {
        ObjectRow r;
        r.path = item->data(0, Qt::UserRole).toString();
        r.parent = parent;
        r.source_uv = item->data(1, Qt::UserRole).toString();
        r.source_index = item->data(1, Qt::UserRole + 1).toInt();
        r.target_uv = item->data(2, Qt::UserRole).toString();
        r.target_index = item->data(2, Qt::UserRole + 1).toInt();
        if (!item->parent()) {
            auto* src = qobject_cast<QComboBox*>(object_tree_->itemWidget(item, 1));
            auto* tgt = qobject_cast<QComboBox*>(object_tree_->itemWidget(item, 2));
            if (src && !src->currentText().isEmpty()) {
                r.source_uv = src->currentText();
                r.source_index = src->currentIndex();
            }
            if (tgt && !tgt->currentText().isEmpty()) {
                r.target_uv = tgt->currentText();
                r.target_index = tgt->currentIndex();
            }
        }
        return r;
    }

    void rebuild_object_tree(const QVector<ObjectRow>& rows) {
        QSignalBlocker block(object_tree_);
        object_tree_->clear();
        QMap<QString, QTreeWidgetItem*> tops;
        for (const ObjectRow& r : rows) {
            if (!r.parent.isEmpty()) continue;
            auto* item = new QTreeWidgetItem();
            object_tree_->addTopLevelItem(item);
            fill_tree_item(item, r, QString());
            tops.insert(r.path, item);
        }
        for (const ObjectRow& r : rows) {
            if (r.parent.isEmpty()) continue;
            QTreeWidgetItem* parent = tops.value(r.parent);
            if (!parent) continue;
            auto* item = new QTreeWidgetItem();
            parent->addChild(item);
            fill_tree_item(item, r, r.parent);
        }
        object_tree_->expandAll();
        update_bake_enabled();
    }

    void fill_tree_item(QTreeWidgetItem* item, const ObjectRow& r, const QString& parent) {
        item->setText(0, short_path_name(r.path));
        item->setData(0, Qt::UserRole, r.path);
        item->setToolTip(0, r.path);
        const bool exists = r.path.isEmpty() || ask("objExists", one(r.path)).toBool();
        if (!exists) {
            item->setBackground(0, QColor(170, 40, 40));
            item->setForeground(0, QBrush(Qt::white));
            item->setToolTip(0, QString("The object stored here no longer exists:\n%1").arg(r.path));
        }
        const QStringList sets = uv_sets_.value(r.path, QStringList{r.target_uv, r.source_uv});
        const QString src = r.source_uv.isEmpty() ? r.target_uv : r.source_uv;
        const QString tgt = r.target_uv.isEmpty() ? (sets.isEmpty() ? QString() : sets.first()) : r.target_uv;
        item->setData(1, Qt::UserRole, src);
        item->setData(1, Qt::UserRole + 1, r.source_index);
        item->setData(2, Qt::UserRole, tgt);
        item->setData(2, Qt::UserRole + 1, r.target_index);
        if (parent.isEmpty()) {
            auto* src_combo = new QComboBox(object_tree_);
            src_combo->addItems(sets);
            fill_combo(src_combo, sets, src);
            auto* tgt_combo = new QComboBox(object_tree_);
            tgt_combo->addItems(sets);
            fill_combo(tgt_combo, sets, tgt);
            src_combo->setToolTip("UV set whose coordinates are used to evaluate shading, AOVs and attributes.");
            tgt_combo->setToolTip("UV set that lays out the output image, coverage, alpha and padding.");
            object_tree_->setItemWidget(item, 1, src_combo);
            object_tree_->setItemWidget(item, 2, tgt_combo);
            connect(src_combo, &QComboBox::currentTextChanged, this, [this, item, src_combo] {
                if (loading_) return;
                item->setData(1, Qt::UserRole, src_combo->currentText());
                item->setData(1, Qt::UserRole + 1, src_combo->currentIndex());
                on_compartment_uv_changed(item);
            });
            connect(tgt_combo, &QComboBox::currentTextChanged, this, [this, item, tgt_combo] {
                if (loading_) return;
                item->setData(2, Qt::UserRole, tgt_combo->currentText());
                item->setData(2, Qt::UserRole + 1, tgt_combo->currentIndex());
                on_compartment_uv_changed(item);
            });
        } else {
            auto* src_label = new QLabel(src.isEmpty() ? "Inherited" : src, object_tree_);
            auto* tgt_label = new QLabel(tgt.isEmpty() ? "Inherited" : tgt, object_tree_);
            src_label->setEnabled(false);
            tgt_label->setEnabled(false);
            object_tree_->setItemWidget(item, 1, src_label);
            object_tree_->setItemWidget(item, 2, tgt_label);
        }
    }

    void on_compartment_uv_changed(QTreeWidgetItem* item) {
        if (!item || item->parent()) return;
        const QString src = item->data(1, Qt::UserRole).toString();
        const QString tgt = item->data(2, Qt::UserRole).toString();
        for (int k = 0; k < item->childCount(); ++k) {
            QTreeWidgetItem* child = item->child(k);
            child->setData(1, Qt::UserRole, src);
            child->setData(2, Qt::UserRole, tgt);
            qobject_cast<QLabel*>(object_tree_->itemWidget(child, 1))->setText(src.isEmpty() ? "Inherited" : src);
            qobject_cast<QLabel*>(object_tree_->itemWidget(child, 2))->setText(tgt.isEmpty() ? "Inherited" : tgt);
        }
        if (consolidated_->isChecked()) run_compatibility_check();
    }

    QString objects_text() const {
        QStringList rows;
        for (const ObjectRow& r : collect_rows()) {
            if (r.path.isEmpty()) continue;
            if (r.parent.isEmpty()) {
                rows << QString("%1:%2>%3").arg(r.path, r.source_uv.isEmpty() ? r.target_uv : r.source_uv, r.target_uv);
            } else if (r.source_uv != r.target_uv) {
                rows << QString("%1:%2>%3").arg(r.path, r.source_uv, r.target_uv);
            } else {
                rows << r.path;
            }
        }
        return rows.join(' ');
    }

    QStringList available_uv_sets() const {
        QSet<QString> all;
        for (auto it = uv_sets_.constBegin(); it != uv_sets_.constEnd(); ++it) {
            for (const QString& s : it.value()) all.insert(s);
        }
        QStringList list = all.values();
        list.sort();
        return list;
    }

    void refresh_info() {
        QJsonObject call;
        QString objects = objects_text();
        if (!objects.isEmpty()) call["objects"] = objects;
        QJsonObject info = ask("haroldBakeInfo", call).toObject();
        uv_sets_.clear();
        for (const QJsonValue& value : info["objects"].toArray()) {
            QJsonObject o = value.toObject();
            QStringList sets;
            for (const QJsonValue& s : o["uvSets"].toArray()) sets << s.toString();
            if (!sets.isEmpty()) {
                const QString full = o["name"].toString();
                uv_sets_[full.isEmpty() ? o["path"].toString() : full] = sets;
            }
        }
        QSignalBlocker block_aovs(aovs_);
        QSignalBlocker block_attrs(attributes_);
        aovs_->clear();
        for (const QJsonValue& value : info["aovs"].toArray()) {
            QString name = value.toString();
            auto* item = new QListWidgetItem(name, aovs_);
            item->setFlags(item->flags() | Qt::ItemIsUserCheckable);
            item->setCheckState(saved_aovs_.contains(name) ? Qt::Checked : Qt::Unchecked);
        }
        attributes_->clear();
        QMap<QString, QTreeWidgetItem*> groups;
        for (const QJsonValue& value : info["attributes"].toArray()) {
            QString name = value.toString();
            QString group = group_of(name);
            QTreeWidgetItem* parent = groups.value(group);
            if (!parent) {
                parent = new QTreeWidgetItem(attributes_, QStringList{group});
                parent->setFlags(Qt::ItemIsEnabled);
                groups.insert(group, parent);
            }
            auto* item = new QTreeWidgetItem(parent, QStringList{name});
            item->setFlags(item->flags() | Qt::ItemIsUserCheckable);
            item->setCheckState(0, saved_attributes_.contains(name) ? Qt::Checked : Qt::Unchecked);
        }
        attributes_->expandAll();
        rebuild_object_tree(collect_rows());
    }

    QStringList selected_aovs() const {
        QStringList out;
        for (int i = 0; i < aovs_->count(); ++i) {
            if (aovs_->item(i)->checkState() == Qt::Checked) out << aovs_->item(i)->text();
        }
        return out;
    }

    QStringList selected_attributes() const {
        QStringList out;
        for (int i = 0; i < attributes_->topLevelItemCount(); ++i) {
            QTreeWidgetItem* group = attributes_->topLevelItem(i);
            for (int k = 0; k < group->childCount(); ++k) {
                QTreeWidgetItem* item = group->child(k);
                if (item->checkState(0) == Qt::Checked) out << item->text(0);
            }
        }
        return out;
    }

    void rebuild_passes() {
        if (loading_) return;
        QStringList passes;
        if (beauty_->isChecked()) passes << "beauty";
        passes << selected_aovs();
        passes << selected_attributes();
        QSignalBlocker block(pass_table_);
        pass_table_->setRowCount(0);
        const QStringList uv_sets = available_uv_sets();
        for (const QString& pass : passes) {
            int row = pass_table_->rowCount();
            pass_table_->insertRow(row);
            auto* name = new QTableWidgetItem(pass);
            name->setFlags(name->flags() & ~Qt::ItemIsEditable);
            pass_table_->setItem(row, 0, name);
            auto* format = new QComboBox(pass_table_);
            format->addItem("Use global");
            format->addItems(formats());
            QString saved_format = pass_format_.value(pass, "Use global");
            format->setCurrentIndex(qMax(0, format->findText(saved_format)));
            auto* depth = new QComboBox(pass_table_);
            pass_table_->setCellWidget(row, 1, format);
            pass_table_->setCellWidget(row, 2, depth);
            QString effective = format->currentText() == "Use global" ? global_format_->currentText() : format->currentText();
            update_depth_combo(depth, effective, pass_depth_.value(pass, "Use global"));
            connect(format, &QComboBox::currentTextChanged, this, [this, pass, depth](const QString& text) {
                if (text == "Use global") pass_format_.remove(pass); else pass_format_[pass] = text;
                QString fmt = text == "Use global" ? global_format_->currentText() : text;
                update_depth_combo(depth, fmt, pass_depth_.value(pass, "Use global"));
            });
            connect(depth, &QComboBox::currentTextChanged, this, [this, pass](const QString& text) {
                if (text == "Use global") pass_depth_.remove(pass); else pass_depth_[pass] = text;
            });
            QStringList uv_items{"Use global"};
            uv_items << uv_sets;
            auto* src_uv = new QComboBox(pass_table_);
            fill_combo(src_uv, uv_items, pass_uv_source_.value(pass, "Use global"));
            auto* tgt_uv = new QComboBox(pass_table_);
            fill_combo(tgt_uv, uv_items, pass_uv_target_.value(pass, "Use global"));
            src_uv->setToolTip("Source UV set for this pass, overriding the object or compartment rule.");
            tgt_uv->setToolTip("Target UV set for this pass, overriding the object or compartment rule.");
            pass_table_->setCellWidget(row, 3, src_uv);
            pass_table_->setCellWidget(row, 4, tgt_uv);
            connect(src_uv, &QComboBox::currentTextChanged, this, [this, pass, src_uv](const QString& text) {
                if (text == "Use global") pass_uv_source_.remove(pass); else pass_uv_source_[pass] = text;
            });
            connect(tgt_uv, &QComboBox::currentTextChanged, this, [this, pass, tgt_uv](const QString& text) {
                if (text == "Use global") pass_uv_target_.remove(pass); else pass_uv_target_[pass] = text;
            });
        }
        update_bake_enabled();
    }

    void update_depth_combo(QComboBox* combo, const QString& format, const QString& current) {
        QSignalBlocker block(combo);
        combo->clear();
        combo->addItem("Use global");
        combo->addItems(depths_for(format));
        int i = combo->findText(current);
        combo->setCurrentIndex(i >= 0 ? i : 0);
    }

    void update_global_depths() {
        QString current = global_depth_->currentText();
        fill_combo(global_depth_, depths_for(global_format_->currentText()), current);
        if (global_depth_->currentIndex() < 0) global_depth_->setCurrentIndex(0);
    }

    void global_format_changed() {
        update_global_depths();
        rebuild_passes();
    }

    void filter_attributes(const QString& text) {
        for (int i = 0; i < attributes_->topLevelItemCount(); ++i) {
            QTreeWidgetItem* group = attributes_->topLevelItem(i);
            bool any = false;
            for (int k = 0; k < group->childCount(); ++k) {
                QTreeWidgetItem* item = group->child(k);
                bool show = text.isEmpty() || item->text(0).contains(text, Qt::CaseInsensitive);
                item->setHidden(!show);
                any = any || show;
            }
            group->setHidden(!any);
        }
    }

    void set_all(bool on) {
        QSignalBlocker block_aovs(aovs_);
        QSignalBlocker block_attrs(attributes_);
        for (int i = 0; i < aovs_->count(); ++i) aovs_->item(i)->setCheckState(on ? Qt::Checked : Qt::Unchecked);
        for (int i = 0; i < attributes_->topLevelItemCount(); ++i) {
            QTreeWidgetItem* group = attributes_->topLevelItem(i);
            for (int k = 0; k < group->childCount(); ++k) group->child(k)->setCheckState(0, on ? Qt::Checked : Qt::Unchecked);
        }
        rebuild_passes();
    }

    void add_object() {
        bool ok = false;
        const QString typed = QInputDialog::getText(this, "Add Object", "Object name", QLineEdit::Normal, QString(), &ok).trimmed();
        if (!ok || typed.isEmpty()) return;
        const QString path = resolve_path(typed);
        if (path.isEmpty()) {
            status_->setText(QString("No unique object named %1.").arg(typed));
            return;
        }
        saved_aovs_ = selected_aovs();
        saved_attributes_ = selected_attributes();
        QVector<ObjectRow> rows = collect_rows();
        for (const ObjectRow& r : rows) {
            if (r.path == path) {
                status_->setText(QString("%1 is already in the list.").arg(short_path_name(path)));
                return;
            }
        }
        const QPair<QStringList, QString> info = uv_sets_of(path);
        ObjectRow r;
        r.path = path;
        r.target_uv = info.second;
        r.source_uv = r.target_uv;
        uv_sets_[path] = info.first;
        rows.append(r);
        rebuild_object_tree(rows);
        refresh_info();
        rebuild_passes();
    }

    void use_selection() {
        saved_aovs_ = selected_aovs();
        saved_attributes_ = selected_attributes();
        const QJsonArray selected = ask("ls", QJsonObject{{"selection", true}, {"long", true}}).toArray();
        QVector<ObjectRow> rows = collect_rows();
        QSet<QString> have;
        for (const ObjectRow& r : rows) have.insert(r.path);
        int added = 0;
        for (const QJsonValue& value : selected) {
            const QString path = value.toString();
            if (path.isEmpty() || have.contains(path)) continue;
            const QPair<QStringList, QString> info = uv_sets_of(path);
            ObjectRow r;
            r.path = path;
            r.target_uv = info.second;
            r.source_uv = r.target_uv;
            uv_sets_[path] = info.first;
            rows.append(r);
            have.insert(path);
            ++added;
        }
        rebuild_object_tree(rows);
        status_->setText(added > 0 ? QString("Added %1 object%2.").arg(added).arg(added == 1 ? "" : "s")
                                   : QString("The selection is already in the list."));
        refresh_info();
        rebuild_passes();
    }

    void remove_object() {
        QTreeWidgetItem* item = object_tree_->currentItem();
        if (!item) return;
        const QString path = item->data(0, Qt::UserRole).toString();
        QVector<ObjectRow> rows = collect_rows();
        QVector<ObjectRow> kept;
        for (const ObjectRow& r : rows) {
            if (r.path == path) continue;
            // A removed head leaves its children as standalone objects.
            if (r.parent == path) kept.append({r.path, QString(), r.source_uv, r.source_index, r.target_uv, r.target_index});
            else kept.append(r);
        }
        saved_aovs_ = selected_aovs();
        saved_attributes_ = selected_attributes();
        rebuild_object_tree(kept);
        refresh_info();
        rebuild_passes();
        if (consolidated_->isChecked()) run_compatibility_check();
    }

    void move_object(const QString& path, const QString& new_parent) {
        QVector<ObjectRow> rows = collect_rows();
        for (ObjectRow& r : rows) {
            if (r.path == path) {
                r.parent = new_parent;
                break;
            }
        }
        saved_aovs_ = selected_aovs();
        saved_attributes_ = selected_attributes();
        rebuild_object_tree(rows);
        refresh_info();
        rebuild_passes();
        status_->setText(new_parent.isEmpty() ? QString("%1 is now standalone.").arg(short_path_name(path))
                                             : QString("%1 is now a child of %2.").arg(short_path_name(path), short_path_name(new_parent)));
        if (consolidated_->isChecked()) run_compatibility_check();
    }

    QPair<QStringList, QString> uv_sets_of(const QString& path) {
        QJsonValue info = ask("haroldBakeInfo", QJsonObject{{"objects", path}});
        QJsonArray objects = info.toObject()["objects"].toArray();
        QStringList sets;
        QString current;
        if (!objects.isEmpty()) {
            QJsonObject o = objects.at(0).toObject();
            current = o["currentUvSet"].toString();
            for (const QJsonValue& v : o["uvSets"].toArray()) sets << v.toString();
        }
        return {sets, current};
    }

    void update_bake_enabled() {
        bake_->setEnabled(!loading_ && (beauty_->isChecked() || !selected_aovs().isEmpty() || !selected_attributes().isEmpty())
                          && !(consolidated_->isChecked() && !compat_ok_));
    }

    /// Compatibility check for every compartment: first UV map number existence, then name matching.
    void run_compatibility_check() {
        if (loading_) return;
        const QVector<ObjectRow> rows = collect_rows();
        QMap<QString, QVector<ObjectRow>> compartments;
        for (const ObjectRow& r : rows) {
            if (r.parent.isEmpty() && r.target_uv.isEmpty()) continue;
            if (r.parent.isEmpty()) continue;
            compartments[r.parent].append(r);
        }
        compat_ok_ = true;
        if (compartments.isEmpty()) {
            compat_status_->setText("Compatible: no compartments; all objects are standalone.");
            update_bake_enabled();
            return;
        }
        QStringList failures;
        for (auto it = compartments.constBegin(); it != compartments.constEnd(); ++it) {
            const QString head = it.key();
            ObjectRow head_row;
            for (const ObjectRow& r : rows) {
                if (r.path == head) { head_row = r; break; }
            }
            const QStringList head_sets = uv_sets_.value(head);
            const int head_count = head_sets.size();
            for (const ObjectRow& child : it.value()) {
                const QStringList child_sets = uv_sets_.value(child.path);
                // First: UV map number existence.
                if (child_sets.size() < head_count || head_row.source_index >= head_sets.size() || head_row.target_index >= head_sets.size()
                    || head_row.source_index >= child_sets.size() || head_row.target_index >= child_sets.size()) {
                    compat_ok_ = false;
                    failures << QString("%1 / %2: UV map number mismatch (head has %3, child has %4).")
                                    .arg(short_path_name(head), short_path_name(child.path)).arg(head_count).arg(child_sets.size());
                    continue;
                }
                // Second: exact name matching at the source and target indices.
                const bool src_ok = head_row.source_uv == child_sets.at(head_row.source_index);
                const bool tgt_ok = head_row.target_uv == child_sets.at(head_row.target_index);
                if (!src_ok || !tgt_ok) {
                    compat_ok_ = false;
                    failures << QString("%1 / %2: UV name mismatch (source: %3 vs %4; target: %5 vs %6).")
                                    .arg(short_path_name(head), short_path_name(child.path), head_row.source_uv,
                                         child_sets.at(head_row.source_index), head_row.target_uv, child_sets.at(head_row.target_index));
                }
            }
        }
        if (compat_ok_) {
            compat_status_->setText(QString("Compatible: %1 compartment%2 passed (UV map numbers and names match).")
                                        .arg(compartments.size()).arg(compartments.size() == 1 ? "" : "s"));
        } else {
            compat_status_->setText("Incompatible compartments:\n" + failures.join("\n"));
        }
        update_bake_enabled();
    }

    void bake() {
        save();
        QJsonObject call;
        QString objects = objects_text();
        if (!objects.isEmpty()) call["objects"] = objects;
        call["beauty"] = beauty_->isChecked();
        call["consolidated"] = consolidated_->isChecked();
        call["aovs"] = join_names(selected_aovs());
        call["attributes"] = join_names(selected_attributes());
        call["width"] = width_->value();
        call["height"] = height_->value();
        call["samples"] = samples_->value();
        call["aa"] = aa_->value();
        call["padding"] = padding_->value();
        call["folder"] = folder_->text();
        call["name"] = name_->text();
        call["background"] = background_text();
        call["view"] = view_->currentText();
        call["isolate"] = isolate_->isChecked();
        call["mergePasses"] = merge_->isChecked();
        call["format"] = global_format_->currentText();
        call["depth"] = global_depth_->currentText().toInt();
        QStringList pass_format, pass_depth, pass_uv_source, pass_uv_target;
        QStringList active;
        if (beauty_->isChecked()) active << "beauty";
        active << selected_aovs() << selected_attributes();
        QSet<QString> active_set(active.begin(), active.end());
        for (auto it = pass_format_.begin(); it != pass_format_.end(); ++it) {
            if (active_set.contains(it.key())) pass_format << it.key() + "=" + it.value();
        }
        for (auto it = pass_depth_.begin(); it != pass_depth_.end(); ++it) {
            if (active_set.contains(it.key())) pass_depth << it.key() + "=" + it.value();
        }
        for (auto it = pass_uv_source_.begin(); it != pass_uv_source_.end(); ++it) {
            if (active_set.contains(it.key())) pass_uv_source << it.key() + "=" + it.value();
        }
        for (auto it = pass_uv_target_.begin(); it != pass_uv_target_.end(); ++it) {
            if (active_set.contains(it.key())) pass_uv_target << it.key() + "=" + it.value();
        }
        if (!pass_format.isEmpty()) call["passFormat"] = pass_format.join(',');
        if (!pass_depth.isEmpty()) call["passDepth"] = pass_depth.join(',');
        if (!pass_uv_source.isEmpty()) call["passUvSource"] = pass_uv_source.join(',');
        if (!pass_uv_target.isEmpty()) call["passUvTarget"] = pass_uv_target.join(',');
        call["async"] = true;
        warnings_->clear();
        progress_->setValue(0);
        status_->setText("Starting...");
        QJsonValue started = exec("haroldBake", call);
        if (!started.toObject().value("started").toBool()) {
            status_->setText("The bake did not start.");
            return;
        }
        bake_->setEnabled(false);
        cancel_->setEnabled(true);
        timer_->start(250);
    }

    void poll() {
        QJsonObject status = ask("haroldBake", QJsonObject{{"status", true}}).toObject();
        qint64 done = status.value("texelsDone").toVariant().toLongLong();
        qint64 total = status.value("texelsTotal").toVariant().toLongLong();
        progress_->setValue(total > 0 ? int(done * 100 / total) : 0);
        QString object = status.value("object").toString();
        QString pass = status.value("pass").toString();
        status_->setText(QString("%1 %2 / %3, %4 / %5 texels").arg(object).arg(pass).arg(done).arg(total));
        warnings_->clear();
        for (const QJsonValue& value : status.value("warnings").toArray()) warnings_->addItem(value.toString());
        if (status.value("done").toBool()) {
            timer_->stop();
            cancel_->setEnabled(false);
            QStringList files;
            for (const QJsonValue& value : status.value("files").toArray()) files << value.toString();
            if (status.value("cancelled").toBool()) status_->setText("Cancelled. Completed files were kept.");
            else status_->setText(QString("Done. %1 files written.").arg(int(files.size())));
            update_bake_enabled();
        }
    }

    void open_folder() {
        QDesktopServices::openUrl(QUrl::fromLocalFile(folder_->text()));
    }

    void set_background_text(const QString& text) {
        const QStringList parts = text.simplified().split(' ', Qt::SkipEmptyParts);
        const auto channel = [&](int i, float fallback) {
            bool ok = false;
            const float v = i < parts.size() ? parts[i].toFloat(&ok) : fallback;
            return ok ? qBound(0.0f, v, 1.0f) : fallback;
        };
        background_color_ = QColor::fromRgbF(channel(0, 0.0f), channel(1, 0.0f), channel(2, 0.0f), channel(3, 1.0f));
        update_background_button();
    }

    QString background_text() const {
        return QString("%1 %2 %3 %4")
            .arg(QString::number(background_color_.redF(), 'f', 4),
                 QString::number(background_color_.greenF(), 'f', 4),
                 QString::number(background_color_.blueF(), 'f', 4),
                 QString::number(background_color_.alphaF(), 'f', 4));
    }

    void pick_background() {
        const QColor chosen = QColorDialog::getColor(background_color_, this, "Background colour", QColorDialog::ShowAlphaChannel);
        if (!chosen.isValid()) return;
        background_color_ = chosen;
        update_background_button();
    }

    void update_background_button() {
        const QColor c = background_color_;
        const QString swatch = QString("rgba(%1,%2,%3,%4)").arg(c.red()).arg(c.green()).arg(c.blue()).arg(c.alpha());
        const QString ink = (0.2126 * c.redF() + 0.7152 * c.greenF() + 0.0722 * c.blueF()) > 0.5 ? "black" : "white";
        background_->setText(QString("RGBA  %1  %2  %3  %4")
                                 .arg(QString::number(c.redF(), 'f', 2),
                                      QString::number(c.greenF(), 'f', 2),
                                      QString::number(c.blueF(), 'f', 2),
                                      QString::number(c.alphaF(), 'f', 2)));
        background_->setStyleSheet(QString("QPushButton { text-align:left; padding:4px 8px; background-color:%1; color:%2; border:1px solid palette(mid); }").arg(swatch, ink));
    }

    ObjectTree* object_tree_ = nullptr;
    QListWidget* aovs_ = nullptr;
    QTreeWidget* attributes_ = nullptr;
    QCheckBox* beauty_ = nullptr;
    QCheckBox* consolidated_ = nullptr;
    QWidget* compat_row_ = nullptr;
    QLabel* compat_status_ = nullptr;
    QPushButton* compat_refresh_ = nullptr;
    QLineEdit* search_ = nullptr;
    QTableWidget* pass_table_ = nullptr;
    QComboBox* global_format_ = nullptr;
    QComboBox* global_depth_ = nullptr;
    QLineEdit* folder_ = nullptr;
    QLineEdit* name_ = nullptr;
    QPushButton* background_ = nullptr;
    QColor background_color_;
    QSpinBox* width_ = nullptr;
    QSpinBox* height_ = nullptr;
    QSpinBox* samples_ = nullptr;
    QSpinBox* aa_ = nullptr;
    QSpinBox* padding_ = nullptr;
    QComboBox* view_ = nullptr;
    QCheckBox* isolate_ = nullptr;
    QCheckBox* merge_ = nullptr;
    QPushButton* bake_ = nullptr;
    QPushButton* cancel_ = nullptr;
    QPushButton* open_ = nullptr;
    QProgressBar* progress_ = nullptr;
    QLabel* status_ = nullptr;
    QListWidget* warnings_ = nullptr;
    QTimer* timer_ = nullptr;
    QStringList saved_aovs_;
    QStringList saved_attributes_;
    QMap<QString, QString> pass_format_;
    QMap<QString, QString> pass_depth_;
    QMap<QString, QString> pass_uv_source_;
    QMap<QString, QString> pass_uv_target_;
    QMap<QString, QStringList> uv_sets_;
    bool compat_ok_ = true;
    bool loading_ = false;
    bool loaded_ = false;
};

namespace {
QPointer<RenderToTexture> g_dialog;
} // namespace

void show_render_to_texture(QWidget* parent) {
    if (!g_dialog) {
        g_dialog = new RenderToTexture(parent);
        g_dialog->setWindowFlags(editor_window_flags());
    }
    g_dialog->show();
    g_dialog->raise();
}

} // namespace az

#include "rendertotexture.moc"
