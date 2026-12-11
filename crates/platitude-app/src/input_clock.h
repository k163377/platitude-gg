// What `input_clock` asks of Qt: the input event a window is being dealt, heard by an application-wide event filter
// before the window hands it to its items, and read back by the QML those items run inside that delivery.
#pragma once

#include <cstdint>
#include <iterator>

#include <QtCore/QCoreApplication>
#include <QtCore/QHash>
#include <QtCore/QList>
#include <QtCore/QMetaObject>
#include <QtCore/QObject>
#include <QtCore/QPair>
#include <QtCore/QPoint>
#include <QtCore/QPointF>
#include <QtGui/QEventPoint>
#include <QtGui/QGuiApplication>
#include <QtGui/QInputDevice>
#include <QtGui/QInputEvent>
#include <QtGui/QKeyEvent>
#include <QtGui/QMouseEvent>
#include <QtGui/QPointerEvent>
#include <QtGui/QStyleHints>

namespace platitude::input {

// What kind of input the window is dealt. A pointer's press and the double-click Qt Gui sends after a second press
// are apart: the double carries the second press's own stamp, and is no press of its own.
enum Kind : int { None = 0, Press = 1, Release = 2, Double = 3, KeyDown = 4, KeyUp = 5 };

// The input event last handed to a window: numbered as they come (`serial`), its stamp, and whether its delivery may
// still be under way (`live`). `live` holds until the next input is heard or the event loop turns, so a read outside
// the delivery — a timer, a frame — reads nothing once the loop has turned; one run in the same turn as an input, after
// its delivery (Windows runs a turn's timers after its inputs), still reads that input.
//
// The stamp is the window system's 32 bits of milliseconds, -1 where the event has none, and **one clock for every
// device**: each platform's window system stamps all its devices' inputs on one (Qt 6.12's plugins pass it on as
// made — Windows: `MSG.time` for the mouse, the keys and `WM_POINTER`'s fingers and pens; X11: the server's time;
// Wayland: the compositor's, whose base the protocol leaves unnamed; macOS: `NSEvent.timestamp`), and Qt Gui sends it
// on untouched. Qt stamps an input with its own clock, counted from the application's start, only where a platform
// gives none — a test's finger, Wayland's touch cancel, a tablet's proximity —, none of them a hand's press.
//
// The press an input is or belongs to (`press`, that press's number): a press of the hand — a mouse's, a pen's, a
// finger's on a screen, a key's — is a press of its own; a release, the double-click event after a press, and a mouse
// press made of another (Qt Gui's of a pen's press no item took, a platform's of a finger's) are their device's latest
// press's, never a press of another device made meanwhile; a finger's move or lift is the press of the finger that
// moved or lifted, never another finger's down meanwhile. A held key's repeats are its first press's. And the latest
// press of a pointer — a mouse, a pen, a finger — the hand made before it (`prior`), so a reader can tell whether
// anything was pressed elsewhere between two presses. A key pressed between them presses nothing elsewhere: a modifier
// held for nothing, Shift on its way to a click, a key the control with the focus does not take; a key that moves the
// focus is told by the focus.
//
// The earlier press a press makes the hand's double-click with (`partner`): a mouse press Qt Gui sent as a double's
// second pairs with the mouse press Qt Gui sent before it, whichever device either was made of — Qt Gui keeps one pair
// for the application (`QGuiApplicationPrivate::processMouseEvent`: inside the interval, the same button and window,
// the hand not carried past the platform's distance between, and the press before it no double's second); a finger's
// tap pairs with the window's tap before it inside the interval and the platform's tap distance, as Qt Quick's
// double-tap reading measures (`QQuickDeliveryAgentPrivate::checkIfDoubleTapped`), on any target — wider than Qt Quick,
// which pairs only taps it dealt as a mouse: a tap on the bare ground or on a target that takes the finger itself still
// pairs, as Qt Gui pairs a mouse's presses on any target: the side a hush over a vanished target wants, and a click's
// second press. A finger's tap between a mouse's two presses: on Windows the system makes a mouse press of it too,
// which Qt Gui pairs as any (`QWindowsPointerHandler::translateMouseEvent`'s `MouseEventSynthesizedBySystem`, with the
// touch screen for its device) and Qt Quick drops (`QQuickDeliveryAgentPrivate::handleMouseEvent`) — the tap takes the
// pair there: the mouse's second press pairs with it or with none, never with the mouse's first, and so does the clock,
// which follows Qt Gui's pair (`pairMouse`); elsewhere Qt Quick takes every touch and Qt Gui makes no mouse press of
// it, and the mouse's pair stands.
//
// The earlier press a press closes a double-click with on the parts that answer one (`closes`) — a row's move: a mouse
// press's is Qt Gui's pair, none where a part answering a double-click of its own took the pair's first (`pairOwned`) —
// the double-click is that part's, and its second press drifted off the part onto a row is a click of its own there; a
// finger's is the tap a part took before it (`tapTaken`) — Qt Quick's own reading, which keeps a double-tap for the
// taps it deals a part as a mouse alone: a tap on the bare ground, or on a part that takes the finger itself, opens
// none and spends none; one on a part answering a double-click of its own (the column boundary) spends the tap kept, as
// Qt Quick spends it on that part's double-click, and opens none; and any finger's press past the tap distance or the
// interval of the tap kept drops it (`QQuickDeliveryAgentPrivate::resetIfDoubleTapPrevented`), as its own finger
// dragged past the distance before it lifts does. Read as `partner` is, on the presses' own stamps and on every move
// the window was dealt: how Qt Quick merged the moves between frames changes no pair.
//
// Whether the input lifts a finger off a touch screen (`lifts`): the contact a finger hovers by ends with it, and Qt
// Quick ends that hover inside the lift's delivery (`QQuickMouseArea::mouseReleaseEvent` resets `containsMouse` for a
// finger with no hovering device over the area; `QQuickDeliveryAgentPrivate::clearTouchHover` un-hovers what fingers
// hovered once the last one is up). A cancelled touch is no lift: the sequence was taken away.
//
// Heard where the window is sent each event, which is after the platform and before Qt Quick: a finger's moves the
// window is dealt between two frames are each heard here, and Qt Quick merges them into one it delivers at the next
// frame, or ahead of the next press or lift (`QQuickDeliveryAgentPrivate::compressTouchEvent` /
// `flushFrameSynchronousEvents`) — what no part sees, this does (`strayed`). What the platform merged before the window
// was sent anything — Windows and X11 merge a finger's moves the application is too slow to take, under
// `Qt::AA_CompressHighFrequencyEvents` (`QWindowsPointerHandler`: the latest pointer frame of a history) — nothing in
// the application hears.
struct Dealt {
    std::uint64_t serial = 0;
    int kind = None;
    double stamp = -1;
    int device = -1;
    double press = -1;
    double prior = -1;
    double partner = -1;
    double closes = -1;
    bool lifts = false;
    bool live = false;
    bool settlePosted = false;
};

inline Dealt &dealt()
{
    static Dealt now;
    return now;
}

// Where a pointer's press went, from its press to its lift: where it went down, and the box around every screen
// position the window was dealt for it — a box says whether a position lay outside a rectangle, which is outside
// exactly where one of the box's sides is, and how far the press went from where it went down along each axis. Kept for
// the last presses only: a part asks of a press while it is down or as it ends (`strayed`, `draggedPast`).
struct Way {
    double press = -1;
    double x = 0;
    double y = 0;
    double left = 0;
    double top = 0;
    double right = 0;
    double bottom = 0;
};

inline QList<Way> &ways()
{
    static QList<Way> kept;
    return kept;
}

inline void wayStarts(double press, QPointF at)
{
    QList<Way> &kept = ways();
    kept.append({press, at.x(), at.y(), at.x(), at.y(), at.x(), at.y()});
    if (kept.size() > 32)
        kept.removeFirst();
}

inline void wayGoes(double press, QPointF at)
{
    for (Way &way : ways()) {
        if (way.press != press)
            continue;
        way.left = qMin(way.left, at.x());
        way.top = qMin(way.top, at.y());
        way.right = qMax(way.right, at.x());
        way.bottom = qMax(way.bottom, at.y());
        return;
    }
}

// The tap a part took that the next tap may close a double-tap with, one per window (`tapTaken`): Qt Quick's own
// `touchMousePressTimestamp` / `touchMousePressPos`.
struct Opening {
    double serial = -1;
    unsigned long stamp = 0;
    QPoint at;
};

inline QHash<const QObject *, Opening> &openings()
{
    static QHash<const QObject *, Opening> kept;
    return kept;
}

// A finger's press as the window was dealt it, and the tap it would close, for a part taking it in its delivery
// (`tapTaken`). Kept for the last presses only.
struct TapMade {
    const QObject *window = nullptr;
    double serial = -1;
    unsigned long stamp = 0;
    QPoint at;
    double closes = -1;
};

inline QList<TapMade> &tapsMade()
{
    static QList<TapMade> kept;
    return kept;
}

// A part took the finger's press numbered `serial`, in that press's delivery — one Qt Quick deals it as a mouse,
// whatever part answers it: a press that closes the tap kept (`closes`) spends both, as `checkIfDoubleTapped` does;
// else it is kept for the next tap to close where it `opens` a double-tap on the parts — not the rest of a gesture a
// hush was made for, which a part answers with nothing, nor a tap on a part whose double-click is its own (the column
// boundary) —, and else leaves none. Asked of a press no finger made, or one long gone, it does nothing.
inline void tapTaken(double serial, bool opens)
{
    for (const TapMade &made : tapsMade()) {
        if (made.serial != serial)
            continue;
        openings()[made.window] = made.closes < 0 && opens ? Opening{made.serial, made.stamp, made.at} : Opening{};
        return;
    }
}

// How many keys were pressed at the windows, a held key's repeats not counted (`keysPressed`): a press the window is
// dealt, and the override Qt Gui asks the window first of a press it tries as a shortcut, as a press a shortcut takes
// reaches the window as nothing else (`QWindowSystemInterface::handleShortcutEvent`). A press the window is dealt after
// its override counts twice, which tells the same: a key was pressed.
inline double &keyPresses()
{
    static double count = 0;
    return count;
}

// The mouse press a part answering a double-click of its own took last (`pairOwned`).
inline double &pairOwner()
{
    static double owner = -1;
    return owner;
}

// A part answering a double-click of its own — the column boundary, a split bar — took the mouse press numbered
// `serial`, in that press's delivery: a double-click Qt Gui makes of it with a later press is that part's, so the later
// press closes none on the parts (`closes`), wherever it landed. Asked of a finger's press, it does nothing: a finger's
// taps are paired as Qt Quick pairs them (`tapTaken`).
inline void pairOwned(double serial)
{
    for (const TapMade &made : tapsMade()) {
        if (made.serial == serial)
            return;
    }
    pairOwner() = serial;
}

inline const Way *wayOf(double press)
{
    for (const Way &way : ways()) {
        if (way.press == press)
            return &way;
    }
    return nullptr;
}

// Whether the press numbered `press` went anywhere off the rectangle whose top left corner is at `left`, `top` in the
// screen's coordinates and whose size is `width` by `height` — off it as `QQuickItem::contains` reads a point of a part
// with no mask, in the part's own coordinates: `x >= 0 && y >= 0 && x < width && y < height`, its left and top edges
// on it, its right and bottom edges off it. False for a press with no way kept (a key's, a run's, one long gone).
inline bool strayed(double press, double left, double top, double width, double height)
{
    const Way *way = wayOf(press);
    return way && (way->left - left < 0 || way->top - top < 0 || way->right - left >= width
                   || way->bottom - top >= height);
}

// Whether the press numbered `press` went more than `threshold` from where it went down along either axis, as a pointer
// handler reads a point past its drag threshold (`QQuickPointerHandlerPrivate::dragOverThreshold`: each axis apart, its
// distance rounded to a whole pixel, then strictly past — at a fractional scale a point 0.4 past is still a tap; its
// other test, a start velocity, has none by Qt's default — `QPlatformTheme::defaultThemeHint`). False for a press with
// no way kept.
inline bool draggedPast(double press, double threshold)
{
    const Way *way = wayOf(press);
    const auto past = [threshold](double distance) { return qRound(distance) > threshold; };
    return way && (past(way->x - way->left) || past(way->right - way->x) || past(way->y - way->top)
                   || past(way->bottom - way->y));
}

// Each device as a small number, the same for every event it sends.
inline int deviceNumber(const QInputDevice *device)
{
    static QList<const QInputDevice *> seen;
    if (!device)
        return -1;
    qsizetype at = seen.indexOf(device);
    if (at < 0) {
        seen.append(device);
        at = seen.size() - 1;
    }
    return int(at);
}

// A touch event is a press where a point went down in it, a release where one lifted; a move of fingers already down
// is neither.
inline int touchKind(const QInputEvent *event)
{
    const auto *touch = static_cast<const QPointerEvent *>(event);
    int kind = None;
    for (const QEventPoint &point : touch->points()) {
        if (point.state() == QEventPoint::State::Pressed)
            return Press;
        if (point.state() == QEventPoint::State::Released)
            kind = Release;
    }
    return kind;
}

inline int kindOf(const QInputEvent *event)
{
    switch (event->type()) {
    case QEvent::MouseButtonPress:
    case QEvent::TabletPress:
        return Press;
    case QEvent::MouseButtonRelease:
    case QEvent::TabletRelease:
        return Release;
    case QEvent::MouseButtonDblClick:
        return Double;
    case QEvent::TouchBegin:
    case QEvent::TouchUpdate:
    case QEvent::TouchEnd:
    case QEvent::TouchCancel:
        return touchKind(event);
    case QEvent::KeyPress:
        return KeyDown;
    case QEvent::KeyRelease:
        return KeyUp;
    default:
        return None;
    }
}

// What Qt Gui read of a mouse event it sends a window, kept on the event with no public reader: whether a press is a
// double-click's second (set before the press is sent; the double-click event follows it), and whether a platform
// made the event of another device's input. A copy, made by a class of its own, reads them.
class MouseRead final : public QMouseEvent
{
public:
    explicit MouseRead(const QMouseEvent &event)
        : QMouseEvent(event)
    {
    }
    bool doubled() const
    {
        return m_doubleClick;
    }
    bool synthesized() const
    {
        return m_source != Qt::MouseEventNotSynthesized;
    }
};

// The delivery of every event heard so far is over: nothing is being dealt. Run from the event loop once it turns
// (posted, so after the deliveries of a batch the window system put in together), and by whoever put an event in
// synchronously, as soon as the put returns.
inline void dealtThrough()
{
    dealt().live = false;
}

// Hears every event the application sends: an input event sent to a window is the one being dealt until the next is,
// or until the event loop turns. Items get theirs from inside the window's delivery, which this hears first; what is
// sent to an item directly (a touch Qt Quick deals as a mouse) is the window's event's own, and adds nothing.
class Observer final : public QObject
{
public:
    using QObject::QObject;

    bool eventFilter(QObject *to, QEvent *event) override
    {
        if (to->isWindowType() && event->isInputEvent())
            hear(to, static_cast<const QInputEvent *>(event));
        return false;
    }

private:
    // A device's latest press: its number, the hand's press before it, the tap it pairs with and the tap a part
    // took it would close (a finger's).
    struct Pressed {
        double serial = -1;
        double prior = -1;
        double partner = -1;
        double closes = -1;
    };
    // A window's last tap, which the next tap on the window pairs with wherever either landed: Qt Quick's
    // `touchMousePressTimestamp` / `touchMousePressPos`, kept for every tap (`partner`).
    struct Tap {
        double serial = -1;
        unsigned long stamp = 0;
        QPoint at;
    };

    QHash<int, Pressed> pressed;
    QHash<const QObject *, Tap> taps;
    // The hand's latest press of a pointer.
    double lastPointerPress = -1;
    // The press each pointer still down belongs to: a mouse's or a pen's held down, by its device, and a finger's on
    // a screen, by its device and its point.
    QHash<int, double> held;
    QHash<QPair<int, int>, double> fingers;
    // The mouse press Qt Gui sent last, as the press it is or was made of, and the press it paired that one with.
    double mouseLast = -1;
    double mousePair = -1;

    void hear(const QObject *to, const QInputEvent *event)
    {
        Dealt &now = dealt();
        now.serial += 1;
        now.kind = kindOf(event);
        if (keyPressed(event))
            keyPresses() += 1;
        // An event built with no stamp has 0 (`QInputEvent`'s own); no window system names that time.
        const quint64 at = event->timestamp();
        now.stamp = at == 0 ? -1 : double(std::uint32_t(at));
        now.device = deviceNumber(event->device());
        if (handPress(event))
            notePress(to, event, now);
        else if (event->type() == QEvent::TouchUpdate)
            dragTap(to, event, now.device);
        const Pressed &latest = pressed.value(now.device);
        now.press = latest.serial;
        now.prior = latest.prior;
        now.partner = now.kind == Press || now.kind == Double ? latest.partner : -1;
        now.closes = now.kind == Press || now.kind == Double ? latest.closes : -1;
        if (event->type() == QEvent::MouseButtonPress || event->type() == QEvent::MouseButtonDblClick)
            pairMouse(event, now);
        if (const double finger = follow(event, now); finger >= 0)
            now.press = finger;
        now.lifts = now.kind == Release && fromScreen(event);
        now.live = true;
        if (now.settlePosted)
            return;
        now.settlePosted = true;
        QMetaObject::invokeMethod(
            this,
            [] {
                dealt().settlePosted = false;
                dealtThrough();
            },
            Qt::QueuedConnection);
    }

    // Whether the event is a key's press or the override asked first of one (`keyPresses`), not a held key's repeat.
    static bool keyPressed(const QInputEvent *event)
    {
        const QEvent::Type type = event->type();
        if (type != QEvent::KeyPress && type != QEvent::ShortcutOverride)
            return false;
        return !static_cast<const QKeyEvent *>(event)->isAutoRepeat();
    }

    // Whether the event is a press of the hand's own: not a key's repeat, not a mouse press made of another device's
    // press, not a touch pad's contact.
    static bool handPress(const QInputEvent *event)
    {
        switch (event->type()) {
        case QEvent::KeyPress:
            return !static_cast<const QKeyEvent *>(event)->isAutoRepeat();
        case QEvent::MouseButtonPress: {
            const MouseRead read(*static_cast<const QMouseEvent *>(event));
            const auto type = event->device() ? event->device()->type() : QInputDevice::DeviceType::Mouse;
            const bool pointer = type == QInputDevice::DeviceType::Mouse || type == QInputDevice::DeviceType::TouchPad;
            return !read.synthesized() && pointer;
        }
        case QEvent::TabletPress:
            return true;
        case QEvent::TouchBegin:
        case QEvent::TouchUpdate:
            return touchKind(event) == Press && fromScreen(event);
        default:
            return false;
        }
    }

    void notePress(const QObject *to, const QInputEvent *event, const Dealt &now)
    {
        const bool finger = fromScreen(event);
        const double partner = finger ? tapPartner(to, event, double(now.serial)) : -1;
        const double closes = finger ? tapClosed(to, event, double(now.serial)) : -1;
        pressed[now.device] = {double(now.serial), lastPointerPress, partner, closes};
        if (event->type() != QEvent::KeyPress)
            lastPointerPress = double(now.serial);
    }

    // Follows the way of each pointer down (`Way`): a mouse's or a pen's from the hand's press of it to the release
    // of its last button, a finger's from its press to its lift. Answers the press of the finger this touch event is
    // about — the one pressed or lifted in it, else the first one moved —, -1 for any other event.
    double follow(const QInputEvent *event, const Dealt &now)
    {
        switch (event->type()) {
        case QEvent::MouseButtonPress:
        case QEvent::TabletPress:
            if (handPress(event)) {
                held[now.device] = now.press;
                wayStarts(now.press, static_cast<const QSinglePointEvent *>(event)->globalPosition());
            }
            return -1;
        case QEvent::MouseMove:
        case QEvent::TabletMove:
        case QEvent::MouseButtonRelease:
        case QEvent::TabletRelease: {
            const auto *single = static_cast<const QSinglePointEvent *>(event);
            const auto at = held.constFind(now.device);
            if (at == held.cend())
                return -1;
            wayGoes(*at, single->globalPosition());
            if (single->buttons() == Qt::NoButton && event->type() != QEvent::MouseMove
                && event->type() != QEvent::TabletMove)
                held.remove(now.device);
            return -1;
        }
        case QEvent::TouchBegin:
        case QEvent::TouchUpdate:
        case QEvent::TouchEnd:
            return fromScreen(event) ? followFingers(static_cast<const QPointerEvent *>(event), now) : -1;
        case QEvent::TouchCancel:
            for (auto at = fingers.begin(); at != fingers.end();)
                at = at.key().first == now.device ? fingers.erase(at) : std::next(at);
            return -1;
        default:
            return -1;
        }
    }
    double followFingers(const QPointerEvent *event, const Dealt &now)
    {
        double changed = -1;
        double moved = -1;
        for (const QEventPoint &point : event->points()) {
            const QPair<int, int> finger(now.device, point.id());
            if (point.state() == QEventPoint::State::Pressed) {
                fingers[finger] = now.press;
                wayStarts(now.press, point.globalPosition());
                if (changed < 0)
                    changed = now.press;
                continue;
            }
            const auto at = fingers.constFind(finger);
            if (at == fingers.cend())
                continue;
            const double press = *at;
            wayGoes(press, point.globalPosition());
            if (point.state() == QEventPoint::State::Released) {
                fingers.remove(finger);
                if (changed < 0)
                    changed = press;
            } else if (moved < 0) {
                moved = press;
            }
        }
        return changed >= 0 ? changed : moved;
    }

    // Qt Gui's own pair: the press it marked a double's second, with the mouse press it sent before; its double-click
    // event, with the pair of the press it follows. The pair the parts answer too.
    void pairMouse(const QInputEvent *event, Dealt &now)
    {
        if (event->type() != QEvent::MouseButtonDblClick) {
            const MouseRead read(*static_cast<const QMouseEvent *>(event));
            mousePair = read.doubled() ? mouseLast : -1;
            mouseLast = now.press;
        }
        now.partner = mousePair;
        now.closes = mousePair >= 0 && mousePair == pairOwner() ? -1 : mousePair;
    }

    static bool fromScreen(const QInputEvent *event)
    {
        const auto type = event->type();
        const bool touch = type == QEvent::TouchBegin || type == QEvent::TouchUpdate || type == QEvent::TouchEnd;
        return touch && event->device() && event->device()->type() == QInputDevice::DeviceType::TouchScreen;
    }

    // As `QQuickDeliveryAgentPrivate::checkIfDoubleTapped` and `resetIfDoubleTapPrevented` read a finger's press: the
    // tap before it on the window, inside the interval (unsigned, so none before it) and the tap distance (squared,
    // strictly); a pair spends both.
    double tapPartner(const QObject *window, const QInputEvent *event, double serial)
    {
        const QPoint at = firstPressed(static_cast<const QPointerEvent *>(event));
        Tap &last = taps[window];
        const unsigned long stamp = static_cast<unsigned long>(event->timestamp());
        const bool paired = last.serial >= 0 && withinTap(at - last.at) && stamp - last.stamp < interval();
        const double partner = paired ? last.serial : -1;
        last = paired ? Tap{} : Tap{serial, stamp, at};
        return partner;
    }
    // The tap a part took that a finger's press would close, as Qt Quick reads the press before it is delivered
    // (`resetIfDoubleTapPrevented`): past the tap distance or the interval of that tap, the press drops it; inside
    // both, it is that tap's second, once a part takes it (`tapTaken`). Kept, with the press, for the part to take.
    double tapClosed(const QObject *window, const QInputEvent *event, double serial)
    {
        const QPoint at = firstPressed(static_cast<const QPointerEvent *>(event));
        const unsigned long stamp = static_cast<unsigned long>(event->timestamp());
        Opening &open = openings()[window];
        if (open.serial >= 0 && !(withinTap(at - open.at) && stamp - open.stamp < interval()))
            open = Opening{};
        QList<TapMade> &made = tapsMade();
        made.append({window, serial, stamp, at, open.serial});
        if (made.size() > 32)
            made.removeFirst();
        return open.serial;
    }
    // A finger dragged past the tap distance pairs with nothing after it; and the tap a part took closes nothing once
    // its own finger is dragged so before it lifts — Qt Quick's test of the finger it deals as a mouse
    // (`QQuickDeliveryAgentPrivate::deliverTouchAsMouse`), here on every move the window was dealt.
    void dragTap(const QObject *window, const QInputEvent *event, int device)
    {
        if (!fromScreen(event))
            return;
        Tap &last = taps[window];
        Opening &open = openings()[window];
        for (const QEventPoint &point : static_cast<const QPointerEvent *>(event)->points()) {
            if (point.state() != QEventPoint::State::Updated)
                continue;
            const QPoint at = point.globalPosition().toPoint();
            if (last.serial >= 0 && !withinTap(at - last.at))
                last = Tap{};
            const bool opener = fingers.value(QPair<int, int>(device, point.id()), -1) == open.serial;
            if (open.serial >= 0 && opener && !withinTap(at - open.at))
                open = Opening{};
        }
    }
    static QPoint firstPressed(const QPointerEvent *event)
    {
        for (const QEventPoint &point : event->points()) {
            if (point.state() == QEventPoint::State::Pressed)
                return point.globalPosition().toPoint();
        }
        return {};
    }
    static bool withinTap(QPoint apart)
    {
        const qint64 reach = QGuiApplication::styleHints()->touchDoubleTapDistance();
        return qint64(apart.x()) * apart.x() + qint64(apart.y()) * apart.y() < reach * reach;
    }
    static unsigned long interval()
    {
        return static_cast<unsigned long>(QGuiApplication::styleHints()->mouseDoubleClickInterval());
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
    app->installEventFilter(new Observer(app));
}

inline double dealtSerial()
{
    return dealt().live ? double(dealt().serial) : -1;
}

inline double dealtStamp()
{
    return dealt().live ? dealt().stamp : -1;
}

inline int dealtKind()
{
    return dealt().live ? dealt().kind : int(None);
}

inline double dealtPress()
{
    return dealt().live ? dealt().press : -1;
}

inline double dealtPrior()
{
    return dealt().live ? dealt().prior : -1;
}

inline double dealtPartner()
{
    return dealt().live ? dealt().partner : -1;
}

inline double keysPressed()
{
    return keyPresses();
}

inline double dealtCloses()
{
    return dealt().live ? dealt().closes : -1;
}

inline bool dealtLifts()
{
    return dealt().live && dealt().lifts;
}

} // namespace platitude::input
