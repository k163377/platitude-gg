// What the presses tests' clock (`presses::clock`) asks of Qt Core: an animation driver whose time moves only when the
// test steps it. QML's `Timer` and every animation run on the animation timer (`QQmlTimer`'s `QPauseAnimationJob`),
// which reads its time off the driver installed.
#pragma once

#include <QtCore/QAbstractAnimation>
#include <QtCore/QAnimationDriver>

#include "platitude-app/src/presses/turns.h"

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

// An animation that never ends and does nothing. With only pauses running — a `Timer` is one — the animation timer
// stops the driver and times them on a wall-clock timer of its own (`QQmlAnimationTimer::restartAnimationTimer` →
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

inline SteppedClock *&steppedClock()
{
    static SteppedClock *clock = nullptr;
    return clock;
}

// The clock stood in for the animation timer's own, once: with no window, whose render loop would drive the timer.
// Started, the driver begins where the wall clock stood since the animation timer began counting
// (`QUnifiedTimer::startTimers` → `startAnimationDriver`'s `driverStartTime`), and its first tick hands that on:
// settled and ticked once here, before anything is timed on it, that time goes to nothing a scene times.
inline void takeClock()
{
    if (steppedClock())
        return;
    steppedClock() = new SteppedClock();
    steppedClock()->install();
    (new Ticking())->start();
    settle();
    steppedClock()->step(0);
}

// `ms` passed, in steps no longer than a frame's, as the timer's own driver would tick through them, each step a turn
// of its own (`settle`): what started before it is timed from its start, and what its time ran out on has answered when
// it returns — a `Timer` whose time is up posts its `triggered` (`QQmlTimerPrivate::animationFinished`).
inline void stepClock(int ms)
{
    SteppedClock *clock = steppedClock();
    if (!clock)
        return;
    settle();
    for (int left = ms; left > 0; left -= 16) {
        clock->step(left < 16 ? left : 16);
        settle();
    }
}

} // namespace platitude::presses
