//! The app's QML under presses made at times of the test's own. When a
//! press was made and when it is dealt are two things a frozen window
//! parts, and QML's `TestCase` cannot part them: it stamps each press more
//! than half a second after the release before it (`quicktestevent.cpp`),
//! past the offscreen platform's double-click window, so no two presses of
//! its own make a double.
//!
//! A scene (`tests/presses/*.qml`) runs offscreen in a copy of this binary
//! started for it ([`child`]) and puts its presses in with [`hand`]'s
//! `PressHand`; a module per scene holds its tests. A scene with no window
//! can run its timers on [`clock`]'s `SteppedClock` instead of the time
//! passing, and a scene whose test asks for it builds in the background
//! only as far as it says ([`builds`]).

mod background;
mod bars;
mod builds;
mod child;
mod clock;
mod double;
mod escape;
mod hand;
mod hold;
mod reclick;
mod split;
mod telling;
