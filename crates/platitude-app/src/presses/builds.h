// What the presses tests' stepped builds (`presses::builds`) ask of Qt: an incubation controller that builds only when
// the scene says so and stops where a build says, and the window's picture read back pixel by pixel.
#pragma once

#include <QtGui/QColor>
#include <QtGui/QGuiApplication>
#include <QtGui/QImage>
#include <QtQml/QQmlEngine>
#include <QtQml/QQmlIncubationController>
#include <QtQuick/QQuickWindow>

#include <atomic>

#include "platitude-app/src/presses/turns.h"

namespace platitude::presses {

// The engine's background builds — an `incubateObject(…, Qt.Asynchronous)`, a list's rows past its edge — run only in
// `runBuilds`, and as far as a build lets them: one that calls `stopBuilds` from a binding stops at the next point the
// builder checks (after that binding, `QQmlObjectCreator::finalize`). Installed before the scene loads: a window gives
// the engine its own controller only where it has none (`QQuickWindowQmlImpl::classBegin`), which builds a slice of
// wall clock at a go between frames.
class SteppedBuilds final : public QQmlIncubationController
{
public:
    std::atomic<bool> running{false};
};

inline SteppedBuilds *&steppedBuilds()
{
    static SteppedBuilds *builds = nullptr;
    return builds;
}

inline void takeBuilds(QQmlEngine &engine)
{
    if (steppedBuilds())
        return;
    steppedBuilds() = new SteppedBuilds();
    engine.setIncubationController(steppedBuilds());
}

// Builds until a build stops them or none is left; answers how many are left (-1 with no stepped builds).
inline int runBuilds()
{
    SteppedBuilds *builds = steppedBuilds();
    if (!builds)
        return -1;
    builds->running.store(true);
    builds->incubateWhile(&builds->running);
    return builds->incubatingObjectCount();
}

inline void stopBuilds()
{
    if (SteppedBuilds *builds = steppedBuilds())
        builds->running.store(false);
}

// The shown window's picture as it would be drawn now: a frame of its own, polish (a canvas's paint) included
// (`QQuickWindow::grabWindow`).
inline QImage windowPicture()
{
    for (QWindow *window : QGuiApplication::topLevelWindows()) {
        auto *quick = qobject_cast<QQuickWindow *>(window);
        if (quick && quick->isVisible())
            return quick->grabWindow();
    }
    return QImage();
}

// The colour at (x, y) of the window's picture, `#rrggbb`; empty off the picture.
inline QString inkAt(int x, int y)
{
    const QImage picture = windowPicture();
    if (!picture.valid(x, y))
        return QString();
    return QColor(picture.pixel(x, y)).name();
}

// How many pixels of the `w` × `h` block at (ax, ay) differ from the block at (bx, by), in one picture of the window;
// -1 where either block is off it.
inline int pixelsApart(int ax, int ay, int bx, int by, int w, int h)
{
    const QImage picture = windowPicture();
    if (!picture.valid(ax + w - 1, ay + h - 1) || !picture.valid(bx + w - 1, by + h - 1) || !picture.valid(ax, ay)
        || !picture.valid(bx, by))
        return -1;
    int differing = 0;
    for (int y = 0; y < h; ++y)
        for (int x = 0; x < w; ++x)
            if (picture.pixel(ax + x, ay + y) != picture.pixel(bx + x, by + y))
                ++differing;
    return differing;
}

} // namespace platitude::presses
