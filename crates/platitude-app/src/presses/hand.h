// What the presses tests' hand (`presses::hand`) asks of Qt Gui: the left button stamped with the time the caller
// names, and a finger put down and lifted, each dealt before the call returns.
#pragma once

#include <cstdint>

#include <QtCore/QCoreApplication>
#include <QtCore/QPoint>
#include <QtCore/QPointF>
#include <QtGui/QGuiApplication>
#include <QtGui/QMouseEvent>
#include <QtGui/QWindow>
#include <QtGui/qtestsupport_gui.h>

namespace platitude::presses {

// The first shown window: the test's one.
inline QWindow *shownWindow()
{
    for (QWindow *window : QGuiApplication::topLevelWindows()) {
        if (window->isVisible())
            return window;
    }
    return nullptr;
}

// One step of the left button at (x, y) in the window, made at `at` — sent to the window as QML's `TestEvent` sends
// one, the stamp named rather than counted. A stamp is the window system's 32 bits of milliseconds (Windows' and
// X11's), zero-extended where `ulong` is wider, as theirs are: `qt_handleMouseEvent`, which QtTest's own presses
// on a window go through, takes an `int`, which reaches no stamp past 2^31 on a platform whose `ulong` is wider.
inline bool putLeft(QEvent::Type type, int x, int y, std::uint32_t at)
{
    QWindow *window = shownWindow();
    if (!window)
        return false;
    const QPointF local(x, y);
    const Qt::MouseButton changed = type == QEvent::MouseMove ? Qt::NoButton : Qt::LeftButton;
    const Qt::MouseButtons held = type == QEvent::MouseButtonRelease ? Qt::NoButton : Qt::LeftButton;
    QMouseEvent event(type, local, window->mapToGlobal(local), changed, held, Qt::NoModifier);
    event.setTimestamp(at);
    QCoreApplication::sendEvent(window, &event);
    return true;
}

inline bool pressLeft(int x, int y, std::uint32_t at)
{
    return putLeft(QEvent::MouseButtonPress, x, y, at);
}

inline bool moveLeft(int x, int y, std::uint32_t at)
{
    return putLeft(QEvent::MouseMove, x, y, at);
}

inline bool releaseLeft(int x, int y, std::uint32_t at)
{
    return putLeft(QEvent::MouseButtonRelease, x, y, at);
}

// The one finger of a touch screen Qt Gui makes for tests, as `QTest::touchEvent` drives one, through the window
// system's road (`qt_handleTouchEventv2`).
class Fingers : public QTest::QTouchEventSequence
{
public:
    explicit Fingers(QWindow *window)
        : QTouchEventSequence(window, QTest::createTouchDevice(), false)
    {
    }
};

// A finger down at (x, y) in the window, or lifted there: id 1, as a touch screen numbers its points apart from the
// mouse's 0.
inline bool touch(bool down, int x, int y)
{
    QWindow *window = shownWindow();
    if (!window)
        return false;
    static Fingers fingers(window);
    if (down)
        fingers.press(1, QPoint(x, y), window);
    else
        fingers.release(1, QPoint(x, y), window);
    fingers.commit(false);
    return true;
}

} // namespace platitude::presses
