use super::{
    CSV_HEADER, Conditions, Desktop, Limits, Sample, Series, WAKE_SECS, csv_row, parse_sample,
};

#[test]
fn an_os_high_water_mark_preserves_a_peak_between_samples() {
    let mut series = Series::default();
    let mut tick = sample(100, true, 1, 0, 0);
    tick.os_peak_working_set = Some(900);
    series.absorb(tick, 0);
    series.absorb(sample(120, true, 2, 0, 0), 100_000);
    assert_eq!(series.peak_working_set, 120);
    assert_eq!(series.os_peak_working_set, Some(900));
    assert_eq!(
        parse_sample("ws=100 pv=50 peakws=900")
            .unwrap()
            .os_peak_working_set,
        Some(900)
    );
    assert_eq!(
        parse_sample("ws=100 pv=50").unwrap().os_peak_working_set,
        None
    );
}

fn sample(ws: u64, fg: bool, tick: u64, app: u64, idle: u64) -> Sample {
    Sample {
        working_set: ws,
        os_peak_working_set: None,
        private: ws / 2,
        job_peak_commit: None,
        desktop: Some(Desktop {
            display: "\\\\.\\DISPLAY2".into(),
            foreground: fg,
            interactive: true,
            dark: Some(false),
            away_ms: 0,
            minimized: false,
            windowed: true,
        }),
        // One tick of a 24-thread machine: 24 cores * 100ms in 100ns units.
        kernel: tick * 24_000_000,
        user: 0,
        idle,
        app,
        own: app,
        job: false,
    }
}

fn desk(sample: &mut Sample) -> &mut Desktop {
    sample
        .desktop
        .as_mut()
        .expect("a tick that read the desktop")
}

/// The job's mark only rises; a process in no job has none.
#[test]
fn the_most_the_process_and_its_children_held_is_kept() {
    let said = |line: &str| parse_sample(line).expect("a line parses").job_peak_commit;
    assert_eq!(said("ws=100 pv=50 job=1 jobpeak=700"), Some(700));
    assert_eq!(said("ws=100 pv=50 job=0 jobpeak=-1"), None);
    assert_eq!(said("ws=100 pv=50"), None);
    let mut series = Series::default();
    for (tick, peak) in [(1, Some(700)), (2, None), (3, Some(900)), (4, Some(900))] {
        let mut sampled = sample(100, true, tick, 0, 0);
        sampled.job_peak_commit = peak;
        series.absorb(sampled, tick * 100_000);
    }
    assert_eq!(series.job_peak_commit, Some(900));
}

#[test]
fn a_sampler_line_parses_into_a_tick() {
    let line = "ws=123 pv=456 display=\\\\.\\DISPLAY1 win=1 fg=1 int=1 min=0 k=7 u=8 i=9 \
                app=10 own=4 job=1 dark=1";
    let mut parsed = parse_sample(line).expect("a whole line parses");
    assert!(parsed.job, "the children were counted");
    assert_eq!(parsed.own, 4);
    assert_eq!(parsed.working_set, 123);
    assert_eq!(parsed.private, 456);
    assert_eq!(
        (parsed.kernel, parsed.user, parsed.idle, parsed.app),
        (7, 8, 9, 10)
    );
    let seen = desk(&mut parsed);
    assert_eq!(seen.dark, Some(true), "the display was off");
    assert_eq!(seen.display, "\\\\.\\DISPLAY1");
    assert!(seen.windowed && seen.foreground && seen.interactive && !seen.minimized);
    // Before the window exists the display is a dash; before
    // the power broadcast answered, the screen's state is nothing.
    let mut bare =
        parse_sample("ws=1 pv=1 display=- win=0 fg=0 int=1 min=0 k=0 u=0 i=0 app=0 dark=-")
            .unwrap();
    let bare = desk(&mut bare);
    assert!(bare.display.is_empty() && !bare.windowed && bare.interactive);
    assert_eq!(bare.dark, None);
    // A line that lacks `int=` is a locked session, never a tick that read
    // no desktop: the key renamed on one side only must not open the lock
    // gate.
    let mut short = parse_sample("ws=1 pv=1 dark=0").unwrap();
    let short = desk(&mut short);
    assert_eq!(short.dark, Some(false));
    assert!(!short.interactive);
    assert!(parse_sample("PowerShell said something else entirely").is_none());
}

#[test]
fn the_peak_and_the_last_reading_come_off_one_series() {
    let mut series = Series::default();
    series.absorb(sample(100, true, 1, 0, 24_000_000), 0);
    series.absorb(sample(300, true, 2, 0, 48_000_000), 0);
    series.absorb(sample(200, true, 3, 0, 72_000_000), 0);
    assert_eq!(series.peak_working_set, 300);
    assert_eq!(series.last.map(|s| s.working_set), Some(200));
    assert_eq!(series.conditions.samples, 3);
}

#[test]
fn an_idle_machine_reads_as_no_foreign_load() {
    let mut series = Series::default();
    // Every 100ns of capacity went to idle.
    series.absorb(sample(100, true, 1, 0, 24_000_000), 0);
    series.absorb(sample(100, true, 2, 0, 48_000_000), 0);
    assert!(series.conditions.busy_percent.abs() < 0.001);
    assert!(
        series
            .conditions
            .complaint(&Limits::default(), None, false)
            .is_none()
    );
}

#[test]
fn work_the_measured_process_did_is_not_foreign_load() {
    let mut series = Series::default();
    // Half the machine busy, and all of it the app's own.
    series.absorb(sample(100, true, 1, 0, 24_000_000), 0);
    series.absorb(sample(100, true, 2, 12_000_000, 36_000_000), 0);
    assert!((series.conditions.busy_percent - 50.0).abs() < 0.001);
    assert!(series.conditions.foreign_percent.abs() < 0.001);
    assert!(
        series
            .conditions
            .complaint(&Limits::default(), None, false)
            .is_none()
    );
}

#[test]
fn a_busy_machine_is_refused_and_names_the_share() {
    let mut series = Series::default();
    series.absorb(sample(100, true, 1, 0, 24_000_000), 0);
    series.absorb(sample(100, true, 2, 0, 36_000_000), 0);
    let complaint = series
        .conditions
        .complaint(&Limits::default(), None, false)
        .expect("half the machine went elsewhere");
    assert!(complaint.contains("50.0%"), "{complaint}");
    assert!(
        series
            .conditions
            .complaint(&Limits::OPEN, None, false)
            .is_none()
    );
}

/// The Linux sampler's tick (`linux::linux_sample_once`): memory and
/// processor time, nothing of a lock, a window or a screen. A quiet run
/// there is a reading, under either renderer; a busy one is still refused.
#[test]
fn a_run_that_read_no_desktop_is_held_to_the_processor_alone() {
    let proc_only = |busy_share: u64| {
        let mut series = Series::default();
        for tick in 1..=10 {
            series.absorb(
                Sample {
                    working_set: 100,
                    private: 50,
                    kernel: tick * 24_000_000,
                    idle: tick * 24_000_000 * (100 - busy_share) / 100,
                    ..Sample::default()
                },
                tick * 100_000,
            );
        }
        series.conditions
    };
    let quiet = proc_only(0);
    for software in [false, true] {
        assert_eq!(
            quiet.complaint(&Limits::default(), None, software),
            None,
            "software={software}"
        );
    }
    let busy = proc_only(50)
        .complaint(&Limits::default(), None, false)
        .expect("half the machine went elsewhere");
    assert!(busy.contains("50.0% of the machine"), "{busy}");
}

/// A row has a field for every column, and a tick that read no desktop
/// says so in every column the desktop fills, instead of a locked session
/// on a dark screen.
#[test]
fn a_csv_row_dashes_what_the_tick_did_not_read() {
    let columns = CSV_HEADER.split(',').count();
    let windows = sample(100, true, 1, 7, 0);
    let read = csv_row(5, &windows);
    assert_eq!(read.split(',').count(), columns, "{read}");
    assert_eq!(
        read,
        "5,100,50,\\\\.\\DISPLAY2,1,1,1,0,24000000,0,0,7,7,0,0,,"
    );
    let linux = Sample {
        desktop: None,
        ..windows
    };
    let unread = csv_row(5, &linux);
    assert_eq!(unread.split(',').count(), columns, "{unread}");
    assert_eq!(unread, "5,100,50,-,-,-,-,-,24000000,0,0,7,7,0,-,,");
}

/// Losing the front is recorded, not refused (`Desktop::foreground`):
/// every tick of a healthy run can read `fg=0`.
#[test]
fn a_window_that_lost_the_front_is_still_a_reading() {
    let mut series = Series::default();
    for tick in 1..=10 {
        series.absorb(sample(100, tick > 3, tick, 0, tick * 24_000_000), 0);
    }
    assert!(
        series
            .conditions
            .complaint(&Limits::default(), None, false)
            .is_none()
    );
    assert_eq!(series.conditions.foreground_share(), Some(0.7));
}

#[test]
fn a_locked_session_is_refused() {
    let mut series = Series::default();
    for tick in 1..=10 {
        let mut tick_sample = sample(100, false, tick, 0, tick * 24_000_000);
        desk(&mut tick_sample).interactive = tick < 8;
        series.absorb(tick_sample, 0);
    }
    let complaint = series
        .conditions
        .complaint(&Limits::default(), None, false)
        .expect("three ticks in a row with nobody able to look");
    assert!(
        complaint.contains("for 3 of 10 sampled ticks"),
        "{complaint}"
    );
    assert!(
        series
            .conditions
            .complaint(&Limits::OPEN, None, false)
            .is_none()
    );
}

#[test]
fn a_blink_of_the_secure_desktop_is_not() {
    let mut series = Series::default();
    for tick in 1..=10 {
        let mut tick_sample = sample(100, true, tick, 0, tick * 24_000_000);
        desk(&mut tick_sample).interactive = tick != 4 && tick != 5;
        series.absorb(tick_sample, 0);
    }
    assert_eq!(series.conditions.longest_blind, 2);
    assert!(
        series
            .conditions
            .complaint(&Limits::default(), None, false)
            .is_none()
    );
}

#[test]
fn scattered_blinks_do_not_add_up_to_a_lock() {
    let mut series = Series::default();
    for tick in 1..=12 {
        let mut tick_sample = sample(100, true, tick, 0, tick * 24_000_000);
        desk(&mut tick_sample).interactive = tick % 5 != 0;
        series.absorb(tick_sample, 0);
    }
    assert_eq!(series.conditions.interactive, 10);
    assert_eq!(series.conditions.longest_blind, 1);
    assert!(
        series
            .conditions
            .complaint(&Limits::default(), None, false)
            .is_none()
    );
}

/// Where the window was in its first second is not held against it
/// (`SETTLED_TICKS`); a move after that is.
#[test]
fn a_window_that_changed_screens_after_settling_is_refused() {
    let mut settling = Conditions::default();
    let arrived = sample(100, true, 1, 0, 24_000_000);
    let mut elsewhere = arrived.clone();
    desk(&mut elsewhere).display = "\\\\.\\DISPLAY1".into();
    settling.absorb(&elsewhere, None);
    for _ in 0..12 {
        settling.absorb(&arrived, None);
    }
    assert!(
        settling
            .complaint(&Limits::default(), None, false)
            .is_none()
    );
    assert_eq!(settling.displays, ["\\\\.\\DISPLAY2"]);

    let mut wandered = settling.clone();
    wandered.absorb(&elsewhere, None);
    let complaint = wandered
        .complaint(&Limits::default(), None, false)
        .expect("a second screen once the window was placed");
    assert!(complaint.contains("moved between screens"), "{complaint}");
}

#[test]
fn a_minimised_window_is_refused_before_anything_else() {
    let mut conditions = Conditions::default();
    let mut down = sample(100, false, 1, 0, 24_000_000);
    desk(&mut down).minimized = true;
    conditions.absorb(&down, None);
    conditions.absorb(&down, None);
    assert!(
        conditions
            .complaint(&Limits::default(), None, false)
            .is_some_and(|c| c.contains("minimised"))
    );
}

#[test]
fn a_wake_helper_that_stopped_is_refused() {
    let alive = |away_ms| {
        let mut conditions = Conditions::default();
        for tick in 1..=10 {
            let mut tick_sample = sample(100, true, tick, 0, tick * 24_000_000);
            desk(&mut tick_sample).away_ms = away_ms;
            conditions.absorb(&tick_sample, None);
        }
        conditions
    };
    // One interval and a bit is what a running helper leaves behind.
    assert!(
        alive(WAKE_SECS * 1_000 + 500)
            .complaint(&Limits::default(), None, false)
            .is_none()
    );
    let stopped = alive(WAKE_SECS * 3_000);
    let complaint = stopped
        .complaint(&Limits::default(), None, false)
        .expect("nothing has injected an input for three intervals");
    assert!(complaint.contains("wake helper"), "{complaint}");
    assert!(stopped.complaint(&Limits::OPEN, None, false).is_none());
}

#[test]
fn a_window_that_came_up_on_another_screen_is_refused() {
    let mut conditions = Conditions::default();
    // Past the settling window, or the window has not been seen on
    // any screen yet and there is nothing to compare.
    for tick in 1..=14 {
        conditions.absorb(&sample(100, true, tick, 0, tick * 24_000_000), None);
    }
    assert_eq!(conditions.displays, ["\\\\.\\DISPLAY2"]);
    assert!(
        conditions
            .complaint(&Limits::default(), Some("\\\\.\\DISPLAY2"), false)
            .is_none()
    );
    let complaint = conditions
        .complaint(&Limits::default(), Some("\\\\.\\DISPLAY1"), false)
        .expect("the window is on DISPLAY2 and the frames would be read against DISPLAY1");
    assert!(
        complaint.contains("pinned to \\\\.\\DISPLAY1"),
        "{complaint}"
    );
}

/// Started suspended, as the app is, so the child is spawned only after the
/// join.
#[cfg(windows)]
#[test]
fn the_children_of_the_watched_process_are_counted_as_its_own() {
    use std::os::windows::process::CommandExt;
    use std::time::Duration;
    let yard = crate::yard::Yard::new("sampler");
    let csv = yard.join("samples.csv");
    let file = std::fs::File::create(&csv).expect("a csv to write");
    let armed = super::arm(Duration::from_secs(30), file, false).expect("an armed sampler");
    let mut child = std::process::Command::new("cmd")
        .args([
            "/C",
            "powershell -NoProfile -Command \"$s=0; 1..300000 | ForEach-Object { $s += $_ }\" & \
             ping -n 2 127.0.0.1 >nul",
        ])
        .creation_flags(super::CREATE_SUSPENDED)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("a process with a child");
    let (sampler, _started) = armed
        .watch(child.id())
        .expect("the sampler joined and resumed the process");
    child.wait().expect("the process ends on its own");
    let series = sampler.finish().expect("the sampler ran to the end");
    let last = series.last.expect("at least one sample");
    assert!(
        series.conditions.children_counted,
        "the process joined the job object"
    );
    assert!(
        last.app > last.own,
        "the child's time is counted as the process's: app={} own={}",
        last.app,
        last.own
    );
    // The power broadcast answers on registration, so every tick of a
    // live sampler knows whether the display is off.
    assert!(
        last.desktop.as_ref().and_then(|seen| seen.dark).is_some(),
        "the display's power state was read: {last:?}"
    );
}

/// One dark tick refuses a D3D run, sooner than the wake helper's interval
/// would; a software run's ticks — lit, dark, flipping, or never answered —
/// refuse nothing.
#[test]
fn the_screen_is_a_condition_of_a_d3d_run_alone() {
    let with = |dark: Option<bool>| {
        let mut tick_sample = sample(100, true, 1, 0, 24_000_000);
        desk(&mut tick_sample).dark = dark;
        tick_sample
    };
    let series = |ticks: &[Option<bool>]| {
        let mut series = Series::default();
        for dark in ticks {
            series.absorb(with(*dark), 0);
        }
        series
    };
    let d3d = false;
    let software = true;
    let lit = series(&[Some(false), Some(false)]);
    assert!(
        lit.conditions
            .complaint(&Limits::default(), None, d3d)
            .is_none()
    );
    assert!(
        lit.conditions
            .complaint(&Limits::default(), None, software)
            .is_none()
    );
    let dark = series(&[Some(true), Some(true)]);
    let refused = dark
        .conditions
        .complaint(&Limits::default(), None, d3d)
        .expect("a dark tick under a D3D run");
    assert!(refused.contains("display was off for 2 of 2"), "{refused}");
    assert!(refused.contains("--software"), "{refused}");
    assert!(
        dark.conditions
            .complaint(&Limits::default(), None, software)
            .is_none()
    );
    let flipping = series(&[Some(true), Some(false), Some(true)]);
    assert!(
        flipping
            .conditions
            .complaint(&Limits::default(), None, d3d)
            .is_some()
    );
    assert!(
        flipping
            .conditions
            .complaint(&Limits::default(), None, software)
            .is_none()
    );
    assert_eq!((flipping.conditions.dark, flipping.conditions.lit), (2, 1));
    let unread = series(&[None, None]);
    assert!(
        unread
            .conditions
            .complaint(&Limits::default(), None, d3d)
            .is_none()
    );
    assert!(
        unread
            .conditions
            .complaint(&Limits::default(), None, software)
            .is_none()
    );
    assert_eq!((unread.conditions.dark, unread.conditions.lit), (0, 0));
    // --allow-noisy opens this gate with every other.
    assert!(
        dark.conditions
            .complaint(&Limits::OPEN, None, d3d)
            .is_none()
    );
}

#[test]
fn a_software_run_is_not_refused_for_the_wake_helper_it_never_had() {
    let away = |dark: bool| {
        let mut series = Series::default();
        for _ in 0..2 {
            let mut tick_sample = sample(100, true, 1, 0, 24_000_000);
            desk(&mut tick_sample).dark = Some(dark);
            desk(&mut tick_sample).away_ms = WAKE_SECS * 10_000;
            series.absorb(tick_sample, 0);
        }
        series
    };
    assert!(
        away(true)
            .conditions
            .complaint(&Limits::default(), None, true)
            .is_none()
    );
    assert!(
        away(false)
            .conditions
            .complaint(&Limits::default(), None, true)
            .is_none()
    );
    let refused = away(false)
        .conditions
        .complaint(&Limits::default(), None, false)
        .expect("a stopped helper under a D3D run");
    assert!(refused.contains("wake helper"), "{refused}");
}
