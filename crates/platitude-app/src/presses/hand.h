// What the presses tests' hand (`presses::hand`) asks of Qt Gui: a mouse button and a key stamped with the time the
// caller names, the same button put in through the window system's road, and a finger put down and lifted, each
// dealt before the call returns.
#pragma once

#include <cstdint>

#include <QtCore/QCoreApplication>
#include <QtCore/QPoint>
#include <QtCore/QPointF>
#include <QtCore/QString>
#include <QtGui/QGuiApplication>
#include <QtGui/QKeyEvent>
#include <QtGui/QMouseEvent>
#include <QtGui/QWindow>
#include <QtGui/qtestsupport_gui.h>

#include "platitude-app/src/input_clock.h"

QT_BEGIN_NAMESPACE
// Qt Gui exports it for QtTest, whose qtestmouse.h declares it: none of Qt Gui's own headers does.
Q_GUI_EXPORT void qt_handleMouseEvent(QWindow *window, const QPointF &local, const QPointF &global,
                                      Qt::MouseButtons state, Qt::MouseButton button, QEvent::Type type,
                                      Qt::KeyboardModifiers mods, int timestamp);
QT_END_NAMESPACE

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

// The buttons down, as a hand holds them between a press and its release; a move carries them.
inline Qt::MouseButtons &buttonsDown()
{
    static Qt::MouseButtons down = Qt::NoButton;
    return down;
}

inline Qt::MouseButtons heldAfter(QEvent::Type type, Qt::MouseButton button)
{
    Qt::MouseButtons &down = buttonsDown();
    if (type == QEvent::MouseButtonPress)
        down |= button;
    else if (type == QEvent::MouseButtonRelease)
        down &= ~Qt::MouseButtons(button);
    return down;
}

// One step of `button` at (x, y) in the window, made at `at` with `mods` held — sent to the window as QML's
// `TestEvent` sends one, the stamp named rather than counted. Sent to the window, it passes Qt Gui's own reading of
// presses by: no double-click event follows a second press. A stamp is the window system's 32 bits of milliseconds
// (Windows' and X11's), zero-extended where `ulong` is wider, as theirs are: `qt_handleMouseEvent` ([`systemPut`])
// takes an `int`, which reaches no stamp past 2^31 on a platform whose `ulong` is wider.
inline bool put(QEvent::Type type, int x, int y, std::uint32_t at, int button, int mods)
{
    QWindow *window = shownWindow();
    if (!window)
        return false;
    const QPointF local(x, y);
    const auto pressed = Qt::MouseButton(button);
    const Qt::MouseButton changed = type == QEvent::MouseMove ? Qt::NoButton : pressed;
    const Qt::MouseButtons held = heldAfter(type, pressed);
    QMouseEvent event(type, local, window->mapToGlobal(local), changed, held, Qt::KeyboardModifiers(mods));
    event.setTimestamp(at);
    QCoreApplication::sendEvent(window, &event);
    platitude::input::dealtThrough();
    return true;
}

inline bool pressButton(int x, int y, std::uint32_t at, int button, int mods)
{
    return put(QEvent::MouseButtonPress, x, y, at, button, mods);
}

inline bool moveButton(int x, int y, std::uint32_t at, int mods)
{
    return put(QEvent::MouseMove, x, y, at, Qt::NoButton, mods);
}

inline bool releaseButton(int x, int y, std::uint32_t at, int button, int mods)
{
    return put(QEvent::MouseButtonRelease, x, y, at, button, mods);
}

// The same step through the window system's road, as QtTest's presses on a window go: Qt Gui reads the presses as a
// hand's (`QGuiApplicationPrivate::processMouseEvent`), and sends the double-click event after a second press inside
// its window as it does for one.
inline bool systemPut(QEvent::Type type, int x, int y, int at, int button, int mods)
{
    QWindow *window = shownWindow();
    if (!window)
        return false;
    const QPointF local(x, y);
    const auto pressed = Qt::MouseButton(button);
    const Qt::MouseButton changed = type == QEvent::MouseMove ? Qt::NoButton : pressed;
    const Qt::MouseButtons held = heldAfter(type, pressed);
    QT_PREPEND_NAMESPACE(qt_handleMouseEvent)(window, local, window->mapToGlobal(local), held, changed, type,
                                              Qt::KeyboardModifiers(mods), at);
    platitude::input::dealtThrough();
    return true;
}

inline bool systemPress(int x, int y, int at, int button, int mods)
{
    return systemPut(QEvent::MouseButtonPress, x, y, at, button, mods);
}

inline bool systemMove(int x, int y, int at, int mods)
{
    return systemPut(QEvent::MouseMove, x, y, at, Qt::NoButton, mods);
}

inline bool systemRelease(int x, int y, int at, int button, int mods)
{
    return systemPut(QEvent::MouseButtonRelease, x, y, at, button, mods);
}

// A key down or up, made at `at`, sent to the window as a press of the button is: the window hands it to the item
// holding the focus. `text` is the character it types (0 for none); `repeat`, a held key repeating.
inline bool putKey(bool down, int key, std::uint32_t at, int mods, int text, bool repeat)
{
    QWindow *window = shownWindow();
    if (!window)
        return false;
    const QString typed = text > 0 ? QString(QChar(text)) : QString();
    QKeyEvent event(down ? QEvent::KeyPress : QEvent::KeyRelease, key, Qt::KeyboardModifiers(mods), typed, repeat);
    event.setTimestamp(at);
    QCoreApplication::sendEvent(window, &event);
    platitude::input::dealtThrough();
    return true;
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
    platitude::input::dealtThrough();
    return true;
}

} // namespace platitude::presses
