// The Trax Editor: a character's scheduled clips over time, with their source and timeline ranges, moved, trimmed and
// time-scaled over the existing character/clip/clipSchedule commands.
#pragma once
#include <QJsonArray>
#include <QSet>
#include <QVector>
#include <QWidget>

namespace az {

struct TraxClip {
    QString name, source;
    int index = 0, track = 0;
    double start = 1, end = 2, sourceStart = 1, sourceEnd = 2;
    double scale = 1, weight = 1, preCycle = 0, postCycle = 1;
    bool enabled = true, mute = false, solo = false, relative = false;
    QJsonArray blends;
};

struct TraxCharacter {
    QString name, path;
    bool current = false;
    QVector<TraxClip> clips;
    QStringList sources;
};

class TraxCanvas : public QWidget {
    Q_OBJECT
public:
    explicit TraxCanvas(QWidget* parent = nullptr);
    void set_data(const QVector<TraxCharacter>& chars, double time, double fps);
    void frame_all();
    void frame_range(double a, double b);
    void center_time(double t);
    void select_clip(const QString& name);
    void highlight_clip(const QString& name);
    void deselect_all();
    void set_row_height(int h);
    QSize sizeHint() const override;
signals:
    void edited();
protected:
    void paintEvent(QPaintEvent*) override;
    void mousePressEvent(QMouseEvent*) override;
    void mouseMoveEvent(QMouseEvent*) override;
    void mouseReleaseEvent(QMouseEvent*) override;
    void wheelEvent(QWheelEvent*) override;
    void keyPressEvent(QKeyEvent*) override;
    void resizeEvent(QResizeEvent*) override;
private:
    int tracks_of(int ci) const;
    int character_height(int ci) const;
    int header_top(int ci) const;
    int track_top(int ci, int track) const;
    int soundtrack_top(int ci) const;
    double x_of(double frame) const;
    double frame_at(double x) const;
    QRectF clip_rect(int ci, const TraxClip& k) const;
    QPair<int, int> clip_at(QPointF p) const;
    // Which corner number a point grabs: 0 the body, 1 source start, 2 source end, 3 timeline start, 4 timeline end.
    int corner_at(int ci, int ki, QPointF p) const;
    TraxClip preview(int ci, int ki) const;
    // The largest requested track move that keeps every selected clip on a free stretch of track.
    int track_delta(int requested) const;
    bool track_free(int ci, int ki, int track, double df) const;
    void apply_edit();
    void sync_selection();
    QVector<TraxCharacter> chars_;
    QSet<QPair<int, int>> sel_;
    double time_ = 1, fps_ = 24, t0_ = 0, tpp_ = 2;
    int row_h_ = 26, header_h_ = 18, ruler_h_ = 20, left_w_ = 110;
    bool framed_ = false;
    enum class Mode { None, Move, SourceStart, SourceEnd, TimelineStart, TimelineEnd, Scrub, Pan };
    Mode mode_ = Mode::None;
    QPair<int, int> grabbed_{-1, -1};
    QPointF press_, last_;
    double drag_frames_ = 0;
    int drag_tracks_ = 0;
};

class TraxEditor : public QWidget {
    Q_OBJECT
public:
    explicit TraxEditor(QWidget* parent = nullptr);
    void refresh();
    // A UI request from clipEditor: TraxFrameAll, TraxFrameRange|a|b, TraxSelectClip|name, TraxHighlightClip|name,
    // TraxDeselectAll, TraxSelectBlend|i|j.
    void handle(const QString& name, const QString& payload);
private:
    TraxCanvas* canvas_ = nullptr;
};

} // namespace az
