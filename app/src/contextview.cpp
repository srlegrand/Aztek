#include "contextview.h"
#include "host.h"

#include <QToolTip>
#include <QCheckBox>
#include <QDialog>
#include <QDialogButtonBox>
#include <QFile>
#include <QFormLayout>
#include <QHBoxLayout>
#include <QJsonDocument>
#include <QKeyEvent>
#include <QLabel>
#include <QLineEdit>
#include <QMenu>
#include <QMouseEvent>
#include <QPainter>
#include <QPainterPath>
#include <QPushButton>
#include <QTabBar>
#include <QTimer>
#include <QToolButton>
#include <QVBoxLayout>
#include <QWheelEvent>
#include <QWidgetAction>
#include <algorithm>
#include <cmath>

namespace az {

namespace {
const double kW = 156, kH = 40, kFlag = 15, kPort = 4.5;
// A row of a node's list (`ROW_H` in context_graph.rs), and the room under the last.
const double kRowH = 17, kRowPad = 6;
// A swatch's room under the name (`SWATCH_H` in context_graph.rs), the picture's side in it, and its size in pixels.
const double kSwatchH = 72, kSwatch = 64;
const int kSwatchPixels = 128;
// The live preview's room under the renderer's settings (`PREVIEW_H` in context_graph.rs), the line under the picture,
// and the picture's width in pixels.
const double kPreviewH = 96, kPreviewLine = 15;
const int kPreviewPixels = 288;

// A node's colour says what kind of thing it is, the same in every context.
QColor kind_color(const ContextNode& n) {
    const QString& t = n.type;
    if (t == "group") return QColor(104, 96, 84);
    if (t == "mesh" || t.startsWith("nurbs") || t == "locator" || t == "objects") return QColor(72, 112, 78);
    if (t == "camera") return QColor(78, 100, 128);
    if (t == "joint" || t.startsWith("ik") || t.endsWith("Constraint")) return QColor(140, 96, 58);
    if (t == "animation" || t.startsWith("anim")) return QColor(126, 70, 122);
    if (t.startsWith("poly")) return QColor(62, 96, 140);
    // A render layer and its overrides stand apart from the lights they hold and change.
    if (t == "renderLayer" || t == "renderSetupLayer") return QColor(86, 112, 150);
    if (t == "collection" || t == "renderSettingsCollection" || t == "lightsCollection" || t == "lightsChildCollection" || t == "aovCollection" || t == "aovChildCollection") return QColor(98, 122, 150);
    if (t == "override" || t == "absOverride" || t == "absUniqueOverride" || t == "relOverride" || t == "relUniqueOverride") return QColor(112, 130, 160);
    if (n.home == "lighting") return QColor(150, 128, 56);
    if (n.home == "simulation") return QColor(58, 122, 128);
    // In Compute, what is written stands apart from the jobs and dispatchers that run it.
    if (n.home == "compute") return (t == "azJob" || t == "azDispatcher") ? QColor(96, 86, 150) : QColor(150, 78, 66);
    // In Compositing, the files read and written stand apart from what is done to the images between them.
    if (n.home == "compositing") return (t == "azCompRead" || t == "azCompWrite") ? QColor(56, 116, 110) : QColor(78, 108, 64);
    // In Materials, a shading group stands apart from the materials, textures and utilities that feed it.
    if (n.home == "materials") return t == "shadingEngine" ? QColor(104, 94, 132) : QColor(146, 90, 128);
    if (n.home == "rig") return QColor(134, 84, 62);
    return QColor(88, 88, 94);
}

QString arg_text(const QJsonObject& o) {
    return QString::fromUtf8(QJsonDocument(o).toJson(QJsonDocument::Compact));
}

// What one pick or one drag runs is often several commands: they undo as one. The chunk is closed by a call of its
// own, so it closes whatever the commands in it did.
void run_as_one(const QString& label, const QString& src, bool* flag = nullptr) {
    const bool many = src.contains(';');
    if (many) exec_quiet("undoInfo", QJsonObject{{"openChunk", true}, {"chunkName", label}});
    // Raised only now: opening the chunk may already have had the network read again.
    if (flag) *flag = true;
    mel(src + ";");
    if (many) exec_quiet("undoInfo", QJsonObject{{"closeChunk", true}});
}
} // namespace

ContextView::ContextView(QWidget* parent) : QWidget(parent) {
    setObjectName("contextView");
    auto* l = new QVBoxLayout(this);
    l->setContentsMargins(0, 0, 0, 0);
    l->setSpacing(0);
    tab_bar_ = new QTabBar(this);
    tab_bar_->setObjectName("contextTabs");
    tab_bar_->setExpanding(false);
    tab_bar_->setUsesScrollButtons(true);
    tab_bar_->setElideMode(Qt::ElideNone);
    tab_bar_->setDrawBase(false);
    tab_bar_->setFocusPolicy(Qt::NoFocus);
    // A click on the tab already shown goes back to the top of that context.
    connect(tab_bar_, &QTabBar::tabBarClicked, this, [this](int i) {
        if (i >= 0) open(tab_bar_->tabData(i).toString());
    });
    l->addWidget(tab_bar_);
    auto* crumb_row = new QWidget(this);
    crumb_row->setObjectName("contextCrumbs");
    crumbs_ = new QHBoxLayout(crumb_row);
    crumbs_->setContentsMargins(4, 2, 4, 2);
    crumbs_->setSpacing(2);
    l->addWidget(crumb_row);
    canvas_ = new ContextCanvas(this);
    l->addWidget(canvas_, 1);
    buttons_ = new QWidget(canvas_);
    buttons_->setObjectName("contextButtons");
    auto* row = new QHBoxLayout(buttons_);
    row->setContentsMargins(0, 0, 0, 0);
    row->setSpacing(6);
    buttons_->move(10, 10);
    buttons_->hide();
    setMinimumSize(320, 220);
    connect(Host::get(), &Host::sceneChanged, this, [this] {
        if (isVisible()) refresh();
    });
    busy_ = new QTimer(this);
    busy_->setInterval(400);
    connect(busy_, &QTimer::timeout, this, [this] {
        // What finished in the background is written into its nodes, then the network is read again.
        exec_quiet("mlPoll");
        refresh();
    });
    refresh();
}

void ContextView::open(const QString& context, const QString& root) {
    context_ = context;
    root_ = root;
    refresh();
}

void ContextView::up() {
    if (crumb_data_.size() > 1) {
        const QJsonArray c = crumb_data_.at(crumb_data_.size() - 2).toArray();
        open(c.at(1).toString(), c.at(2).toString());
    } else if (context_ != "scene") {
        open("scene");
    }
}

void ContextView::refresh() {
    const QJsonObject data = query("contextNetwork", arg_text(QJsonObject{{"context", context_}, {"root", root_}})).toObject();
    if (data.isEmpty()) return;
    const QString was = context_ + "\n" + root_;
    context_ = data["context"].toString();
    root_ = data["root"].toString();
    rebuild_bars(data);
    rebuild_buttons(data["bar"].toArray());
    canvas_->load(data, was != context_ + "\n" + root_);
    if (data["busy"].toBool() && isVisible()) {
        if (!busy_->isActive()) busy_->start();
    } else {
        busy_->stop();
    }
}

void ContextView::rebuild_bars(const QJsonObject& data) {
    crumb_data_ = data["crumbs"].toArray();
    // Rebuilt only when what they show changed: a scene change comes many times a second while something is dragged.
    const QString key = arg_text(QJsonObject{{"c", data["contexts"]}, {"p", crumb_data_}, {"x", context_}});
    if (key == bars_key_) return;
    bars_key_ = key;
    auto clear = [](QHBoxLayout* l) {
        while (QLayoutItem* it = l->takeAt(0)) {
            if (QWidget* w = it->widget()) w->deleteLater();
            delete it;
        }
    };
    {
        // The contexts as a tab bar: it scrolls when the panel is too narrow for them all.
        QSignalBlocker block(tab_bar_);
        while (tab_bar_->count() > 0) tab_bar_->removeTab(0);
        for (const QJsonValue& v : data["contexts"].toArray()) {
            const QJsonArray c = v.toArray();
            const QString ckey = c.at(0).toString();
            const int n = c.at(2).toInt();
            const int i = tab_bar_->addTab(c.at(1).toString().replace("&", "&&"));
            tab_bar_->setTabData(i, ckey);
            tab_bar_->setTabToolTip(i, ckey == "geometry" ? "What makes the selected object's geometry" : QString("%1: %2 node%3").arg(c.at(1).toString()).arg(n).arg(n == 1 ? "" : "s"));
            if (ckey == context_) tab_bar_->setCurrentIndex(i);
        }
    }
    clear(crumbs_);
    auto* up_button = new QToolButton(this);
    up_button->setObjectName("contextUp");
    up_button->setText(QString::fromUtf8("↑"));
    up_button->setAutoRaise(true);
    up_button->setToolTip("Up a level (U)");
    up_button->setEnabled(crumb_data_.size() > 1 || context_ != "scene");
    connect(up_button, &QToolButton::clicked, this, [this] { up(); });
    crumbs_->addWidget(up_button);
    for (int i = 0; i < crumb_data_.size(); ++i) {
        const QJsonArray c = crumb_data_.at(i).toArray();
        if (i > 0) crumbs_->addWidget(new QLabel("/", this));
        auto* b = new QToolButton(this);
        b->setAutoRaise(true);
        b->setText(c.at(0).toString().replace("&", "&&"));
        const QString cc = c.at(1).toString(), cr = c.at(2).toString();
        connect(b, &QToolButton::clicked, this, [this, cc, cr] { open(cc, cr); });
        crumbs_->addWidget(b);
    }
    crumbs_->addStretch(1);
    auto* hint = new QLabel("Tab: add   Drag a port: wire or add   Enter: in   U: up   F: frame", this);
    hint->setObjectName("contextHint");
    hint->setEnabled(false);
    crumbs_->addWidget(hint);
}

void ContextView::rebuild_buttons(const QJsonArray& bar) {
    // Made again only when a label or what it runs changed (Play turning into Stop): the network is read many times a
    // second while something is dragged or the graph plays, and a button made again under the pointer loses its click.
    const QString key = QString::fromUtf8(QJsonDocument(bar).toJson(QJsonDocument::Compact));
    if (key == buttons_key_) return;
    buttons_key_ = key;
    auto* row = static_cast<QHBoxLayout*>(buttons_->layout());
    while (QLayoutItem* it = row->takeAt(0)) {
        if (QWidget* w = it->widget()) {
            w->hide();
            w->deleteLater();
        }
        delete it;
    }
    // The look of the button beside a node (the same yellow, ends as round), at the size of any other button.
    const int tall = fontMetrics().height() + 12;
    const QString look = QString("QPushButton { border-image: none; background: rgb(232, 200, 110); color: rgb(30, 30, 30); border: 1px solid rgb(22, 22, 24);"
                                 " border-radius: %1px; padding: 0px 16px; min-height: %2px; max-height: %2px; }"
                                 "QPushButton:hover { background: rgb(244, 216, 132); }"
                                 "QPushButton:pressed { background: rgb(204, 174, 90); }")
                             .arg(tall / 2)
                             .arg(tall - 2);
    for (const QJsonValue& v : bar) {
        const QString label = v.toArray().at(0).toString(), src = v.toArray().at(1).toString();
        auto* b = new QPushButton(QString(label).replace("&", "&&"), buttons_);
        b->setObjectName("contextButton");
        // The keys stay the network's (Tab, F) and, while it plays, the graph's.
        b->setFocusPolicy(Qt::NoFocus);
        b->setCursor(Qt::ArrowCursor);
        b->setStyleSheet(look);
        connect(b, &QPushButton::clicked, this, [src] {
            mel(src + ";");
            Host::get()->poke();
        });
        row->addWidget(b);
        // Shown here and not when the events are next read: the row is sized by the buttons in it now.
        b->show();
    }
    buttons_->setVisible(!bar.isEmpty());
    row->activate();
    buttons_->resize(row->sizeHint());
    buttons_->raise();
    canvas_->set_top_room(bar.isEmpty() ? 0 : buttons_->y() + buttons_->height());
}

ContextCanvas::ContextCanvas(ContextView* owner) : QWidget(owner), owner_(owner) {
    setObjectName("contextCanvas");
    setFocusPolicy(Qt::StrongFocus);
    setMouseTracking(true);
    swatch_timer_ = new QTimer(this);
    swatch_timer_->setSingleShot(true);
    connect(swatch_timer_, &QTimer::timeout, this, [this] { render_next_swatch(); });
    preview_timer_ = new QTimer(this);
    preview_timer_->setSingleShot(true);
    connect(preview_timer_, &QTimer::timeout, this, [this] { tick_preview(); });
}

// Each canvas keeps a render of its own, by an id of its own.
static QString preview_id(const void* canvas) { return QString("contextView%1").arg(quintptr(canvas)); }

QRectF ContextCanvas::preview_rect(const ContextNode& n) const {
    const QRectF r = box(n);
    const double top = r.bottom() - kPreviewH * zoom_;
    return QRectF(r.left() + 4 * zoom_, top + 2 * zoom_, r.width() - 8 * zoom_, (kPreviewH - kPreviewLine - 6) * zoom_);
}

void ContextCanvas::stop_preview() {
    preview_timer_->stop();
    if (preview_running_) ask("haroldPreview", QJsonObject{{"id", preview_id(this)}, {"stop", true}});
    preview_running_ = false;
}

void ContextCanvas::tick_preview() {
    const ContextNode* shown = nullptr;
    for (const ContextNode& n : nodes_)
        if (n.swatch == "render" && n.name == preview_node_) shown = &n;
    // Paused from the node's menu (or by the optionVar azContextPreviewPaused, which keeps it between sessions).
    preview_paused_ = ask("optionVar", QJsonObject{{"args", QJsonArray{"azContextPreviewPaused"}}, {"query", true}}).toInt() != 0;
    // Not shown, scrolled off or paused: nothing renders. The picture stands until it is looked at again.
    if (!isVisible() || !shown || preview_paused_ || !preview_rect(*shown).intersects(rect())) {
        stop_preview();
        update();
        return;
    }
    const QJsonObject got = ask("haroldPreview", QJsonObject{{"id", preview_id(this)}, {"width", kPreviewPixels}}).toObject();
    preview_running_ = true;
    if (const QString file = got["file"].toString(); !file.isEmpty()) {
        const QImage img = QImage(file).convertToFormat(QImage::Format_RGB32);
        if (!img.isNull()) preview_image_ = img;
        QFile::remove(file);
    }
    const QString status = got["status"].toString();
    const QString camera = got["camera"].toString();
    preview_failed_ = status == "failed";
    if (preview_failed_) preview_status_ = got["message"].toString();
    else if (status == "done") preview_status_ = QString("%1, done in %2 s").arg(camera).arg(got["seconds"].toDouble(), 0, 'f', 1);
    else if (got["passes"].toInt() > 0) preview_status_ = QString("%1, pass %2 of %3").arg(camera).arg(got["pass"].toInt()).arg(got["passes"].toInt());
    else preview_status_ = camera + ", starting";
    update();
    // Refining: asked again soon. Done or failed: asked again at the next change to the scene.
    if (status == "rendering") preview_timer_->start(120);
}

void ContextCanvas::hideEvent(QHideEvent* e) {
    stop_preview();
    QWidget::hideEvent(e);
}

void ContextCanvas::showEvent(QShowEvent* e) {
    QWidget::showEvent(e);
    if (!preview_node_.isEmpty()) preview_timer_->start(0);
}

void ContextCanvas::load(const QJsonObject& data, bool new_network) {
    network_key_ = data["context"].toString() + "\n" + data["root"].toString();
    // Another scene (opened, or a new one): a new network even in the same context, framed as one wherever the last
    // was panned to, and nothing of where the last scene's nodes were dragged is kept for nodes of the same names.
    if (const QString scene = data["scene"].toVariant().toString(); scene != scene_) {
        if (!scene_.isEmpty()) {
            placed_.clear();
            new_network = true;
        }
        scene_ = scene;
    }
    QSet<QString> before;
    for (const ContextNode& n : nodes_) before.insert(n.id);
    QHash<QString, QPointF>& placed = placed_[network_key_];
    QList<int> made;
    nodes_.clear();
    for (const QJsonValue& v : data["nodes"].toArray()) {
        const QJsonObject o = v.toObject();
        ContextNode n;
        n.id = o["id"].toString();
        n.name = o["name"].toString();
        n.label = o["label"].toString();
        n.type = o["type"].toString();
        n.home = o["home"].toString();
        n.info = o["info"].toString();
        for (const QJsonValue& a : o["actions"].toArray()) n.actions.append({a.toArray().at(0).toString(), a.toArray().at(1).toString()});
        if (const QJsonArray b = o["button"].toArray(); b.size() == 4 && !n.actions.isEmpty())
            n.button = QRectF(b.at(0).toDouble(), b.at(1).toDouble(), b.at(2).toDouble(), b.at(3).toDouble());
        n.edge = o["edge"].toBool();
        n.loose = o["loose"].toBool();
        n.display = o["display"].isBool() ? int(o["display"].toBool()) : -1;
        n.bypass = o["bypass"].isBool() ? int(o["bypass"].toBool()) : -1;
        if (o["dive"].isArray()) {
            n.dives = true;
            n.dive_context = o["dive"].toArray().at(0).toString();
            n.dive_root = o["dive"].toArray().at(1).toString();
        }
        for (const QJsonValue& s : o["select"].toArray()) n.select << s.toString();
        for (const QJsonValue& rv : o["rows"].toArray()) {
            const QJsonObject ro = rv.toObject();
            ContextRow row;
            row.text = ro["text"].toString();
            row.on = ro["on"].toBool(true);
            row.index = ro["index"].isDouble() ? ro["index"].toInt() : -1;
            for (const QJsonValue& a : ro["actions"].toArray()) row.actions.append({a.toArray().at(0).toString(), a.toArray().at(1).toString()});
            row.settings = ro["settings"].toArray();
            row.set = ro["set"].toString();
            n.rows.append(row);
        }
        n.swatch = o["swatch"].toString();
        n.selected = o["selected"].toBool();
        n.holds = o["holds"].toBool();
        n.pos = placed.value(n.id, QPointF(o["x"].toDouble(), o["y"].toDouble()));
        if (place_new_ && !new_network && !before.contains(n.id) && !placed.contains(n.id)) made << nodes_.size();
        nodes_.append(n);
    }
    // A node made from a menu lands where the menu was opened. When the entry made several (a collider and the mesh it
    // reads), they stack from there in the order the network flows, the one that feeds above the one fed.
    std::stable_sort(made.begin(), made.end(), [this](int a, int b) { return nodes_[a].pos.y() < nodes_[b].pos.y(); });
    for (const int i : made) {
        nodes_[i].pos = placed[nodes_[i].id] = new_at_;
        new_at_ += QPointF(0, node_height(nodes_[i]) + 30);
    }
    place_new_ = false;
    hover_ = -1; // The nodes are new ones: the pointer says which port it is over when it next moves.
    wires_.clear();
    for (const QJsonValue& v : data["wires"].toArray()) wires_.append({v.toArray().at(0).toString(), v.toArray().at(1).toString()});
    tools_ = data["tools"].toArray();
    // What each swatch should show now. Asking is cheap (a hash of the node and what feeds it); drawing is not, so it
    // is left to the timer, one swatch at a time.
    swatch_wanted_.clear();
    for (const ContextNode& n : nodes_) {
        if (n.swatch.isEmpty() || n.swatch == "render") continue;
        swatch_wanted_.insert(n.name, ask("haroldSwatch", QJsonObject{{"args", QJsonArray{n.name}}, {"signature", true}}).toString());
    }
    // The live preview: asked again after every change to the scene (the render starts again only when what it
    // shows changed), and stopped when no node shows it.
    preview_node_.clear();
    for (const ContextNode& n : nodes_)
        if (n.swatch == "render") preview_node_ = n.name;
    if (preview_node_.isEmpty()) {
        stop_preview();
        preview_image_ = QImage();
        preview_status_.clear();
    } else if (!preview_timer_->isActive()) {
        preview_timer_->start(60);
    }
    // Pictures of nodes gone from the network are let go.
    for (auto it = swatches_.begin(); it != swatches_.end();) it = swatch_wanted_.contains(it.key()) ? std::next(it) : swatches_.erase(it);
    sync_selection();
    if (new_network) touched_ = false;
    if (new_network || !framed_ || (!touched_ && nodes_.size() != int(before.size()))) frame_all();
    update();
}

// The scene's selection is the view's: the host says which nodes it lights, so the Outliner, the view and a script
// all show here the moment they select.
void ContextCanvas::sync_selection() {
    sel_.clear();
    for (const ContextNode& n : nodes_)
        if (n.selected) sel_.insert(n.id);
}

void ContextCanvas::frame_all() {
    QRectF all;
    for (const ContextNode& n : nodes_) all = all.isNull() ? extent(n) : all.united(extent(n));
    frame(all);
}

void ContextCanvas::frame_selection() {
    QRectF picked;
    for (const ContextNode& n : nodes_) {
        if (!sel_.contains(n.id) && !n.holds) continue;
        picked = picked.isNull() ? extent(n) : picked.united(extent(n));
    }
    if (picked.isNull()) {
        touched_ = false;
        frame_all();
        return;
    }
    // The view is the user's from here: a refresh does not frame everything again.
    touched_ = true;
    frame(picked);
}

void ContextCanvas::set_top_room(int pixels) {
    if (pixels == top_room_) return;
    top_room_ = pixels;
    if (framed_ && !touched_) frame_all();
}

void ContextCanvas::frame(const QRectF& all) {
    if (all.isNull() || width() < 50) return;
    // Framed under the context's buttons, so none of the network starts beneath them.
    const double room = qMax(50.0, double(height() - top_room_));
    // A panel with room to spare, a second screen say, shows a small network larger.
    zoom_ = qBound(0.2, qMin(width() / (all.width() + 80), room / (all.height() + 80)), 1.6);
    pan_ = QPointF(width() / 2.0, height() - room / 2.0) - all.center() * zoom_;
    framed_ = true;
    update();
}

void ContextCanvas::resizeEvent(QResizeEvent*) {
    // Until the user pans or zooms, the network stays framed in whatever room the panel has.
    if (!framed_ || !touched_) frame_all();
}

double ContextCanvas::node_height(const ContextNode& n) const {
    return (n.rows.isEmpty() ? kH : kH + n.rows.size() * kRowH + kRowPad) + (n.swatch.isEmpty() ? 0 : n.swatch == "render" ? kPreviewH : kSwatchH);
}

QRectF ContextCanvas::swatch_rect(const ContextNode& n) const {
    const QRectF r = box(n);
    const double top = r.bottom() - kSwatchH * zoom_;
    return QRectF(r.center().x() - kSwatch * zoom_ / 2, top + (kSwatchH - kSwatch) * zoom_ / 4, kSwatch * zoom_, kSwatch * zoom_);
}

void ContextCanvas::render_next_swatch() {
    if (!isVisible()) return;
    // Only what is on screen, in the network's order: a network of hundreds of materials draws as it is looked at.
    for (const ContextNode& n : nodes_) {
        if (n.swatch.isEmpty() || n.swatch == "render" || !swatch_rect(n).intersects(rect())) continue;
        const QString want = swatch_wanted_.value(n.name);
        auto it = swatches_.constFind(n.name);
        if (it != swatches_.constEnd() && it->signature == want) continue;
        Swatch made{want, QImage()};
        // Drawn on a thread of Harold's: asked again each tick until the picture is there. A node with nothing to show
        // (or gone since the network was read) keeps an empty swatch until it changes, so it is not asked again and again.
        if (!want.isEmpty()) {
            const QJsonObject got = ask("haroldSwatch", QJsonObject{{"args", QJsonArray{n.name}}, {"size", kSwatchPixels}, {"background", true}}).toObject();
            if (got["drawing"].toBool()) {
                swatch_timer_->start(40);
                return;
            }
            if (const QString file = got["file"].toString(); !file.isEmpty()) {
                made.image = QImage(file).convertToFormat(QImage::Format_RGB32);
                QFile::remove(file);
            }
        }
        swatches_.insert(n.name, made);
        update();
        swatch_timer_->start(0);
        return;
    }
}

QRectF ContextCanvas::box(const ContextNode& n) const {
    return QRectF(to_screen(n.pos), QSizeF(kW * zoom_, node_height(n) * zoom_));
}

QRectF ContextCanvas::flag_rect(const ContextNode& n, bool right) const {
    // The flags stand beside the name, not beside the rows under it.
    const QRectF r = box(n);
    const double h = kH * zoom_;
    return right ? QRectF(r.right() - kFlag * zoom_, r.top(), kFlag * zoom_, h) : QRectF(r.left(), r.top(), kFlag * zoom_, h);
}

QRectF ContextCanvas::row_rect(const ContextNode& n, int row) const {
    const QRectF r = box(n);
    return QRectF(r.left() + 4 * zoom_, r.top() + (kH + row * kRowH) * zoom_, r.width() - 8 * zoom_, kRowH * zoom_);
}

QRectF ContextCanvas::row_check(const ContextNode& n, int row) const {
    const QRectF rr = row_rect(n, row);
    const double s = 10 * zoom_;
    return QRectF(rr.left() + 3 * zoom_, rr.center().y() - s / 2, s, s);
}

int ContextCanvas::row_at(QPointF at, int* node) const {
    for (int i = nodes_.size() - 1; i >= 0; --i)
        for (int k = 0; k < nodes_[i].rows.size(); ++k)
            if (row_rect(nodes_[i], k).contains(at)) {
                *node = i;
                return k;
            }
    return -1;
}

QPointF ContextCanvas::port(const ContextNode& n, bool output) const {
    const QRectF r = box(n);
    return QPointF(r.center().x(), output ? r.bottom() : r.top());
}

QRectF ContextCanvas::extent(const ContextNode& n) const {
    const QRectF g(n.pos, QSizeF(kW, node_height(n) + 14));
    return n.button.isNull() ? g : g.united(n.button.translated(n.pos));
}

QRectF ContextCanvas::action_rect(const ContextNode& n) const {
    return QRectF(to_screen(n.pos + n.button.topLeft()), n.button.size() * zoom_);
}

int ContextCanvas::action_at(QPointF at) const {
    for (int i = nodes_.size() - 1; i >= 0; --i)
        if (!nodes_[i].button.isNull() && action_rect(nodes_[i]).contains(at)) return i;
    return -1;
}

int ContextCanvas::node_at(QPointF at) const {
    for (int i = nodes_.size() - 1; i >= 0; --i)
        if (box(nodes_[i]).adjusted(-3, -6, 3, 6).contains(at)) return i;
    return -1;
}

void ContextCanvas::paintEvent(QPaintEvent*) {
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing);
    p.fillRect(rect(), QColor(46, 46, 49));
    // A dot grid, so panning reads.
    const double step = 40 * zoom_;
    if (step > 12) {
        p.setPen(QColor(62, 62, 66));
        for (double x = std::fmod(pan_.x(), step); x < width(); x += step)
            for (double y = std::fmod(pan_.y(), step); y < height(); y += step) p.drawPoint(QPointF(x, y));
    }
    QHash<QString, int> by;
    for (int i = 0; i < nodes_.size(); ++i) by[nodes_[i].id] = i;
    auto wire = [&](QPointF a, QPointF b, QColor c, double w) {
        QPainterPath path(a);
        if (b.y() < a.y() - kH * zoom_) {
            // A wire that runs back up (a node driving one above it) goes out to the side of the nodes between,
            // down from its port, up past them and in from above; drawn straight it would hide behind them.
            const double side = (kW * 0.5 + 28.0) * zoom_, out = 24.0 * zoom_;
            const double x = qMax(a.x(), b.x()) + side;
            const QPointF low(x, a.y() + out), high(x, b.y() - out);
            path.cubicTo(a + QPointF(0, out), QPointF(a.x() + side * 0.5, low.y()), low);
            path.lineTo(high);
            path.cubicTo(QPointF(b.x() + side * 0.5, high.y()), b - QPointF(0, out), b);
        } else {
            const double dy = qMax(24.0 * zoom_, std::abs(b.y() - a.y()) * 0.5);
            path.cubicTo(a + QPointF(0, dy), b - QPointF(0, dy), b);
        }
        p.setPen(QPen(c, w));
        p.setBrush(Qt::NoBrush);
        p.drawPath(path);
    };
    for (const auto& w : wires_) {
        if (!by.contains(w.first) || !by.contains(w.second)) continue;
        const bool on = sel_.contains(w.first) || sel_.contains(w.second);
        wire(port(nodes_[by[w.first]], true), port(nodes_[by[w.second]], false), on ? QColor(232, 200, 110) : QColor(132, 150, 164), on ? 2.0 : 1.4);
    }
    if (mode_ == Mode::Wire && wire_from_ >= 0 && wire_from_ < nodes_.size()) {
        // Wires flow down: one pulled from an upper port ends there.
        if (wire_out_) wire(port(nodes_[wire_from_], true), last_, QColor(255, 240, 150), 1.6);
        else wire(last_, port(nodes_[wire_from_], false), QColor(255, 240, 150), 1.6);
    }

    QFont title = font();
    title.setPointSizeF(qMax(5.0, title.pointSizeF() * zoom_));
    QFont small = font();
    small.setPointSizeF(qMax(4.5, small.pointSizeF() * zoom_ * 0.82));
    const bool text = zoom_ > 0.32;
    for (const ContextNode& n : nodes_) {
        const QRectF r = box(n);
        if (!r.adjusted(-20, -20, 20, 30).intersects(rect())) continue;
        const bool sel = sel_.contains(n.id);
        QColor body = kind_color(n);
        if (n.edge) body = QColor::fromHsv(body.hue(), body.saturation() / 3, body.value() * 2 / 3);
        // A loose end is part of nothing yet: greyed, with a dashed outline.
        if (n.loose) body = QColor::fromHsv(body.hue(), body.saturation() / 2, body.value() * 3 / 5);
        const bool off = n.bypass == 1 || n.display == 0;
        QPainterPath shape;
        shape.addRoundedRect(r, 5 * zoom_, 5 * zoom_);
        p.setPen(Qt::NoPen);
        p.setBrush(off ? body.darker(170) : body);
        p.drawPath(shape);
        // The flags: bypass on the left, display on the right.
        p.setClipPath(shape);
        if (n.bypass >= 0) p.fillRect(flag_rect(n, false), n.bypass == 1 ? QColor(236, 196, 64) : QColor(0, 0, 0, 70));
        if (n.display >= 0) p.fillRect(flag_rect(n, true), n.display == 1 ? QColor(74, 156, 232) : QColor(0, 0, 0, 70));
        p.setClipping(false);
        p.setBrush(Qt::NoBrush);
        p.setPen(QPen(sel ? QColor(255, 255, 255) : QColor(22, 22, 24), sel ? 2 : 1, (n.edge || n.loose) && !sel ? Qt::DashLine : Qt::SolidLine));
        p.drawPath(shape);
        // A group around what is selected: a thin pale ring a little way out, as the Outliner tints a row above a selected one.
        if (n.holds && !sel) {
            p.setPen(QPen(QColor(255, 255, 255, 150), 1.2));
            p.drawRoundedRect(r.adjusted(-3.5, -3.5, 3.5, 3.5), 5 * zoom_ + 3, 5 * zoom_ + 3);
        }
        // The ports: in at the top, out at the bottom.
        p.setPen(QPen(QColor(22, 22, 24), 1));
        p.setBrush(QColor(206, 206, 206));
        p.drawEllipse(port(n, false), kPort * zoom_, kPort * zoom_);
        p.drawEllipse(port(n, true), kPort * zoom_, kPort * zoom_);
        // The port under the pointer, or the one a wire is being pulled from: larger and lit, so it reads as a handle.
        const int index = int(&n - nodes_.constData());
        const bool pulling = mode_ == Mode::Wire && wire_from_ == index;
        if (pulling || (mode_ == Mode::None && hover_ == index)) {
            p.setBrush(QColor(255, 240, 150));
            p.drawEllipse(port(n, pulling ? wire_out_ : hover_out_), (kPort + 2) * zoom_, (kPort + 2) * zoom_);
        }
        // The rows: a square that says whether the row is on, and what it is; an edit that is off is dimmed and struck through.
        if (!n.rows.isEmpty()) {
            p.setPen(QPen(QColor(0, 0, 0, 90), 1));
            p.drawLine(QPointF(r.left() + 4 * zoom_, r.top() + kH * zoom_ - 1), QPointF(r.right() - 4 * zoom_, r.top() + kH * zoom_ - 1));
            QFont row_font = small;
            for (int k = 0; k < n.rows.size(); ++k) {
                const ContextRow& row = n.rows[k];
                const QRectF rr = row_rect(n, k);
                if (k % 2 == 1) p.fillRect(rr, QColor(0, 0, 0, 34));
                if (row.index >= 0) {
                    const QRectF c = row_check(n, k);
                    p.setPen(QPen(QColor(22, 22, 24), 1));
                    p.setBrush(row.on ? QColor(232, 200, 110) : QColor(0, 0, 0, 80));
                    p.drawRoundedRect(c, 2, 2);
                }
                if (!text) continue;
                row_font.setStrikeOut(!row.on);
                row_font.setItalic(row.index < 0);
                p.setFont(row_font);
                p.setPen(row.on && !off ? QColor(236, 236, 236) : QColor(160, 160, 164));
                const QRectF t = rr.adjusted(17 * zoom_, 0, -2 * zoom_, 0);
                p.drawText(t, Qt::AlignVCenter | Qt::AlignLeft, QFontMetrics(row_font).elidedText(row.text, Qt::ElideRight, int(t.width())));
            }
        }
        // The live preview: Harold's picture of the scene fitted in its room, and under it how it stands.
        if (n.swatch == "render") {
            const QRectF pr = preview_rect(n);
            p.fillRect(pr, QColor(20, 20, 20));
            if (!preview_image_.isNull()) {
                QSizeF fit = QSizeF(preview_image_.size()).scaled(pr.size(), Qt::KeepAspectRatio);
                const QRectF ir(pr.center().x() - fit.width() / 2, pr.center().y() - fit.height() / 2, fit.width(), fit.height());
                p.setRenderHint(QPainter::SmoothPixmapTransform);
                p.drawImage(ir, preview_image_);
            }
            p.setPen(QPen(QColor(22, 22, 24), 1));
            p.setBrush(Qt::NoBrush);
            p.drawRect(pr);
            if (text) {
                const QRectF line(pr.left(), pr.bottom() + 1 * zoom_, pr.width(), kPreviewLine * zoom_);
                const QString said = preview_paused_ ? QString("paused") : preview_status_;
                p.setFont(small);
                p.setPen(preview_failed_ && !preview_paused_ ? QColor(236, 150, 120) : QColor(200, 200, 204));
                p.drawText(line, Qt::AlignVCenter | Qt::AlignLeft, QFontMetrics(small).elidedText(said, Qt::ElideRight, int(line.width())));
            }
        } else if (!n.swatch.isEmpty()) {
        // The swatch: Harold's picture of the node, or a dark square while it is being drawn.
            const QRectF sr = swatch_rect(n);
            auto it = swatches_.constFind(n.name);
            const bool current = it != swatches_.constEnd() && it->signature == swatch_wanted_.value(n.name);
            if (it != swatches_.constEnd() && !it->image.isNull()) {
                p.setRenderHint(QPainter::SmoothPixmapTransform);
                p.drawImage(sr, it->image);
            } else {
                p.fillRect(sr, QColor(20, 20, 20));
                if (text && current) {
                    p.setFont(small);
                    p.setPen(QColor(150, 150, 150));
                    p.drawText(sr, Qt::AlignCenter | Qt::TextWordWrap, "no picture");
                }
            }
            p.setPen(QPen(QColor(22, 22, 24), 1));
            p.setBrush(Qt::NoBrush);
            p.drawRect(sr);
            // One out of date is drawn again soon; the old picture stands until then.
            if (!current && !swatch_timer_->isActive()) swatch_timer_->start(0);
        }
        if (!text) continue;
        const QRectF head(r.left(), r.top(), r.width(), kH * zoom_);
        const QRectF inner = head.adjusted((n.bypass >= 0 ? kFlag : 6) * zoom_ + 3, 2, -((n.display >= 0 ? kFlag : 6) * zoom_ + 3), -2);
        p.setFont(title);
        p.setPen(off ? QColor(170, 170, 170) : QColor(244, 244, 244));
        // Far out there is room for the name alone.
        const bool both = zoom_ > 0.6;
        const QRectF top(inner.left(), inner.top(), inner.width(), inner.height() * (both ? 0.56 : 1.0));
        p.drawText(top, Qt::AlignVCenter | Qt::AlignHCenter, QFontMetrics(title).elidedText(n.label, Qt::ElideMiddle, int(top.width())));
        p.setFont(small);
        if (!both) continue;
        p.setPen(QColor(214, 214, 214, off ? 130 : 200));
        const QRectF bottom(inner.left(), top.bottom() - 1, inner.width(), inner.height() * 0.44);
        p.drawText(bottom, Qt::AlignVCenter | Qt::AlignHCenter, QFontMetrics(small).elidedText(n.type, Qt::ElideRight, int(bottom.width())));
        if (!n.info.isEmpty()) {
            p.setPen(QColor(168, 168, 172));
            // A wire leaves from the middle of the underside, where the line would be: with one, the line starts
            // beside it, on the side the wire does not turn to.
            bool feeds = false, turns_right = false, turns_left = false;
            for (const auto& w : wires_) {
                if (w.first != n.id || !by.contains(w.second)) continue;
                feeds = true;
                const qreal to = nodes_[by[w.second]].pos.x();
                turns_right = turns_right || to > n.pos.x();
                turns_left = turns_left || to <= n.pos.x();
            }
            // The line may reach past its node on both sides, but only half way to the next node in the row, so two
            // long lines side by side never run into each other.
            qreal reach = r.width() / 2 + 60 * zoom_;
            for (const auto& m : nodes_) {
                if (m.id == n.id) continue;
                const QRectF o = box(m);
                if (qAbs(o.center().y() - r.center().y()) < r.height())
                    reach = qMin(reach, qMax(r.width() / 2, qAbs(o.center().x() - r.center().x()) / 2 - 4 * zoom_));
            }
            const qreal y = r.bottom() + 5 * zoom_, clear = 11 * zoom_, half = reach - clear;
            if (!feeds)
                p.drawText(QRectF(r.center().x() - reach, y, 2 * reach, 14 * zoom_), Qt::AlignHCenter | Qt::AlignTop, QFontMetrics(small).elidedText(n.info, Qt::ElideRight, int(2 * reach)));
            else if (turns_right && !turns_left)
                p.drawText(QRectF(r.center().x() - clear - half, y, half, 14 * zoom_), Qt::AlignRight | Qt::AlignTop, QFontMetrics(small).elidedText(n.info, Qt::ElideRight, int(half)));
            else
                p.drawText(QRectF(r.center().x() + clear, y, half, 14 * zoom_), Qt::AlignLeft | Qt::AlignTop, QFontMetrics(small).elidedText(n.info, Qt::ElideRight, int(half)));
        }
    }
    // The buttons: what a node does at a click (Run, Download). Drawn after every node, so a node moved beside
    // another never hides its neighbour's button; a click there is the button's too. Far out it is a pill with no
    // word in it, still there to click.
    p.setFont(small);
    for (const ContextNode& n : nodes_) {
        if (n.button.isNull()) continue;
        const QRectF b = action_rect(n);
        if (!b.intersects(rect())) continue;
        p.setPen(QPen(QColor(22, 22, 24), 1));
        p.setBrush(QColor(232, 200, 110));
        p.drawRoundedRect(b, b.height() / 2, b.height() / 2);
        if (zoom_ <= 0.6) continue;
        p.setPen(QColor(30, 30, 30));
        p.drawText(b, Qt::AlignCenter, n.actions.first().first);
    }
    if (mode_ == Mode::Marquee) {
        p.setPen(QPen(Qt::white, 1, Qt::DashLine));
        p.setBrush(Qt::NoBrush);
        p.drawRect(QRectF(press_, last_).normalized());
    }
    if (nodes_.isEmpty()) {
        p.setFont(font());
        p.setPen(QColor(170, 170, 170));
        const QString c = owner_->context();
        const QString what = c == "geometry" ? "Select an object, then open Geometry, to see what makes its geometry."
                           : c == "scene" ? "The scene is empty. Press Tab to add an object."
                           : "Nothing here yet. Press Tab to add a node.";
        p.drawText(rect(), Qt::AlignCenter, what);
    }
}

void ContextCanvas::select_in_scene(bool add) {
    QJsonArray names;
    for (const ContextNode& n : nodes_)
        if (sel_.contains(n.id))
            for (const QString& s : n.select) names.append(s);
    if (names.isEmpty()) {
        if (!add) exec("select", QJsonObject{{"clear", true}});
        return;
    }
    exec("select", QJsonObject{{"args", names}, {add ? "add" : "replace", true}});
}

void ContextCanvas::toggle_in_scene(const ContextNode& n) {
    QJsonArray names;
    for (const QString& s : n.select) names.append(s);
    if (names.isEmpty()) return;
    // Lit, all of it leaves the selection (a skeleton with one joint selected too); unlit, all of it joins.
    exec("select", QJsonObject{{"args", names}, {n.selected ? "deselect" : "add", true}});
}

void ContextCanvas::mousePressEvent(QMouseEvent* e) {
    setFocus();
    press_ = last_ = e->position();
    moved_ = false;
    const int hit = node_at(e->position());
    if (e->button() == Qt::MiddleButton || (e->button() == Qt::LeftButton && (e->modifiers() & Qt::AltModifier))) {
        mode_ = Mode::Pan;
        return;
    }
    int row_node = -1;
    const int row = row_at(e->position(), &row_node);
    if (e->button() == Qt::RightButton && row >= 0 && !nodes_[row_node].rows[row].actions.isEmpty()) {
        // On a row of a node's list, what can be done to that one edit.
        row_menu(row_node, row, e->globalPosition().toPoint());
        return;
    }
    if (e->button() == Qt::RightButton) {
        // On a node that offers things, those; anywhere else, what the context can make.
        if (hit >= 0 && (!nodes_[hit].actions.isEmpty() || nodes_[hit].swatch == "render")) {
            QMenu menu(this);
            for (const auto& a : nodes_[hit].actions) {
                const QString src = a.second;
                menu.addAction(a.first, [src] {
                    mel(src + ";");
                    Host::get()->poke();
                });
            }
            // The live preview is paused and resumed here: a heavy scene need not render on every change.
            if (nodes_[hit].swatch == "render") {
                if (!nodes_[hit].actions.isEmpty()) menu.addSeparator();
                menu.addAction(preview_paused_ ? "Resume Live Preview" : "Pause Live Preview", [this] {
                    mel(QString("optionVar -iv azContextPreviewPaused %1;").arg(preview_paused_ ? 0 : 1));
                    preview_timer_->start(0);
                    update();
                });
            }
            menu.exec(e->globalPosition().toPoint());
            return;
        }
        tool_menu(e->globalPosition().toPoint());
        return;
    }
    if (e->button() != Qt::LeftButton) return;
    if (const int b = action_at(e->position()); b >= 0) {
        mel(nodes_[b].actions.first().second + ";");
        Host::get()->poke();
        return;
    }
    // A port starts a wire: down from the lower one, up from the upper one.
    bool out = true;
    if (const int at = port_at(e->position(), &out); at >= 0) {
        mode_ = Mode::Wire;
        wire_from_ = at;
        wire_out_ = out;
        update();
        return;
    }
    if (hit < 0) {
        mode_ = Mode::Marquee;
        return;
    }
    // A row's square: one click turns that edit on or off.
    if (row >= 0 && nodes_[row_node].rows[row].index >= 0 && row_check(nodes_[row_node], row).adjusted(-3, -3, 3, 3).contains(e->position())) {
        const ContextRow& r = nodes_[row_node].rows[row];
        if (!r.actions.isEmpty()) {
            mel(r.actions.first().second + ";");
            Host::get()->poke();
        }
        return;
    }
    const ContextNode& n = nodes_[hit];
    // A flag: one click turns it.
    if (n.display >= 0 && flag_rect(n, true).contains(e->position())) {
        mel(QString("setAttr %1.visibility %2;").arg(n.name).arg(n.display == 1 ? 0 : 1));
        return;
    }
    if (n.bypass >= 0 && flag_rect(n, false).contains(e->position())) {
        mel(QString("setAttr %1.nodeState %2;").arg(n.name).arg(n.bypass == 1 ? 0 : 1));
        return;
    }
    shift_press_ = e->modifiers() & Qt::ShiftModifier;
    if (!shift_press_ && !sel_.contains(n.id)) sel_ = {n.id};
    press_id_ = n.id;
    mode_ = Mode::Move;
    update();
}

void ContextCanvas::mouseMoveEvent(QMouseEvent* e) {
    const QPointF d = e->position() - last_;
    last_ = e->position();
    switch (mode_) {
    case Mode::Pan:
        pan_ += d;
        touched_ = true;
        break;
    case Mode::Move: {
        if (!moved_ && (e->position() - press_).manhattanLength() < 4) return;
        moved_ = true;
        QHash<QString, QPointF>& placed = placed_[network_key_];
        for (ContextNode& n : nodes_)
            if (sel_.contains(n.id)) {
                n.pos += d / zoom_;
                placed[n.id] = n.pos;
            }
        break;
    }
    case Mode::Marquee:
    case Mode::Wire:
        break;
    case Mode::None: {
        // A row's whole text, which the node's width may cut short (a stage light's links, say), over it.
        int row_node = -1;
        if (const int row = row_at(e->position(), &row_node); row >= 0)
            QToolTip::showText(e->globalPosition().toPoint(), nodes_[row_node].rows[row].text, this);
        else
            QToolTip::hideText();
        bool out = true;
        const int at = port_at(e->position(), &out);
        if (at == hover_ && (at < 0 || out == hover_out_)) return;
        hover_ = at;
        hover_out_ = out;
        break;
    }
    }
    update();
}

void ContextCanvas::mouseReleaseEvent(QMouseEvent* e) {
    const Mode was = mode_;
    mode_ = Mode::None;
    if (was == Mode::Marquee) {
        const QRectF area = QRectF(press_, e->position()).normalized();
        // With Shift the box adds to the scene's selection, whatever else is in it.
        const bool add = e->modifiers() & Qt::ShiftModifier;
        sel_.clear();
        if (area.width() > 3 || area.height() > 3)
            for (const ContextNode& n : nodes_)
                if (area.intersects(box(n))) sel_.insert(n.id);
        select_in_scene(add);
        if (add) sync_selection();
    } else if (was == Mode::Move && moved_) {
        // A node dragged without being selected first is selected by the drag.
        QSet<QString> lit;
        for (const ContextNode& n : nodes_)
            if (n.selected) lit.insert(n.id);
        if (!shift_press_ && sel_ != lit) select_in_scene(false);
    } else if (was == Mode::Move && !moved_) {
        if (shift_press_) {
            for (const ContextNode& n : nodes_)
                if (n.id == press_id_) {
                    toggle_in_scene(n);
                    break;
                }
        } else {
            // A click on one of several selected nodes leaves that one selected.
            if (!press_id_.isEmpty()) sel_ = {press_id_};
            select_in_scene(false);
        }
    } else if (was == Mode::Wire) {
        const int to = node_at(e->position());
        const int from = wire_from_;
        wire_from_ = -1;
        hover_ = -1;
        // A wire always runs from a lower port to an upper one, whichever end it was pulled from.
        if (to >= 0 && to != from) drop_wire(wire_out_ ? from : to, wire_out_ ? to : from, e->globalPosition().toPoint());
        else if (to < 0 && from >= 0 && (e->position() - press_).manhattanLength() > 12) drop_on_nothing(from, wire_out_, e->globalPosition().toPoint());
    }
    update();
}

void ContextCanvas::drop_wire(int from, int to, QPoint global) {
    const QJsonArray options = query("contextConnect", arg_text(QJsonObject{{"context", owner_->context()}, {"root", owner_->root()}, {"from", nodes_[from].name}, {"to", nodes_[to].name}})).toArray();
    if (options.isEmpty()) return;
    if (options.size() == 1) {
        run_as_one(options.at(0).toArray().at(0).toString(), options.at(0).toArray().at(1).toString());
        return;
    }
    QMenu menu(this);
    for (const QJsonValue& v : options) {
        const QString label = v.toArray().at(0).toString(), src = v.toArray().at(1).toString();
        menu.addAction(label, [label, src] { run_as_one(label, src); });
    }
    menu.exec(global);
}

void ContextCanvas::drop_on_nothing(int from, bool output, QPoint global) {
    const QJsonArray tools = query("contextOffer", arg_text(QJsonObject{{"context", owner_->context()}, {"root", owner_->root()}, {"from", nodes_[from].name}, {"side", output ? "out" : "in"}})).toArray();
    if (!tools.isEmpty()) make_menu(global, tools);
}

int ContextCanvas::port_at(QPointF at, bool* output) const {
    const double reach = 9 * qMax(1.0, zoom_);
    for (int i = nodes_.size() - 1; i >= 0; --i)
        for (const bool out : {true, false})
            if (QLineF(port(nodes_[i], out), at).length() < reach) {
                *output = out;
                return i;
            }
    return -1;
}

void ContextCanvas::dive(const ContextNode& n) {
    if (n.dives) owner_->open(n.dive_context, n.dive_root);
    else if (n.edge && n.home != owner_->context()) owner_->open(n.home);
}

void ContextCanvas::mouseDoubleClickEvent(QMouseEvent* e) {
    // On a row: its settings.
    int row_node = -1;
    if (const int row = row_at(e->position(), &row_node); row >= 0) {
        if (!nodes_[row_node].rows[row].settings.isEmpty()) edit_settings(row_node, row);
        return;
    }
    const int hit = node_at(e->position());
    if (hit >= 0) dive(nodes_[hit]);
}

void ContextCanvas::leaveEvent(QEvent*) {
    if (hover_ < 0) return;
    hover_ = -1;
    update();
}

void ContextCanvas::wheelEvent(QWheelEvent* e) {
    const QPointF g = to_graph(e->position());
    zoom_ = qBound(0.15, zoom_ * std::exp(e->angleDelta().y() / 800.0), 2.5);
    pan_ = e->position() - g * zoom_;
    touched_ = true;
    update();
}

void ContextCanvas::row_menu(int node, int row, QPoint global) {
    const ContextRow r = nodes_[node].rows[row];
    QMenu menu(this);
    menu.setObjectName("contextRowMenu");
    for (const auto& a : r.actions) {
        const QString src = a.second;
        if (src.isEmpty()) {
            // Settings...: the editor, not a command.
            menu.addAction(a.first, [this, node, row] { edit_settings(node, row); });
            continue;
        }
        menu.addAction(a.first, [src] {
            mel(src + ";");
            Host::get()->poke();
        });
    }
    menu.exec(global);
}

void ContextCanvas::edit_settings(int node, int row) {
    if (node < 0 || node >= nodes_.size() || row < 0 || row >= nodes_[node].rows.size()) return;
    // A copy: the network is read again while the window is up, and nodes_ with it.
    const ContextRow r = nodes_[node].rows[row];
    if (r.settings.isEmpty() || r.set.isEmpty()) return;
    QDialog dialog(this);
    dialog.setObjectName("contextEditSettings");
    dialog.setWindowTitle(QString("%1: %2").arg(nodes_[node].label, r.text));
    auto* form = new QFormLayout;
    QVector<QPair<QString, QWidget*>> fields;
    QHash<QString, QString> was;
    for (const QJsonValue& v : r.settings) {
        const QJsonArray s = v.toArray();
        const QString name = s.at(0).toString(), kind = s.at(1).toString(), text = s.at(2).toString();
        was[name] = text;
        QWidget* w;
        if (kind == "bool") {
            auto* box = new QCheckBox(&dialog);
            box->setChecked(text == "1");
            w = box;
        } else {
            auto* line = new QLineEdit(text, &dialog);
            line->setObjectName("setting_" + name);
            line->setMinimumWidth(fontMetrics().horizontalAdvance(QString(28, '0')));
            line->setCursorPosition(0);
            w = line;
        }
        form->addRow(name, w);
        fields.append({name, w});
    }
    auto* buttons = new QDialogButtonBox(QDialogButtonBox::Ok | QDialogButtonBox::Cancel, &dialog);
    connect(buttons, &QDialogButtonBox::accepted, &dialog, &QDialog::accept);
    connect(buttons, &QDialogButtonBox::rejected, &dialog, &QDialog::reject);
    auto* layout = new QVBoxLayout(&dialog);
    // What is edited, inside the window too: a window manager may not show its title.
    // An edit of the modelling node by its number; any other row (a stage's render settings, a product) by its text.
    const QString what = r.index >= 0 ? QString("%1, edit %2: %3").arg(nodes_[node].label).arg(r.index + 1).arg(r.text.section(". ", 1))
                                      : QString("%1: %2").arg(nodes_[node].label, r.text.trimmed());
    auto* head = new QLabel(what, &dialog);
    QFont bold = head->font();
    bold.setBold(true);
    head->setFont(bold);
    layout->addWidget(head);
    layout->addLayout(form);
    layout->addWidget(buttons);
    if (dialog.exec() != QDialog::Accepted) return;
    auto quoted = [](QString t) { return "\"" + t.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n") + "\""; };
    QStringList pairs;
    for (const auto& f : fields) {
        QString now;
        if (auto* box = qobject_cast<QCheckBox*>(f.second)) now = box->isChecked() ? "1" : "0";
        else now = static_cast<QLineEdit*>(f.second)->text();
        if (now == was.value(f.first)) continue;
        pairs << "-setting " + quoted(f.first) + " " + quoted(now);
    }
    // Nothing changed: nothing runs.
    if (pairs.isEmpty()) return;
    QString src = r.set;
    src.replace("{settings}", pairs.join(" "));
    mel(src + ";");
    Host::get()->poke();
}

// The Tab menu: what this context can make, narrowed as you type.
void ContextCanvas::tool_menu(QPoint global) {
    make_menu(global, tools_);
}

void ContextCanvas::make_menu(QPoint global, const QJsonArray& tools) {
    if (tools.isEmpty()) return;
    new_at_ = to_graph(mapFromGlobal(global)) - QPointF(kW / 2, kH / 2);
    QMenu menu(this);
    menu.setObjectName("contextToolMenu");
    auto* field = new QLineEdit(&menu);
    field->setPlaceholderText("Search");
    field->setClearButtonEnabled(true);
    auto* field_action = new QWidgetAction(&menu);
    field_action->setDefaultWidget(field);
    menu.addAction(field_action);
    QList<QAction*> items, heads;
    QString group;
    for (const QJsonValue& v : tools) {
        const QJsonArray t = v.toArray();
        if (t.at(0).toString() != group) {
            group = t.at(0).toString();
            // The themes draw a section as a bare line, its name left out: the name is a label of its own under the line.
            if (!items.isEmpty()) heads << menu.addSeparator();
            auto* head = new QLabel(group, &menu);
            head->setObjectName("contextMenuHead");
            head->setEnabled(false);
            head->setContentsMargins(12, 4, 12, 1);
            QFont bold = head->font();
            bold.setBold(true);
            head->setFont(bold);
            auto* head_action = new QWidgetAction(&menu);
            head_action->setDefaultWidget(head);
            head_action->setEnabled(false);
            menu.addAction(head_action);
            heads << head_action;
        }
        const QString label = t.at(1).toString(), src = t.at(2).toString();
        QAction* a = menu.addAction(label, [this, label, src] {
            run_as_one(label, src, &place_new_);
            Host::get()->poke();
        });
        a->setData(group);
        items << a;
    }
    connect(field, &QLineEdit::textChanged, &menu, [items, heads](const QString& text) {
        const QString want = text.trimmed();
        for (QAction* a : items) a->setVisible(want.isEmpty() || a->text().contains(want, Qt::CaseInsensitive) || a->data().toString().contains(want, Qt::CaseInsensitive));
        for (QAction* h : heads) h->setVisible(want.isEmpty());
    });
    connect(field, &QLineEdit::returnPressed, &menu, [items, &menu] {
        for (QAction* a : items)
            if (a->isVisible()) {
                menu.close();
                a->trigger();
                return;
            }
    });
    field->setFocus();
    menu.exec(global);
}

void ContextCanvas::keyPressEvent(QKeyEvent* e) {
    switch (e->key()) {
    case Qt::Key_Tab:
        tool_menu(QCursor::pos());
        break;
    case Qt::Key_Return:
    case Qt::Key_Enter:
    case Qt::Key_I:
        for (const ContextNode& n : nodes_)
            if (sel_.contains(n.id)) {
                dive(n);
                break;
            }
        break;
    case Qt::Key_U:
        owner_->up();
        break;
    case Qt::Key_F:
        frame_selection();
        break;
    case Qt::Key_A:
        touched_ = false;
        frame_all();
        break;
    case Qt::Key_L:
        // Back to the laid out network: forget where nodes were dragged.
        placed_.remove(network_key_);
        owner_->refresh();
        frame_all();
        break;
    case Qt::Key_Delete:
    case Qt::Key_Backspace: {
        QJsonArray names;
        for (const ContextNode& n : nodes_)
            if (sel_.contains(n.id))
                for (const QString& s : n.select) names.append(s);
        if (!names.isEmpty()) exec("delete", QJsonObject{{"args", names}});
        break;
    }
    default:
        QWidget::keyPressEvent(e);
    }
}

QWidget* make_context_view(QWidget* parent) {
    return new ContextView(parent);
}

} // namespace az
