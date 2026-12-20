// What `held_escape` asks of Qt: a held Escape's repeats taken before a shortcut is tried with them and before a window
// is dealt them.
#pragma once

#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QObject>
#include <QtGui/QKeyEvent>
#include <QtGui/QKeySequence>

// A namespace of its own: cxx names a bridge's function by its namespace and name alone, so this `install` in the input
// clock's would link to that one, with nothing said.
namespace platitude::escape {

// A key reaches a window twice: as the override Qt Gui asks it first (`QWindowSystemInterface::handleShortcutEvent`),
// which tries no shortcut with a key whose override was accepted, then as the press. A repeat is taken as both, so no
// `Shortcut`, popup or item answers it. The press it repeats and the release after it pass.
class HeldEscape final : public QObject
{
public:
    using QObject::QObject;

    bool eventFilter(QObject *to, QEvent *event) override
    {
        const bool key = event->type() == QEvent::ShortcutOverride || event->type() == QEvent::KeyPress;
        if (!key || !to->isWindowType())
            return false;
        auto *press = static_cast<QKeyEvent *>(event);
        // Every key the platform has for it, as a popup's `CloseOnEscape` and `StandardKey.Cancel` read it.
        if (!press->isAutoRepeat() || !press->matches(QKeySequence::Cancel))
            return false;
        press->accept();
        return true;
    }
};

// Once, with the application up.
inline void install()
{
    static bool installed = false;
    QCoreApplication *app = QCoreApplication::instance();
    if (installed || !app)
        return;
    installed = true;
    app->installEventFilter(new HeldEscape(app));
}

} // namespace platitude::escape
