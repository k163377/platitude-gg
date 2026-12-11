// What `harness::keys` asks of Qt Gui: a key put in as the window system puts one in.
#pragma once

#include <string>

#include <QtCore/QString>
#include <QtGui/QGuiApplication>
#include <QtGui/QKeySequence>
#include <QtGui/QWindow>

#include "platitude-app/src/input_clock.h"
#include "rust/cxx.h"

QT_BEGIN_NAMESPACE
// Qt Gui exports it for QtTest, whose qtestkeyboard.h declares it: none of Qt Gui's own headers does.
Q_GUI_EXPORT void qt_handleKeyEvent(QWindow *w, QEvent::Type t, int k, Qt::KeyboardModifiers mods,
                                    const QString &text = QString(), bool autorep = false, ushort count = 1);
QT_END_NAMESPACE

namespace platitude::harness {

// A key down and up on the focus window, as the window system puts one in. Put in synchronously, its delivery is over
// as the puts return: the input clock's record ends there (`dealtThrough`), and what runs after it in the same turn
// reads nothing dealt.
inline bool clickKey(int key, int modifiers, rust::Str text)
{
    QWindow *window = QGuiApplication::focusWindow();
    if (!window)
        return false;
    const QString said = QString::fromUtf8(text.data(), qsizetype(text.size()));
    const auto held = Qt::KeyboardModifiers(modifiers);
    QT_PREPEND_NAMESPACE(qt_handleKeyEvent)(window, QEvent::KeyPress, key, held, said);
    QT_PREPEND_NAMESPACE(qt_handleKeyEvent)(window, QEvent::KeyRelease, key, held, said);
    platitude::input::dealtThrough();
    return true;
}

// The key Qt reads in a control's text, as a control reads it (`QQuickAbstractButton::buttonChange`).
inline rust::String mnemonicOf(rust::Str text)
{
    const QString said = QString::fromUtf8(text.data(), qsizetype(text.size()));
    return rust::String(QKeySequence::mnemonic(said).toString(QKeySequence::PortableText).toStdString());
}

} // namespace platitude::harness
