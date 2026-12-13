#include "traxeditor.h"
#include "host.h"

#include <QFrame>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QPainter>
#include <QScrollArea>
#include <QToolBar>
#include <QVBoxLayout>
#include <QWheelEvent>
#include <cmath>

namespace az {

TraxCanvas::TraxCanvas(QWidget* parent) : QWidget(parent) {
    setObjectName("traxCanvas");
    setFocusPolicy(Qt::StrongFocus);
    setMouseTracking(true);
    setMinimumWidth(400);
}

int TraxCanvas::tracks_of(int ci) const {
    int max = 0;
    for (int ki = 0; ki < chars_[ci].clips.size(); ++ki) max = qMax(max, preview(ci, ki).track);
    return max + 1;
}

int TraxCanvas::character_height(int ci) const {
    // The header, one row per track, and the Soundtrack.
    return header_h_ + (tracks_of(ci) + 1) * row_h_;
}

int TraxCanvas::header_top(int ci) const {
    int y = ruler_h_;
    for (int i = 0; i < ci && i < chars_.size(); ++i) y += character_height(i);
    return y;
}

int TraxCanvas::track_top(int ci, int track) const {
    return header_top(ci) + header_h_ + track * row_h_;
}

int TraxCanvas::soundtrack_top(int ci) const {
    return header_top(ci) + header_h_ + tracks_of(ci) * row_h_;
}

double TraxCanvas::x_of(double frame) const { return left_w_ + (frame - t0_) * tpp_; }

double TraxCanvas::frame_at(double x) const { return t0_ + (x - left_w_) / qMax(1e-9, tpp_); }

QRectF TraxCanvas::clip_rect(int ci, const TraxClip& k) const {
    double x0 = x_of(k.start), x1 = x_of(k.end);
    return QRectF(x0, track_top(ci, k.track) + 1, qMax(2.0, x1 - x0), row_h_ - 3);
}

QPair<int, int> TraxCanvas::clip_at(QPointF p) const {
    for (int ci = chars_.size() - 1; ci >= 0; --ci)
        for (int ki = chars_[ci].clips.size() - 1; ki >= 0; --ki)
            if (clip_rect(ci, preview(ci, ki)).contains(p)) return {ci, ki};
    return {-1, -1};
}

int TraxCanvas::corner_at(int ci, int ki, QPointF p) const {
    QRectF r = clip_rect(ci, preview(ci, ki));
    double w = qMin(24.0, r.width() / 2.0);
    if (p.x() >= r.left() && p.x() <= r.left() + w) {
        if (p.y() <= r.top() + 11) return 1;
        if (p.y() >= r.bottom() - 11) return 3;
    }
    if (p.x() >= r.right() - w && p.x() <= r.right()) {
        if (p.y() <= r.top() + 11) return 2;
        if (p.y() >= r.bottom() - 11) return 4;
    }
    return 0;
}

TraxClip TraxCanvas::preview(int ci, int ki) const {
    TraxClip k = chars_[ci].clips[ki];
    if (mode_ == Mode::Move && sel_.contains({ci, ki})) {
        k.start += drag_frames_;
        k.end += drag_frames_;
        k.track = qMax(0, k.track + drag_tracks_);
        return k;
    }
    if (mode_ == Mode::None || grabbed_ != qMakePair(ci, ki)) return k;
    const TraxClip& o = chars_[ci].clips[ki];
    switch (mode_) {
    case Mode::SourceStart:
        k.sourceStart = qMin(o.sourceStart + drag_frames_, o.sourceEnd - 1);
        k.start = o.start + (k.sourceStart - o.sourceStart) * o.scale;
        k.end = o.end;
        break;
    case Mode::SourceEnd:
        k.sourceEnd = qMax(o.sourceEnd + drag_frames_, o.sourceStart + 1);
        break;
    case Mode::TimelineStart: {
        double ns = qMin(o.end - 1, o.start + drag_frames_);
        k.start = ns;
        k.scale = (o.end - ns) / qMax(1e-6, o.sourceEnd - o.sourceStart);
        break;
    }
    case Mode::TimelineEnd: {
        double ne = qMax(o.start + 1, o.end + drag_frames_);
        k.scale = (ne - o.start) / qMax(1e-6, o.sourceEnd - o.sourceStart);
        break;
    }
    default:
        break;
    }
    if (mode_ == Mode::SourceEnd || mode_ == Mode::TimelineStart || mode_ == Mode::TimelineEnd)
        k.end = k.start + qMax(0.0, k.sourceEnd - k.sourceStart) * k.scale;
    return k;
}

bool TraxCanvas::track_free(int ci, int ki, int track, double df) const {
    const TraxClip& k = chars_[ci].clips[ki];
    double s = k.start + df, e = k.end + df;
    for (int j = 0; j < chars_[ci].clips.size(); ++j) {
        if (j == ki || sel_.contains({ci, j})) continue;
        const TraxClip& o = chars_[ci].clips[j];
        if (o.track == track && !(o.end <= s || o.start >= e)) return false;
    }
    return true;
}

int TraxCanvas::track_delta(int requested) const {
    int d = requested;
    while (d != 0) {
        bool ok = true;
        for (auto it = sel_.begin(); it != sel_.end() && ok; ++it) {
            int ci = it->first, ki = it->second;
            int t = chars_[ci].clips[ki].track + d;
            if (t < 0 || !track_free(ci, ki, t, drag_frames_)) ok = false;
        }
        if (ok) break;
        d += d > 0 ? -1 : 1;
    }
    return d;
}

void TraxCanvas::frame_all() {
    double lo = 1e18, hi = -1e18;
    for (const TraxCharacter& c : chars_)
        for (const TraxClip& k : c.clips) {
            lo = qMin(lo, qMin(k.start, k.sourceStart));
            hi = qMax(hi, qMax(k.end, k.sourceEnd));
        }
    if (lo > hi) {
        lo = 1;
        hi = 100;
    }
    double span = qMax(10.0, hi - lo);
    tpp_ = qMax(0.02, qMax(400, width()) * 0.9 / span);
    t0_ = lo - span * 0.05;
    framed_ = true;
    update();
}

void TraxCanvas::frame_range(double a, double b) {
    double span = qMax(1.0, b - a);
    tpp_ = qMax(0.02, qMax(400, width()) * 0.9 / span);
    t0_ = a - span * 0.05;
    framed_ = true;
    update();
}

void TraxCanvas::center_time(double t) {
    t0_ = t - (qMax(0, width() - left_w_) / 2.0) / qMax(1e-9, tpp_);
    update();
}

void TraxCanvas::select_clip(const QString& name) {
    for (int ci = 0; ci < chars_.size(); ++ci)
        for (int ki = 0; ki < chars_[ci].clips.size(); ++ki)
            if (chars_[ci].clips[ki].name == name) {
                sel_.clear();
                sel_.insert({ci, ki});
                sync_selection();
                update();
                return;
            }
}

void TraxCanvas::highlight_clip(const QString& name) { select_clip(name); }

void TraxCanvas::deselect_all() {
    sel_.clear();
    sync_selection();
    update();
}

void TraxCanvas::set_row_height(int h) {
    row_h_ = qBound(16, h, 80);
    updateGeometry();
    update();
}

void TraxCanvas::sync_selection() {
    QString name;
    if (!sel_.isEmpty()) {
        auto it = sel_.begin();
        name = chars_[it->first].clips[it->second].name;
    }
    if (name.isEmpty()) exec_quiet("optionVar", QJsonObject{{"remove", "clipEditorHighlightedClip"}});
    else exec_quiet("optionVar", QJsonObject{{"stringValue", QJsonArray{"clipEditorHighlightedClip", name}}});
}

QSize TraxCanvas::sizeHint() const {
    int h = ruler_h_;
    for (int i = 0; i < chars_.size(); ++i) h += character_height(i);
    return QSize(900, qMax(h + 8, 240));
}

void TraxCanvas::set_data(const QVector<TraxCharacter>& chars, double time, double fps) {
    chars_ = chars;
    time_ = time;
    fps_ = qMax(1.0, fps);
    QSet<QPair<int, int>> keep;
    for (const auto& s : sel_)
        if (s.first < chars_.size() && s.second < chars_[s.first].clips.size()) keep.insert(s);
    sel_ = keep;
    if (!framed_) frame_all();
    updateGeometry();
    update();
}

void TraxCanvas::paintEvent(QPaintEvent*) {
    QPainter p(this);
    p.fillRect(rect(), QColor(58, 58, 58));
    QFont f = p.font();
    f.setPointSizeF(7.0);
    p.setFont(f);

    // Frame ruler along the top.
    p.fillRect(QRectF(0, 0, width(), ruler_h_), QColor(66, 66, 66));
    int step = 1;
    for (int s : {1, 2, 5, 10, 20, 50, 100, 200, 500, 1000})
        if (s * tpp_ >= 55) {
            step = s;
            break;
        }
    int first = int(std::floor(t0_ / step)) * step;
    for (int fr = first; x_of(fr) < width(); fr += step) {
        double x = x_of(fr);
        p.setPen(QColor(72, 72, 72));
        p.drawLine(QPointF(x, ruler_h_), QPointF(x, height()));
        p.setPen(QColor(205, 205, 205));
        p.drawText(QPointF(x + 2, 14), QString::number(fr));
    }
    p.setPen(QColor(90, 90, 90));
    p.drawLine(0, ruler_h_, width(), ruler_h_);

    // Characters, their tracks and the Soundtrack.
    for (int ci = 0; ci < chars_.size(); ++ci) {
        const TraxCharacter& c = chars_[ci];
        int hy = header_top(ci);
        p.fillRect(QRectF(0, hy, width(), header_h_), c.current ? QColor(72, 126, 178) : QColor(60, 105, 150));
        p.fillRect(QRectF(0, hy, left_w_, header_h_), c.current ? QColor(82, 140, 196) : QColor(68, 115, 162));
        p.setPen(Qt::white);
        p.drawText(QRectF(5, hy, left_w_ - 8, header_h_), Qt::AlignVCenter | Qt::AlignLeft, "v " + c.name);
        for (int t = 0; t < tracks_of(ci); ++t) {
            int ty = track_top(ci, t);
            p.fillRect(QRectF(0, ty, width(), row_h_), t % 2 ? QColor(63, 63, 63) : QColor(59, 59, 59));
            p.fillRect(QRectF(0, ty, left_w_, row_h_), QColor(52, 52, 52));
            p.setPen(QColor(205, 205, 205));
            p.drawText(QRectF(6, ty, left_w_ - 10, row_h_), Qt::AlignVCenter | Qt::AlignLeft, "L  S  M  ^  v");
            p.setPen(QColor(80, 80, 80));
            p.drawLine(0, ty + row_h_ - 1, width(), ty + row_h_ - 1);
        }
        int sy = soundtrack_top(ci);
        p.fillRect(QRectF(0, sy, width(), row_h_), QColor(44, 92, 44));
        p.fillRect(QRectF(0, sy, left_w_, row_h_), QColor(38, 78, 38));
        p.setPen(QColor(212, 232, 212));
        p.drawText(QRectF(6, sy, left_w_ - 10, row_h_), Qt::AlignVCenter | Qt::AlignLeft, "Soundtrack");
    }

    // Clips.
    for (int ci = 0; ci < chars_.size(); ++ci)
        for (int ki = 0; ki < chars_[ci].clips.size(); ++ki) {
            TraxClip k = preview(ci, ki);
            QRectF r = clip_rect(ci, k);
            if (r.right() < left_w_ || r.left() > width()) continue;
            bool selected = sel_.contains({ci, ki});
            QColor fill = !k.enabled ? QColor(112, 112, 112) : selected ? QColor(250, 240, 112) : QColor(112, 160, 200);
            p.fillRect(r, fill);
            p.setPen(selected ? QColor(245, 245, 245) : QColor(45, 75, 105));
            p.drawRect(r);
            p.save();
            p.setClipRect(r.adjusted(1, 0, -1, 0));
            p.setPen(Qt::black);
            p.drawText(QRectF(r.left() + 2, r.top(), r.width() / 2 - 2, 9), Qt::AlignLeft | Qt::AlignTop, QString::number(qRound(k.sourceStart)));
            p.drawText(QRectF(r.left() + r.width() / 2, r.top(), r.width() / 2 - 2, 9), Qt::AlignRight | Qt::AlignTop, QString::number(qRound(k.sourceEnd)));
            p.drawText(QRectF(r.left() + 2, r.top() + 7, r.width() - 4, 10), Qt::AlignCenter, k.name);
            p.drawText(QRectF(r.left() + 2, r.top() + 15, r.width() - 4, 9), Qt::AlignCenter, QString::number(qRound(k.scale * 100)) + "%");
            p.drawText(QRectF(r.left() + 2, r.bottom() - 9, r.width() / 2 - 2, 9), Qt::AlignLeft | Qt::AlignBottom, QString::number(qRound(k.start)));
            p.drawText(QRectF(r.left() + r.width() / 2, r.bottom() - 9, r.width() / 2 - 2, 9), Qt::AlignRight | Qt::AlignBottom, QString::number(qRound(k.end)));
            p.restore();
        }

    // The playhead.
    double px = x_of(time_);
    p.fillRect(QRectF(px - 1, 0, 2, height()), QColor(220, 60, 60));
}

void TraxCanvas::mousePressEvent(QMouseEvent* e) {
    setFocus();
    press_ = last_ = e->position();
    drag_frames_ = 0;
    drag_tracks_ = 0;
    if (e->button() == Qt::MiddleButton || (e->button() == Qt::LeftButton && (e->modifiers() & Qt::AltModifier))) {
        mode_ = Mode::Pan;
        return;
    }
    if (e->position().y() < ruler_h_) {
        mode_ = Mode::Scrub;
        exec_quiet("currentTime", QJsonObject{{"args", QJsonArray{std::round(frame_at(e->position().x()))}}});
        Host::get()->poke();
        return;
    }
    QPair<int, int> hit = clip_at(e->position());
    if (hit.first >= 0 && e->button() == Qt::LeftButton) {
        int corner = sel_.size() > 1 ? 0 : corner_at(hit.first, hit.second, e->position());
        if (corner) {
            sel_.clear();
            sel_.insert(hit);
            sync_selection();
            grabbed_ = hit;
            mode_ = corner == 1 ? Mode::SourceStart : corner == 2 ? Mode::SourceEnd : corner == 3 ? Mode::TimelineStart : Mode::TimelineEnd;
            update();
            return;
        }
        if (e->modifiers() & (Qt::ShiftModifier | Qt::ControlModifier)) {
            if (sel_.contains(hit)) sel_.remove(hit);
            else sel_.insert(hit);
            if (!sel_.contains(hit)) {
                mode_ = Mode::None;
                sync_selection();
                update();
                return;
            }
        } else if (!sel_.contains(hit)) {
            sel_.clear();
            sel_.insert(hit);
        }
        sync_selection();
        grabbed_ = hit;
        mode_ = Mode::Move;
        return;
    }
    if (e->button() == Qt::LeftButton) {
        sel_.clear();
        sync_selection();
        mode_ = Mode::None;
        update();
    }
}

void TraxCanvas::mouseMoveEvent(QMouseEvent* e) {
    QPointF d = e->position() - last_;
    switch (mode_) {
    case Mode::Pan:
        t0_ -= d.x() / qMax(1e-9, tpp_);
        update();
        break;
    case Mode::Scrub:
        exec_quiet("currentTime", QJsonObject{{"args", QJsonArray{std::round(frame_at(e->position().x()))}}});
        Host::get()->poke();
        break;
    case Mode::Move:
        drag_frames_ = std::round((e->position().x() - press_.x()) / qMax(1e-9, tpp_));
        drag_tracks_ = track_delta(int(std::round((e->position().y() - press_.y()) / row_h_)));
        update();
        break;
    case Mode::SourceStart:
    case Mode::SourceEnd: {
        double sc = grabbed_.first >= 0 ? chars_[grabbed_.first].clips[grabbed_.second].scale : 1.0;
        drag_frames_ = std::round((e->position().x() - press_.x()) / qMax(1e-9, tpp_ * qMax(1e-6, sc)));
        update();
        break;
    }
    case Mode::TimelineStart:
    case Mode::TimelineEnd:
        drag_frames_ = std::round((e->position().x() - press_.x()) / qMax(1e-9, tpp_));
        update();
        break;
    default: {
        QPair<int, int> hit = clip_at(e->position());
        if (hit.first >= 0) {
            int corner = sel_.size() > 1 ? 0 : corner_at(hit.first, hit.second, e->position());
            setCursor(corner ? Qt::SizeHorCursor : Qt::SizeAllCursor);
        } else {
            unsetCursor();
        }
        break;
    }
    }
    last_ = e->position();
}

void TraxCanvas::mouseReleaseEvent(QMouseEvent*) {
    bool corner = mode_ == Mode::SourceStart || mode_ == Mode::SourceEnd || mode_ == Mode::TimelineStart || mode_ == Mode::TimelineEnd;
    if ((mode_ == Mode::Move && (drag_frames_ != 0 || drag_tracks_ != 0)) || (corner && drag_frames_ != 0)) apply_edit();
    mode_ = Mode::None;
    grabbed_ = {-1, -1};
    drag_frames_ = 0;
    drag_tracks_ = 0;
    update();
}

void TraxCanvas::apply_edit() {
    // Snapshot the edits before running any command: a command refreshes the panel, which replaces chars_ and sel_.
    struct Edit {
        QString path;
        int index;
        double start, sourceStart, sourceEnd, scale;
        int track;
        bool corner;
    };
    QVector<Edit> edits;
    for (const auto& s : sel_) {
        int ci = s.first, ki = s.second;
        if (ci < 0 || ci >= chars_.size() || ki < 0 || ki >= chars_[ci].clips.size()) continue;
        TraxClip k = preview(ci, ki);
        edits.append({chars_[ci].path, chars_[ci].clips[ki].index, k.start, k.sourceStart, k.sourceEnd, k.scale, k.track, mode_ != Mode::Move});
    }
    for (const Edit& e : edits) {
        QJsonObject call{{"args", QJsonArray{e.path}}, {"edit", true}, {"clipIndex", e.index}, {"start", e.start}, {"track", e.track}};
        if (e.corner) {
            call["sourceStart"] = e.sourceStart;
            call["sourceEnd"] = e.sourceEnd;
            call["scale"] = e.scale;
        }
        exec("clipSchedule", call);
    }
    emit edited();
}

void TraxCanvas::wheelEvent(QWheelEvent* e) {
    double x = e->position().x();
    double t = frame_at(x);
    double factor = std::exp(-e->angleDelta().y() / 600.0);
    tpp_ = qMax(0.01, tpp_ * factor);
    t0_ = t - (x - left_w_) / tpp_;
    update();
}

void TraxCanvas::keyPressEvent(QKeyEvent* e) {
    if (e->key() == Qt::Key_F) {
        frame_all();
    } else if (e->key() == Qt::Key_A) {
        sel_.clear();
        for (int ci = 0; ci < chars_.size(); ++ci)
            for (int ki = 0; ki < chars_[ci].clips.size(); ++ki) sel_.insert({ci, ki});
        sync_selection();
        update();
    } else if (e->key() == Qt::Key_Delete || e->key() == Qt::Key_Backspace) {
        QVector<QPair<QString, int>> picks;
        for (const auto& s : sel_)
            if (s.first >= 0 && s.first < chars_.size() && s.second >= 0 && s.second < chars_[s.first].clips.size())
                picks.append({chars_[s.first].path, chars_[s.first].clips[s.second].index});
        sel_.clear();
        sync_selection();
        for (const auto& p : picks) {
            QJsonObject call{{"args", QJsonArray{p.first}}, {"edit", true}, {"clipIndex", p.second}, {"remove", true}};
            exec("clipSchedule", call);
        }
        emit edited();
    } else {
        QWidget::keyPressEvent(e);
    }
}

void TraxCanvas::resizeEvent(QResizeEvent*) {
    if (!framed_) frame_all();
}

// ---------------------------------------------------------------------------------------------------------------------

TraxEditor::TraxEditor(QWidget* parent) : QWidget(parent) {
    auto* l = new QVBoxLayout(this);
    l->setContentsMargins(0, 0, 0, 0);
    l->setSpacing(0);
    auto* bar = new QToolBar(this);
    bar->addAction("Frame All", [this] { canvas_->frame_all(); });
    l->addWidget(bar);
    auto* scroll = new QScrollArea(this);
    scroll->setWidgetResizable(true);
    scroll->setFrameShape(QFrame::NoFrame);
    canvas_ = new TraxCanvas(scroll);
    scroll->setWidget(canvas_);
    l->addWidget(scroll, 1);
    connect(Host::get(), &Host::sceneChanged, this, [this] {
        if (isVisible()) refresh();
    });
    connect(canvas_, &TraxCanvas::edited, this, [this] { refresh(); });
    refresh();
}

void TraxEditor::refresh() {
    QJsonObject r = query("trax").toObject();
    QVector<TraxCharacter> chars;
    for (const QJsonValue& cv : r["characters"].toArray()) {
        QJsonObject co = cv.toObject();
        TraxCharacter c;
        c.name = co["name"].toString();
        c.path = co["path"].toString();
        c.current = co["current"].toBool();
        for (const QJsonValue& sv : co["sources"].toArray()) c.sources << sv.toString();
        for (const QJsonValue& kv : co["clips"].toArray()) {
            QJsonObject ko = kv.toObject();
            TraxClip k;
            k.name = ko["name"].toString();
            k.source = ko["source"].toString();
            k.index = ko["index"].toInt();
            k.track = ko["track"].toInt();
            k.start = ko["start"].toDouble();
            k.end = ko["end"].toDouble();
            k.sourceStart = ko["sourceStart"].toDouble();
            k.sourceEnd = ko["sourceEnd"].toDouble();
            k.scale = ko["scale"].toDouble();
            k.weight = ko["weight"].toDouble();
            k.preCycle = ko["preCycle"].toDouble();
            k.postCycle = ko["postCycle"].toDouble();
            k.enabled = ko["enabled"].toBool();
            k.mute = ko["mute"].toBool();
            k.solo = ko["solo"].toBool();
            k.relative = ko["relative"].toBool();
            k.blends = ko["blends"].toArray();
            c.clips.append(k);
        }
        chars.append(c);
    }
    int h = r["trackHeight"].toInt();
    if (h > 0) canvas_->set_row_height(h);
    canvas_->set_data(chars, r["time"].toDouble(), r["fps"].toDouble());
}

void TraxEditor::handle(const QString& name, const QString& payload) {
    if (name == "TraxFrameAll") {
        canvas_->frame_all();
    } else if (name == "TraxFrameRange") {
        QStringList p = payload.split('|');
        if (p.size() >= 2) canvas_->frame_range(p[0].toDouble(), p[1].toDouble());
    } else if (name == "TraxSelectClip") {
        canvas_->select_clip(payload);
    } else if (name == "TraxHighlightClip") {
        canvas_->highlight_clip(payload);
    } else if (name == "TraxDeselectAll") {
        canvas_->deselect_all();
    }
}

} // namespace az
