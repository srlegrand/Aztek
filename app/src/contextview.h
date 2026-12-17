// The Context View: the scene's own nodes one context at a time, each as a network that flows top down. Aztek's own;
// the reference has no such editor. It stores nothing: the host reads every network off the scene (context_graph.rs),
// and everything done here runs the command a menu or a script would.
#pragma once
#include <QHash>
#include <QImage>
#include <QJsonArray>
#include <QJsonObject>
#include <QPointF>
#include <QSet>
#include <QVector>
#include <QWidget>

class QHBoxLayout;
class QTabBar;
class QTimer;

namespace az {

class ContextCanvas;

class ContextView : public QWidget {
    Q_OBJECT
public:
    explicit ContextView(QWidget* parent = nullptr);
    // Shows a context ("scene", "geometry", "simulation", "rig", "materials", "lighting", "compute", "ml", "realtime") and, for the scene
    // and geometry contexts, the group or object it is of.
    void open(const QString& context, const QString& root = QString());
    QString context() const { return context_; }
    QString root() const { return root_; }
    void refresh();
    // One level up: out of an object or group to the scene around it.
    void up();
private:
    friend class ContextCanvas;
    void rebuild_bars(const QJsonObject& data);
    // The buttons a context keeps at the top left of the network, whatever is panned or zoomed (Real-Time's Play and
    // Build): the host says which (`bar` of `contextNetwork`).
    void rebuild_buttons(const QJsonArray& bar);
    QString context_ = "scene", root_;
    QTabBar* tab_bar_ = nullptr;
    QHBoxLayout* crumbs_ = nullptr;
    ContextCanvas* canvas_ = nullptr;
    QJsonArray crumb_data_;
    QString bars_key_;
    QWidget* buttons_ = nullptr;
    QString buttons_key_;
    // Ticks while work goes on in the background (a download, a model running), to show how far it is.
    QTimer* busy_ = nullptr;
};

// One row of a node's list (the modelling node's edits): what it says, whether it is on, its menu, and the settings an
// editor shows ([name, kind, text]) with the command that sets them (`{settings}` stands for the pairs).
struct ContextRow {
    QString text;
    bool on = true;
    int index = -1; // -1: a row that only says how many more there are.
    QVector<QPair<QString, QString>> actions;
    QJsonArray settings;
    QString set;
};

struct ContextNode {
    QString id, name, label, type, home, info;
    bool edge = false;
    bool loose = false; // Fed by the network and leading nowhere yet: cut out of a history by a rewire.
    int display = -1, bypass = -1; // -1: the node has no such flag.
    QString dive_context, dive_root;
    bool dives = false;
    // The scene's selection, as the host reads it: this node, or something beneath it (a group around what is selected).
    bool selected = false, holds = false;
    QStringList select;
    // What the node offers at a click: label and MEL. The first is its button.
    QVector<QPair<QString, QString>> actions;
    // Where the button sits, from the node's corner, in the network's units. The host places it and keeps the next
    // node in the row clear of it.
    QRectF button;
    QVector<ContextRow> rows;
    // The picture under its name, as Harold draws it: "ball" for a material, "flat" for a texture, "render" for the
    // renderer's settings (the live preview of the scene), empty for none.
    QString swatch;
    QPointF pos;
};

class ContextCanvas : public QWidget {
    Q_OBJECT
public:
    explicit ContextCanvas(ContextView* owner);
    void load(const QJsonObject& data, bool new_network);
    void frame_all();
    // Frames what is selected (and the groups around a selection), or the whole network when nothing here is.
    void frame_selection();
    // Room kept free at the top when the network is framed: the context's buttons stand there.
    void set_top_room(int pixels);
protected:
    void paintEvent(QPaintEvent*) override;
    void mousePressEvent(QMouseEvent*) override;
    void mouseMoveEvent(QMouseEvent*) override;
    void mouseReleaseEvent(QMouseEvent*) override;
    void mouseDoubleClickEvent(QMouseEvent*) override;
    void leaveEvent(QEvent*) override;
    void wheelEvent(QWheelEvent*) override;
    void keyPressEvent(QKeyEvent*) override;
    bool focusNextPrevChild(bool) override { return false; } // Tab opens the menu.
    void resizeEvent(QResizeEvent*) override;
private:
    QPointF to_screen(QPointF p) const { return p * zoom_ + pan_; }
    QPointF to_graph(QPointF p) const { return (p - pan_) / zoom_; }
    QRectF box(const ContextNode& n) const;
    QRectF flag_rect(const ContextNode& n, bool right) const;
    QRectF action_rect(const ContextNode& n) const;
    // What a node takes up in the network: the node, the line under it and its button.
    QRectF extent(const ContextNode& n) const;
    int action_at(QPointF at) const;
    // The node's height in the network's units: its name and type, then its rows.
    double node_height(const ContextNode& n) const;
    QRectF row_rect(const ContextNode& n, int row) const;
    // The square that turns a row on or off.
    QRectF row_check(const ContextNode& n, int row) const;
    // Which row of which node is under the pointer: the row, or -1, and the node in *node.
    int row_at(QPointF at, int* node) const;
    void row_menu(int node, int row, QPoint global);
    // A small window with a field for each of the row's settings; OK sets what changed, as one step of undo.
    void edit_settings(int node, int row);
    QPointF port(const ContextNode& n, bool output) const;
    int node_at(QPointF at) const;
    void select_in_scene(bool add);
    // Shift click: the node joins the scene's selection or leaves it; what is selected elsewhere stays.
    void toggle_in_scene(const ContextNode& n);
    void frame(const QRectF& all);
    void tool_menu(QPoint global);
    // A menu of things to make ([group, label, MEL]), narrowed as you type; what is made lands at `global`.
    void make_menu(QPoint global, const QJsonArray& tools);
    // Which port of which node is under the pointer: the node's index, or -1, and whether it is the one below.
    int port_at(QPointF at, bool* output) const;
    // A wire let go over nothing: what can be added at that port, if anything.
    void drop_on_nothing(int from, bool output, QPoint global);
    void dive(const ContextNode& n);
    void drop_wire(int from, int to, QPoint global);
    void sync_selection();
    // Where a node's swatch is drawn, on screen.
    QRectF swatch_rect(const ContextNode& n) const;
    // Has the next swatch that is out of date and on screen drawn, one at a time and on a thread of Harold's, so the
    // view stays free to use.
    void render_next_swatch();
    // The renderer's settings show Harold's live picture of the scene (`haroldPreview`): asked for while it refines,
    // and again after each change to the scene, while the view is shown and the node is on screen.
    QRectF preview_rect(const ContextNode& n) const;
    void tick_preview();
    void stop_preview();

    ContextView* owner_;
    QVector<ContextNode> nodes_;
    QVector<QPair<QString, QString>> wires_;
    QJsonArray tools_;
    QSet<QString> sel_;
    // Where the user put nodes, by network (context and root) and node: kept for the session.
    QHash<QString, QHash<QString, QPointF>> placed_;
    QString network_key_;
    QString scene_; // Which scene the network was read off (`scene` of `contextNetwork`).
    QPointF pan_{40, 30};
    double zoom_ = 1.0;
    bool framed_ = false;
    int top_room_ = 0;
    bool touched_ = false; // The user panned or zoomed: the view is theirs until a new network or F.
    enum class Mode { None, Pan, Move, Marquee, Wire } mode_ = Mode::None;
    QPointF press_, last_;
    int wire_from_ = -1;
    bool wire_out_ = true; // The wire being dragged left a node's lower port; false, its upper one.
    int hover_ = -1;       // The node whose port the pointer is over, and which port.
    bool hover_out_ = true;
    bool moved_ = false;
    bool shift_press_ = false;
    QString press_id_;
    QPointF new_at_;
    bool place_new_ = false;
    // Swatches by node: the signature each was drawn at and the picture (null when Harold had nothing to show), and
    // the signature each node has now. A swatch is drawn again only when the two differ.
    struct Swatch {
        QString signature;
        QImage image;
    };
    QHash<QString, Swatch> swatches_;
    QHash<QString, QString> swatch_wanted_;
    QTimer* swatch_timer_ = nullptr;
    // The live preview: the node that shows it, its picture and how it stands, and whether the user paused it.
    QString preview_node_;
    QImage preview_image_;
    QString preview_status_;
    bool preview_failed_ = false;
    bool preview_running_ = false;
    bool preview_paused_ = false;
    QTimer* preview_timer_ = nullptr;
protected:
    void hideEvent(QHideEvent*) override;
    void showEvent(QShowEvent*) override;
};

// The Context View as an editor window's content, for the panel menus and the workspace.
QWidget* make_context_view(QWidget* parent);

} // namespace az
