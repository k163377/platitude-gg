// What `harness::mouse` asks of Qt Gui: a left double-click put in as the window system puts one in.
#pragma once

#include <QtCore/QPointF>
#include <QtGui/QGuiApplication>
#include <QtGui/QWindow>

#include "platitude-app/src/input_clock.h"

QT_BEGIN_NAMESPACE
// Qt Gui exports it for QtTest, whose qtestmouse.h declares it: none of Qt Gui's own headers does.
Q_GUI_EXPORT void qt_handleMouseEvent(QWindow *window, const QPointF &local, const QPointF &global,
                                      Qt::MouseButtons state, Qt::MouseButton button, QEvent::Type type,
                                      Qt::KeyboardModifiers mods, int timestamp);
QT_END_NAMESPACE

namespace platitude::harness {

// A left double-click at (x, y) in the window holding the focus: press, release, press, release, each stamped a
// millisecond after the one before, so both presses fall inside any platform's double-click window and Qt sends the
// double-click event on the second, as it does for a hand's. The stamps are a clock of the harness's own, far above any
// stamp QtTest's `TestEvent` gives (it counts up from 0) and a second past this clock's last double, so no press put in
// another way, nor another double, is half of this one. Put in synchronously, its delivery is over as the puts return:
// the input clock's record ends there (`dealtThrough`), and what runs after it in the same turn reads nothing dealt.
inline bool doubleClickLeft(int x, int y)
{
    QWindow *window = QGuiApplication::focusWindow();
    if (!window)
        return false;
    static int clock = 1 << 30;
    clock += 1000;
    int at = clock;
    const QPointF local(x, y);
    const QPointF global = window->mapToGlobal(local);
    for (int press = 0; press < 2; ++press) {
        QT_PREPEND_NAMESPACE(qt_handleMouseEvent)(window, local, global, Qt::LeftButton, Qt::LeftButton,
                                                  QEvent::MouseButtonPress, Qt::NoModifier, at++);
        QT_PREPEND_NAMESPACE(qt_handleMouseEvent)(window, local, global, Qt::NoButton, Qt::LeftButton,
                                                  QEvent::MouseButtonRelease, Qt::NoModifier, at++);
    }
    platitude::input::dealtThrough();
    return true;
}

} // namespace platitude::harness
