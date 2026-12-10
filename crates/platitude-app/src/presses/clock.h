// What the presses tests' clock (`presses::clock`) asks of Qt Core: an animation driver whose time moves only when the
// test steps it. QML's `Timer` and every animation run on the animation timer (`QQmlTimer`'s `QPauseAnimationJob`),
// which reads its time off the driver installed.
#pragma once

#include <QtCore/QAbstractAnimation>
#include <QtCore/QAnimationDriver>
#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QObject>

namespace platitude::presses {

// Time stepped by hand, which the animation timer adds to where it stood when it started the driver
// (`QUnifiedTimer::elapsed`).
class SteppedClock final : public QAnimationDriver
{
public:
    qint64 elapsed() const override
    {
        return m_now;
    }
    void step(int ms)
    {
        m_now += ms;
        advance();
    }

private:
    qint64 m_now = 0;
};

// An animation that never ends and does nothing. With only pauses running — a `Timer` is one — the animation timer stops
// the driver and times them on a wall-clock timer of its own (`QQmlAnimationTimer::restartAnimationTimer` →
// `QUnifiedTimer::pauseAnimationTimer` → `localRestart`), and a driver started again counts on from the wall clock
// (`startAnimationDriver`): this keeps the driver running, so every animation and every pause moves by its steps alone.
class Ticking final : public QAbstractAnimation
{
public:
    int duration() const override
    {
        return -1;
    }

protected:
    void updateCurrentTime(int) override {}
};

// Counts the events dealt to the application's objects: an application's event filter sees them all
// (`QCoreApplicationPrivate::notify_helper`).
class Dealt final : public QObject
{
public:
    bool eventFilter(QObject *, QEvent *) override
    {
        ++count;
        return false;
    }
    quint64 count = 0;
};

struct Stepped
{
    SteppedClock *clock = nullptr;
    Dealt *dealt = nullptr;
};

inline Stepped &stepped()
{
    static Stepped held;
    return held;
}

// The clock stood in for the animation timer's own, once: with no window, whose render loop would drive the timer.
inline void takeClock()
{
    Stepped &held = stepped();
    if (held.clock)
        return;
    held.clock = new SteppedClock();
    held.clock->install();
    held.dealt = new Dealt();
    QCoreApplication::instance()->installEventFilter(held.dealt);
    (new Ticking())->start();
}

// What was posted dealt, and what that posted, until nothing is left: one pass deals only what was posted before it
// began (`QCoreApplicationPrivate::sendPostedEvents`, "avoid live-lock"), and a timer started takes two queued calls to
// be timed where nothing was running — the QML animation timer's `startAnimations`, then the unified timer's
// `startTimers`.
inline void settle(const Dealt *dealt)
{
    quint64 before = 0;
    do {
        before = dealt->count;
        QCoreApplication::sendPostedEvents();
    } while (dealt->count != before);
}

// `ms` passed, in steps no longer than a frame's, as the timer's own driver would tick through them, each step a turn of
// its own: what started before it is timed from its start, and what its time ran out on has answered when it returns —
// a `Timer` whose time is up posts its `triggered` (`QQmlTimerPrivate::animationFinished`).
inline void stepClock(int ms)
{
    Stepped &held = stepped();
    if (!held.clock)
        return;
    settle(held.dealt);
    for (int left = ms; left > 0; left -= 16) {
        held.clock->step(left < 16 ? left : 16);
        settle(held.dealt);
    }
}

} // namespace platitude::presses
