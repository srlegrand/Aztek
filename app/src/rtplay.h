// The Real-Time context's play loop in the window: steps the graph every frame and tells it what is pressed.
// Aztek's own; the reference has no such thing.
#pragma once
#include <QElapsedTimer>
#include <QObject>

class QTimer;

namespace az {

class RtPlayer : public QObject {
    Q_OBJECT
public:
    explicit RtPlayer(QObject* parent = nullptr);
    // Follows the host: rtPlay and rtStop, from a menu or a script, start and end the loop.
    void set_playing(bool on);
    bool playing() const { return playing_; }
protected:
    bool eventFilter(QObject* o, QEvent* e) override;
private:
    QTimer* timer_ = nullptr;
    QElapsedTimer clock_;
    bool playing_ = false;
};

} // namespace az
