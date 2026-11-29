//! The subclass that owns `WM_NCHITTEST`, and the two other frame
//! messages it takes with it.

use super::*;

/// `TrackPopupMenu` flags: hand the choice back, and take a
/// right-button press as a choice (winuser.h).
const TPM_RETURNCMD: u32 = 0x0100;
const TPM_RIGHTBUTTON: u32 = 0x0002;

/// Whether the window covers the whole work area — this window's
/// "maximised". Not `IsZoomed`: a frameless window Qt maximises is not
/// zoomed, so off it the top 8px of a maximised window — the tab row —
/// would answer as a resize edge. The edges only need to know whether
/// there is anywhere left to drag one to.
fn fills_work_area(window: *mut c_void) -> bool {
    let mut rect = Rect::default();
    let mut info = MonitorInfo {
        size: size_of::<MonitorInfo>() as u32,
        ..MonitorInfo::default()
    };
    // SAFETY: `window` is live for this call; both fill locals of the
    // shape they document.
    let known = unsafe {
        GetWindowRect(window, &mut rect);
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info) != 0
    };
    let work = info.work;
    known
        && rect.left <= work.left
        && rect.top <= work.top
        && rect.right >= work.right
        && rect.bottom >= work.bottom
}

// ---- the frame's answers, owned (see `take_frame_hit_test`) --------

const WM_NCHITTEST: u32 = 0x0084;
const WM_NCRBUTTONUP: u32 = 0x00A5;
/// The hit-test answers this window hands out (winuser.h).
const HTCLIENT: isize = 1;
const HTCAPTION: isize = 2;
const HTLEFT: isize = 10;
const HTRIGHT: isize = 11;
const HTTOP: isize = 12;
const HTTOPLEFT: isize = 13;
const HTTOPRIGHT: isize = 14;
const HTBOTTOM: isize = 15;
const HTBOTTOMLEFT: isize = 16;
const HTBOTTOMRIGHT: isize = 17;
/// `SM_CXSIZEFRAME` + `SM_CXPADDEDBORDER` (winuser.h) is the invisible
/// resize border's width; the first alone is the pre-Vista number.
const SM_CXSIZEFRAME: i32 = 32;
const SM_CXPADDEDBORDER: i32 = 92;
const FRAME_SUBCLASS_ID: usize = 7;

/// The band's empty runs as `set_caption_strips` reports them: scene
/// pixels, and the ratio the scene is drawn at.
#[derive(Clone, Copy)]
struct Strips {
    runs: [(f64, f64); CAPTION_RUNS],
    bottom: f64,
    ratio: f64,
}

thread_local! {
    static STRIPS: Cell<Strips> = const {
        Cell::new(Strips {
            runs: [(0.0, 0.0); CAPTION_RUNS],
            bottom: 0.0,
            ratio: 0.0,
        })
    };
    /// Every point is client while set (`set_frame_yielded`).
    static YIELDED: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn set_caption_strips(runs: [(f64, f64); CAPTION_RUNS], bottom: f64, ratio: f64) {
    STRIPS.set(Strips {
        runs,
        bottom,
        ratio,
    });
}

/// Whether a client point, in device pixels, stands in a strip. Scene x0
/// is client x0, so only the scale is owed: the window's ratio, by which Qt
/// reads a pointer into the scene (`QHighDpi::fromNativeLocalPosition`,
/// 6.12). It is the DPI's scale times `QT_SCALE_FACTOR`, so the DPI alone
/// lays a strip short of where it is drawn. Scene coordinates are the
/// root's, its scale in them (`Main.atRatio`), and a press goes back
/// through the same, so nothing else is owed.
fn in_strip(strips: Strips, x: f64, y: f64) -> bool {
    let scale = strips.ratio;
    let in_run = |&(x0, x1): &(f64, f64)| x1 > x0 && x >= x0 * scale && x < x1 * scale;
    y < strips.bottom * scale && strips.runs.iter().any(in_run)
}

pub(crate) fn set_frame_yielded(yielded: bool) {
    YIELDED.set(yielded);
}

pub(crate) fn take_frame_hit_test() {
    // SAFETY: as in `square_corners` — the same walk.
    unsafe {
        EnumThreadWindows(GetCurrentThreadId(), claim_one, 0);
    }
}

/// Only the windows that are up: Qt keeps hidden helper windows on
/// this thread, and those never meet a pointer.
extern "system" fn claim_one(window: *mut c_void, _param: isize) -> i32 {
    // SAFETY: `window` is live for the callback, and the proc is a real
    // `extern "system"` function of the shape the subclass expects.
    unsafe {
        if IsWindowVisible(window) != 0 {
            SetWindowSubclass(window, frame_proc, FRAME_SUBCLASS_ID, 0);
        }
    }
    1
}

extern "system" fn frame_proc(
    window: *mut c_void,
    message: u32,
    wparam: usize,
    lparam: isize,
    _id: usize,
    _data: usize,
) -> isize {
    if message == WM_NCHITTEST {
        return hit_test(window, lparam);
    }
    if message == WM_NCRBUTTONUP && wparam as isize == HTCAPTION {
        let (x, y) = screen_point(lparam);
        open_system_menu(window, x, y);
        return 0;
    }
    // Windows would maximise onto the monitor's rectangle inflated by the
    // resize border, spilling onto the neighbouring monitor;
    // `clamp_maximized` pins it to the work area. Passed on first, so
    // only the two fields this is about change.
    if message == WM_GETMINMAXINFO {
        // SAFETY: passing the message on is what a subclass does.
        let passed = unsafe { DefSubclassProc(window, message, wparam, lparam) };
        clamp_maximized(window, lparam);
        return passed;
    }
    // SAFETY: passing the message on is what a subclass does.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// Writes the work area into the `MINMAXINFO` a maximise is about to
/// be made from; the origin is in the monitor's own coordinates.
fn clamp_maximized(window: *mut c_void, lparam: isize) {
    let mut info = MonitorInfo {
        size: size_of::<MonitorInfo>() as u32,
        ..MonitorInfo::default()
    };
    // SAFETY: `window` is the live handle the message arrived on, and
    // the call fills a local of the shape it documents.
    let known = unsafe {
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info) != 0
    };
    if !known {
        return;
    }
    let (work, screen) = (info.work, info.monitor);
    // SAFETY: `lparam` on this message is a pointer to a `MINMAXINFO`
    // owned by the caller, which is ours to fill in for the length of
    // the call — that is what the message is for.
    let wanted = unsafe { &mut *(lparam as *mut MinMaxInfo) };
    wanted.max_size = Point {
        x: work.right - work.left,
        y: work.bottom - work.top,
    };
    wanted.max_position = Point {
        x: work.left - screen.left,
        y: work.top - screen.top,
    };
}

/// Both halves of an `lParam` that carries a screen point — signed,
/// because a second monitor to the left is negative territory.
fn screen_point(lparam: isize) -> (i32, i32) {
    let x = (lparam & 0xFFFF) as u16 as i16 as i32;
    let y = ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32;
    (x, y)
}

/// The borders are measured as Qt's own custom chrome measures them
/// (`getResizeBorderThickness(savedDpi())` under
/// `Qt::ExpandedClientAreaHint`, 6.12): gone while maximised, at the
/// window's own DPI otherwise, which `QT_SCALE_FACTOR` leaves alone — the
/// strips are at the window's ratio (`in_strip`). Asked first whether the
/// frame is yielded, which makes every point client.
fn hit_test(window: *mut c_void, lparam: isize) -> isize {
    if YIELDED.get() {
        return HTCLIENT;
    }
    let (x, y) = screen_point(lparam);
    let mut rect = Rect::default();
    // SAFETY: `window` is the live handle this message arrived on,
    // and `rect` is a local the call fills in.
    let (maximized, dpi) = unsafe {
        GetWindowRect(window, &mut rect);
        (fills_work_area(window), GetDpiForWindow(window))
    };
    let dpi = if dpi > 0 { dpi } else { 96 };
    if !maximized {
        // SAFETY: reads two system-wide integers.
        let border = unsafe {
            GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi)
                + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
        };
        let left = x >= rect.left && x < rect.left + border;
        let right = x > rect.right - border && x <= rect.right;
        let top = y >= rect.top && y < rect.top + border;
        let bottom = y > rect.bottom - border && y <= rect.bottom;
        if left {
            return if top {
                HTTOPLEFT
            } else if bottom {
                HTBOTTOMLEFT
            } else {
                HTLEFT
            };
        }
        if right {
            return if top {
                HTTOPRIGHT
            } else if bottom {
                HTBOTTOMRIGHT
            } else {
                HTRIGHT
            };
        }
        if top {
            return HTTOP;
        }
        if bottom {
            return HTBOTTOM;
        }
    }
    let mut point = Point { x, y };
    // SAFETY: as above.
    unsafe {
        ScreenToClient(window, &mut point);
    }
    if in_strip(STRIPS.get(), f64::from(point.x), f64::from(point.y)) {
        return HTCAPTION;
    }
    HTCLIENT
}

/// The window menu at the pointer, tracked here: the frame has no
/// `WS_CAPTION` for `DefWindowProc` to hang it on.
fn open_system_menu(window: *mut c_void, x: i32, y: i32) {
    // SAFETY: each call takes plain integers or a handle Windows just
    // handed back, and none of them takes ownership of anything.
    unsafe {
        let menu = GetSystemMenu(window, 0);
        if menu.is_null() {
            return;
        }
        // The menu closes when its window loses the foreground, which
        // it can only do once it has it.
        SetForegroundWindow(window);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            x,
            y,
            0,
            window,
            std::ptr::null(),
        );
        if chosen != 0 {
            PostMessageW(window, WM_SYSCOMMAND, chosen as usize, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asked before the window is, so the answer needs no handle.
    #[test]
    fn a_yielded_frame_answers_every_point_as_client() {
        set_frame_yielded(true);
        assert_eq!(hit_test(std::ptr::null_mut(), 0), HTCLIENT);
    }

    /// A band at `QT_SCALE_FACTOR=1.25` on a 96 DPI screen: the run past the
    /// last tab's `+` at 400..700, the seam before the window's buttons at
    /// 900..950, 40 tall, in scene pixels.
    fn strips_at_a_scale_factor() -> Strips {
        Strips {
            runs: [(400.0, 700.0), (900.0, 950.0)],
            bottom: 40.0,
            ratio: 1.25,
        }
    }

    #[test]
    fn a_strip_drawn_past_the_dpi_s_scale_is_caption_where_it_is_drawn() {
        let strips = strips_at_a_scale_factor();
        for (x, y) in [(500.0, 0.0), (800.0, 20.0), (874.0, 49.0), (1150.0, 20.0)] {
            assert!(in_strip(strips, x, y), "({x}, {y})");
        }
    }

    #[test]
    fn what_stands_beside_and_under_a_strip_stays_client_past_the_dpi_s_scale() {
        let strips = strips_at_a_scale_factor();
        for (x, y) in [(499.0, 20.0), (875.0, 20.0), (800.0, 50.0)] {
            assert!(!in_strip(strips, x, y), "({x}, {y})");
        }
    }
}
