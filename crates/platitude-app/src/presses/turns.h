// What a scene that steps Qt by hand (`presses::clock`, `presses::builds`) asks to happen between its steps: what was
// posted dealt, to the end.
#pragma once

#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QObject>

namespace platitude::presses {

// Counts the events dealt to the application's objects: an application's event filter sees them all
// (`QCoreApplicationPrivate::notify_helper`).
class EventCount final : public QObject
{
public:
    bool eventFilter(QObject *, QEvent *) override
    {
        ++count;
        return false;
    }
    quint64 count = 0;
};

inline const EventCount *eventCount()
{
    static EventCount *counted = [] {
        auto *made = new EventCount();
        QCoreApplication::instance()->installEventFilter(made);
        return made;
    }();
    return counted;
}

// What was posted dealt, and what that posted, until nothing is left: one pass deals only what was posted before it
// began (`QCoreApplicationPrivate::sendPostedEvents`, "avoid live-lock"), and a queued call can post the next — a
// timer started takes two to be timed where nothing was running, the QML animation timer's `startAnimations` and
// then the unified timer's `startTimers`. Timers' own events are not posted, and wait for the event loop.
inline void settle()
{
    const EventCount *counted = eventCount();
    quint64 before = 0;
    do {
        before = counted->count;
        QCoreApplication::sendPostedEvents();
    } while (counted->count != before);
}

} // namespace platitude::presses
