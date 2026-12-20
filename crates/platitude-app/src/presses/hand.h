// What the presses tests' hand (`presses::hand`) asks of Qt Gui: a mouse button and a key stamped with the time the
// caller names, the same button put in through the window system's road, and a finger put down and lifted at a time
// the caller names, each dealt before the call returns.
#pragma once

#include <cstdint>
#include <optional>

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
// The same, of QtTest's qtestkeyboard.h.
Q_GUI_EXPORT void qt_handleKeyEvent(QWindow *window, QEvent::Type t, int k, Qt::KeyboardModifiers mods,
                                    const QString &text, bool autorep, ushort count);
QT_END_NAMESPACE

namespace platitude::presses {

// What the hand does to the events the window is dealt and hears of them, ahead of the app's own `InputClock` — put
// on the application after it, so it hears each event first. A finger is stamped with the time the scene names:
// QtTest's finger carries Qt Gui's own clock, counted from the application's start (`qt_handleTouchEventv2` names no
// stamp), and every platform's window system stamps all its devices on one clock (`input_clock.h`), the one the
// scene's other presses are stamped on. And the double-click events Qt sends are counted, which says whether Qt read
// two presses as a double whatever the app made of them: Qt Gui's, sent to the window, and Qt Quick's of a finger's
// taps, which it makes inside its own delivery and sends to the item it deals the finger to as a mouse
// (`QQuickDeliveryAgentPrivate::deliverTouchAsMouse`) — no window is sent those.
class Witness final : public QObject
{
public:
    using QObject::QObject;

    std::optional<quint64> stampAs;
    int doubles = 0;
    int fingerDoubles = 0;
    // The press the latest step that pressed was dealt as, the earlier press the app's clock paired it with and the
    // one it closes a double-click with on the parts, -1 for none (`input_clock.h`'s `press` / `partner` / `closes`).
    double stepPress = -1;
    double stepPartner = -1;
    double stepCloses = -1;

    bool eventFilter(QObject *to, QEvent *event) override
    {
        if (!event->isInputEvent())
            return false;
        if (!to->isWindowType()) {
            const auto *device = static_cast<const QInputEvent *>(event)->device();
            if (event->type() == QEvent::MouseButtonDblClick && device
                && device->type() == QInputDevice::DeviceType::TouchScreen)
                fingerDoubles += 1;
            return false;
        }
        if (stampAs)
            static_cast<QInputEvent *>(event)->setTimestamp(*stampAs);
        if (event->type() == QEvent::MouseButtonDblClick)
            doubles += 1;
        return false;
    }
};

inline Witness &witness()
{
    static Witness *heard = [] {
        QCoreApplication *app = QCoreApplication::instance();
        auto *made = new Witness(app);
        app->installEventFilter(made);
        return made;
    }();
    return *heard;
}

// How many double-click events Qt Gui has sent to the window.
inline int doublesSent()
{
    return witness().doubles;
}

// How many double-click events Qt Quick has made of a finger's taps and sent to an item.
inline int fingerDoublesSent()
{
    return witness().fingerDoubles;
}

// The press the latest step that pressed was dealt as, the press the app's clock paired it with and the one it closes
// a double-click with on the parts (-1 for none).
inline double stepPress()
{
    return witness().stepPress;
}

inline double stepPartner()
{
    return witness().stepPartner;
}

inline double stepCloses()
{
    return witness().stepCloses;
}

// A step's delivery is over: a press it dealt — or the double-click event Qt Gui sent after one, which carries it — is
// kept with the press the app's clock paired it with, read before the record ends (`dealtThrough`).
inline void endStep()
{
    const platitude::input::Dealt &now = platitude::input::dealt();
    if (now.live && (now.kind == platitude::input::Press || now.kind == platitude::input::Double)) {
        witness().stepPress = now.press;
        witness().stepPartner = now.partner;
        witness().stepCloses = now.closes;
    }
    platitude::input::dealtThrough();
}

// The window a step goes into, the first shown — the test's one —, with the hand's witness on the application before
// anything is put in.
inline QWindow *shownWindow()
{
    witness();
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
//
// Every step ends its delivery's record as it returns (`dealtThrough`), where the app's ends once the event loop
// turns. Read inside the input's own delivery the two are the same. Read after it, a scene's is none, and the app's is
// the turn's latest input until the turn is over — a frame drawn in that turn, a timer the platform runs after the
// turn's inputs — and none from the next: the parts read it inside a delivery, or a press's own record kept since
// (`HoldDriver.lastPress`).
inline bool put(QEvent::Type type, double x, double y, std::uint32_t at, int button, int mods)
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
    endStep();
    return true;
}

inline bool pressButton(double x, double y, std::uint32_t at, int button, int mods)
{
    return put(QEvent::MouseButtonPress, x, y, at, button, mods);
}

inline bool moveButton(double x, double y, std::uint32_t at, int mods)
{
    return put(QEvent::MouseMove, x, y, at, Qt::NoButton, mods);
}

inline bool releaseButton(double x, double y, std::uint32_t at, int button, int mods)
{
    return put(QEvent::MouseButtonRelease, x, y, at, button, mods);
}

// The same step through the window system's road, as QtTest's presses on a window go: Qt Gui reads the presses as a
// hand's (`QGuiApplicationPrivate::processMouseEvent`), and sends the double-click event after a second press inside
// its window as it does for one.
inline bool systemPut(QEvent::Type type, double x, double y, int at, int button, int mods)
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
    endStep();
    return true;
}

inline bool systemPress(double x, double y, int at, int button, int mods)
{
    return systemPut(QEvent::MouseButtonPress, x, y, at, button, mods);
}

inline bool systemMove(double x, double y, int at, int mods)
{
    return systemPut(QEvent::MouseMove, x, y, at, Qt::NoButton, mods);
}

inline bool systemRelease(double x, double y, int at, int button, int mods)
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
    endStep();
    return true;
}

// A key through the window system's road (`qt_handleKeyEvent`), stamped at `at` on its way to the window as a finger is
// (`Witness`): Qt Gui tries the application's shortcuts with a press first (`QGuiApplicationPrivate::processKeyEvent`,
// on every platform but macOS, whose own road `qt_handleKeyEvent` takes), and sends the window only what none took.
// `repeat`, a held key repeating, which a shortcut tells from a press (`Shortcut.autoRepeat`).
inline bool systemKey(bool down, int key, std::uint32_t at, int mods, int text, bool repeat)
{
    QWindow *window = shownWindow();
    if (!window)
        return false;
    const QString typed = text > 0 ? QString(QChar(text)) : QString();
    witness().stampAs = at;
    QT_PREPEND_NAMESPACE(qt_handleKeyEvent)(window, down ? QEvent::KeyPress : QEvent::KeyRelease, key,
                                            Qt::KeyboardModifiers(mods), typed, repeat, 1);
    witness().stampAs.reset();
    endStep();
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

// The window's finger, one for the run: one touch device (`QTest::createTouchDevice` makes a new one each call), whose
// point a move or a lift names by the id its press gave it.
inline Fingers &fingersOn(QWindow *window)
{
    static Fingers fingers(window);
    return fingers;
}

// Sends what the finger did, made at `at`: re-stamped on its way to the window (`Witness`), so Qt Quick's own reading
// of a tap — its double-tap — sees the same stamp the app does.
inline void sendFinger(Fingers &fingers, std::uint32_t at)
{
    witness().stampAs = at;
    fingers.commit(false);
    witness().stampAs.reset();
    endStep();
}

// A finger down at (x, y) in the window, or lifted there, made at `at`: id 1, as a touch screen numbers its points
// apart from the mouse's 0. At the whole pixel nearest the point: QtTest's touch takes a `QPoint` alone.
inline bool touch(bool down, double x, double y, std::uint32_t at)
{
    QWindow *window = shownWindow();
    if (!window)
        return false;
    Fingers &fingers = fingersOn(window);
    const QPoint point = QPointF(x, y).toPoint();
    if (down)
        fingers.press(1, point, window);
    else
        fingers.release(1, point, window);
    sendFinger(fingers, at);
    return true;
}

// The finger, down, carried to (x, y) in the window at `at` — at the whole pixel nearest it, as `touch` puts one.
inline bool slide(double x, double y, std::uint32_t at)
{
    QWindow *window = shownWindow();
    if (!window)
        return false;
    Fingers &fingers = fingersOn(window);
    fingers.move(1, QPointF(x, y).toPoint(), window);
    sendFinger(fingers, at);
    return true;
}

// A frame drawn now: the window sent the update request the platform sends it at a frame, which Qt Quick renders at
// once (`QQuickWindow::event` → the render loop's `handleUpdateRequest`), dealing first what it held of a finger's
// moves (`flushFrameSynchronousEvents`) — in this turn, so no timer runs on the time a frame takes.
inline bool drawFrame()
{
    QWindow *window = shownWindow();
    if (!window)
        return false;
    QEvent request(QEvent::UpdateRequest);
    QCoreApplication::sendEvent(window, &request);
    return true;
}

} // namespace platitude::presses
