#include "rtplay.h"
#include "host.h"

#include <QAbstractSpinBox>
#include <QApplication>
#include <QJsonArray>
#include <QJsonObject>
#include <QKeyEvent>
#include <QLineEdit>
#include <QMouseEvent>
#include <QPlainTextEdit>
#include <QTextEdit>
#include <QTimer>
#include <QWidget>

namespace az {

namespace {
// A key as rtInput names it: the letter or digit, or the name of a key that has none.
QString key_name(const QKeyEvent* e) {
    switch (e->key()) {
    case Qt::Key_Space: return "space";
    case Qt::Key_Left: return "left";
    case Qt::Key_Right: return "right";
    case Qt::Key_Up: return "up";
    case Qt::Key_Down: return "down";
    case Qt::Key_Shift: return "shift";
    case Qt::Key_Control: return "control";
    case Qt::Key_Alt: return "alt";
    case Qt::Key_Return:
    case Qt::Key_Enter: return "return";
    case Qt::Key_Tab: return "tab";
    default: break;
    }
    if (e->key() >= Qt::Key_A && e->key() <= Qt::Key_Z) return QString(QChar('a' + (e->key() - Qt::Key_A)));
    if (e->key() >= Qt::Key_0 && e->key() <= Qt::Key_9) return QString(QChar('0' + (e->key() - Qt::Key_0)));
    return e->text().toLower();
}

// Typing into a field is typing, play or no play.
bool typing(const QWidget* w) {
    return qobject_cast<const QLineEdit*>(w) || qobject_cast<const QTextEdit*>(w) || qobject_cast<const QPlainTextEdit*>(w) || qobject_cast<const QAbstractSpinBox*>(w);
}
} // namespace

RtPlayer::RtPlayer(QObject* parent) : QObject(parent) {
    timer_ = new QTimer(this);
    timer_->setInterval(16);
    timer_->setTimerType(Qt::PreciseTimer);
    connect(timer_, &QTimer::timeout, this, [this] {
        // The time that really passed, capped: a stall does not throw things across the scene.
        const double dt = qBound(0.0, clock_.restart() / 1000.0, 0.1);
        // rtStop from a script ends the graph before the window hears of it: no step is asked of a stopped graph.
        if (!exec_quiet("rtPlaying").toBool()) return;
        exec_quiet("rtStep", QJsonObject{{"dt", dt}});
        Host::get()->poke();
    });
}

void RtPlayer::set_playing(bool on) {
    if (on == playing_) return;
    playing_ = on;
    if (on) {
        clock_.start();
        timer_->start();
        qApp->installEventFilter(this);
    } else {
        timer_->stop();
        qApp->removeEventFilter(this);
        exec_quiet("rtInput", QJsonObject{{"clear", true}});
    }
    Host::get()->poke();
}

bool RtPlayer::eventFilter(QObject* o, QEvent* e) {
    if (!playing_) return false;
    if (e->type() == QEvent::KeyPress || e->type() == QEvent::KeyRelease || e->type() == QEvent::ShortcutOverride) {
        auto* k = static_cast<QKeyEvent*>(e);
        if (typing(QApplication::focusWidget())) return false;
        if (e->type() == QEvent::ShortcutOverride) {
            // Hotkeys rest while the graph plays: the keys are the graph's.
            e->accept();
            return true;
        }
        if (k->isAutoRepeat()) return true;
        if (k->key() == Qt::Key_Escape) {
            if (e->type() == QEvent::KeyPress) mel("rtStop;");
            return true;
        }
        const QString name = key_name(k);
        if (name.isEmpty()) return true;
        exec_quiet("rtInput", QJsonObject{{"key", name}, {e->type() == QEvent::KeyPress ? "down" : "up", true}});
        return true;
    }
    if (e->type() == QEvent::MouseMove) {
        // The pointer across the widget it is over, -1 to 1 each way, up being positive.
        if (auto* w = qobject_cast<QWidget*>(o); w && w->width() > 1 && w->height() > 1) {
            const QPointF p = static_cast<QMouseEvent*>(e)->position();
            exec_quiet("rtInput", QJsonObject{{"mouse", QJsonArray{p.x() / w->width() * 2.0 - 1.0, 1.0 - p.y() / w->height() * 2.0}}});
        }
    }
    return false;
}

} // namespace az
