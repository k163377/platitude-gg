use super::*;
use crate::perf::options::parse;

/// After the second line, a clock still running would kill a run that had
/// already finished.
#[test]
fn the_bench_clock_runs_only_between_its_two_lines() {
    use std::sync::atomic::Ordering::Relaxed;
    let scroll = Scroll::default();
    assert!(!scroll.running());
    scroll.began.store(true, Relaxed);
    assert!(scroll.running());
    scroll.ended.store(true, Relaxed);
    assert!(!scroll.running());
}

#[test]
fn a_tracing_field_reads_up_to_the_next_space() {
    let line = "INFO first_chunk_ms=873 graph first chunk";
    assert_eq!(field(line, "first_chunk_ms="), Some("873"));
    assert_eq!(field(line, "missing="), None);
}

/// A path with a space in it, to the end of the line, whichever of the two
/// places the git was found in.
#[test]
fn the_git_a_run_started_is_kept_as_the_app_says_it() {
    let mut found = Reading::default();
    absorb(
        r"INFO platitude_gg::hub::life: git from PATH program=C:\Program Files\Git\cmd\git.exe",
        &mut found,
    );
    assert_eq!(
        found.git.as_deref(),
        Some(r"PATH program=C:\Program Files\Git\cmd\git.exe")
    );
    let mut found = Reading::default();
    absorb(
        r#"INFO platitude_gg::hub::life: git from settings program="/opt/git" version="2.55.0""#,
        &mut found,
    );
    assert_eq!(
        found.git.as_deref(),
        Some(r#"settings program="/opt/git" version="2.55.0""#)
    );
}

#[test]
fn the_bench_line_gives_its_fps() {
    let mut found = Reading::default();
    absorb("INFO report: scroll_bench fps=178.3 rows=2000", &mut found);
    assert_eq!(found.fps, Some(178.3));
}

#[test]
fn the_largest_heap_is_the_breakdown_that_is_kept() {
    let mut found = Reading::default();
    absorb("mem report rust_live=100 models=a", &mut found);
    absorb("mem report rust_live=900 models=b", &mut found);
    absorb("mem report rust_live=300 models=c", &mut found);
    assert_eq!(found.breakdown_live, 900);
    assert!(found.breakdown.is_some_and(|l| l.contains("models=b")));
}

#[test]
fn watchdog_is_the_outer_ceiling_and_quit_is_rejected() {
    let parsed = parse(&["--watchdog-ms".into(), "9000".into(), "--no-open".into()])
        .expect("watchdog should parse");
    assert_eq!(parsed.watchdog_ms, 9000);
    assert!(
        parse(&["--quit-ms".into(), "2500".into(), "--no-open".into()]).is_err(),
        "the correctness clock is `perf_done`"
    );
}

/// Set on the field because `parse` refuses the flag off Windows.
#[test]
fn an_attribution_that_was_asked_for_is_required() {
    let mut opts = parse(&["--no-open".into()]).expect("bare window options should parse");
    opts.attribute = true;
    let mut reading = Reading {
        peak_working_set: 1,
        peak_private: 1,
        perf_done: true,
        ..Reading::default()
    };
    missing(&reading, &opts).expect_err("the attribution is mandatory once asked");
    reading.attribution = Some(crate::perf::attribution::Attribution::default());
    missing(&reading, &opts).expect("a reading with its attribution in it");
    opts.harness = false;
    let shipped = missing(
        &Reading {
            attribution: None,
            ..reading.clone()
        },
        &opts,
    )
    .expect_err("the shipped build is asked the same");
    assert!(shipped.contains("attribution.txt"), "{shipped}");
}

#[test]
fn perf_done_is_absorbed_and_required() {
    let mut found = Reading::default();
    absorb("INFO perf_done", &mut found);
    assert!(found.perf_done);
    let opts = parse(&["--no-open".into()]).expect("bare window options should parse");
    let err = missing(&Reading::default(), &opts).expect_err("done is mandatory");
    assert!(err.contains("perf_done"));
}

fn options(args: &[&str]) -> Options {
    parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>()).expect("valid scenario")
}

fn unselected_reading() -> Reading {
    let mut reading = Reading {
        peak_working_set: 100,
        peak_private: 100,
        startup_ms: Some(10),
        first_chunk_ms: Some(5),
        total_ms: Some(8),
        ..Reading::default()
    };
    for line in [
        "perf_selection mode=none oid=none",
        "perf_complete selection=none details=false diff=false graph=true scrolled=false",
        "perf_done",
    ] {
        absorb(line, &mut reading);
    }
    reading
}

#[test]
fn none_rejects_the_old_implicit_head_selection() {
    let opts = options(&["--repo", ".", "--no-select", "--no-scroll"]);
    let mut reading = unselected_reading();
    assert!(missing(&reading, &opts).is_ok());
    absorb("details request round trip elapsed_ms=50", &mut reading);
    missing(&reading, &opts).expect_err("HEAD stays unread");
}

#[test]
fn a_hidden_or_stationary_graph_cannot_produce_a_valid_scroll_reading() {
    let opts = options(&["--repo", ".", "--no-select"]);
    for evidence in [
        "visible=false moved=100 frame_count=60",
        "visible=true moved=0 frame_count=60",
        "visible=true moved=100 frame_count=0",
    ] {
        let mut reading = unselected_reading();
        absorb(
            "perf_complete selection=none details=false diff=false graph=true scrolled=true",
            &mut reading,
        );
        absorb(&format!("scroll_bench fps=60 {evidence}"), &mut reading);
        absorb("perf_scroll_frame visible=true row=42", &mut reading);
        assert!(missing(&reading, &opts).is_err(), "{evidence}");
    }
}

#[test]
fn scroll_completion_requires_a_rendered_row_after_the_animation() {
    let opts = options(&["--repo", ".", "--no-select"]);
    let mut reading = unselected_reading();
    absorb(
        "perf_complete selection=none details=false diff=false graph=true scrolled=true",
        &mut reading,
    );
    absorb(
        "scroll_bench fps=60 visible=true moved=100 frame_count=60",
        &mut reading,
    );
    assert!(missing(&reading, &opts).is_err());
    absorb("perf_scroll_frame visible=true row=-1", &mut reading);
    assert!(missing(&reading, &opts).is_err());
    absorb("perf_scroll_frame visible=true row=42", &mut reading);
    assert!(missing(&reading, &opts).is_ok());
}

#[test]
fn done_without_process_memory_is_never_a_measurement() {
    let opts = options(&["--no-open"]);
    let mut reading = Reading {
        perf_done: true,
        ..Reading::default()
    };
    missing(&reading, &opts).expect_err("zero counters");
    reading.peak_working_set = 100;
    reading.peak_private = 100;
    assert!(missing(&reading, &opts).is_ok());
}

#[test]
fn data_arrival_does_not_stand_in_for_a_rendered_response() {
    let opts = options(&["--repo", ".", "--no-scroll", "--no-diff"]);
    let mut reading = unselected_reading();
    absorb("perf_selection mode=first oid=abc", &mut reading);
    absorb("details request round trip elapsed_ms=50", &mut reading);
    absorb(
        "perf_complete selection=first details=true diff=false graph=true scrolled=false",
        &mut reading,
    );
    missing(&reading, &opts).expect_err("frame is missing");
    absorb("perf_details_frame elapsed_ms=75", &mut reading);
    assert!(missing(&reading, &opts).is_ok());
}

#[test]
fn a_diff_is_two_numbers_and_a_run_holding_one_of_them_is_not_a_measurement() {
    let opts = options(&["--repo", ".", "--no-scroll"]);
    let mut reading = unselected_reading();
    for line in [
        "perf_selection mode=first oid=abc",
        "details request round trip elapsed_ms=50",
        "perf_details_frame elapsed_ms=75",
        "perf_complete selection=first details=true diff=true graph=false scrolled=false",
    ] {
        absorb(line, &mut reading);
    }
    absorb("perf_diff_frame elapsed_ms=110", &mut reading);
    missing(&reading, &opts).expect_err("the read behind the frame is missing");
    absorb("diff request round trip elapsed_ms=60", &mut reading);
    assert!(missing(&reading, &opts).is_ok());
    assert_eq!(reading.diff_ms, vec![60]);
}

/// A later pass over the same window is another walk.
#[test]
fn the_opening_walk_keeps_its_own_numbers() {
    let mut found = Reading::default();
    for line in [
        "INFO graph first chunk first_chunk_ms=64",
        "INFO graph stream finished total=2000 elapsed_ms=234 truncated=true",
        "INFO graph first chunk first_chunk_ms=0",
        "INFO graph replaced in place total=2000 elapsed_ms=12 truncated=true",
    ] {
        absorb(line, &mut found);
    }
    assert_eq!(
        (found.first_chunk_ms, found.total_ms),
        (Some(64), Some(234))
    );
}

/// A build that says none is read as it was built.
#[test]
fn a_build_that_says_its_method_owes_what_the_method_promises() {
    let opts = options(&["--repo", ".", "--no-scroll"]);
    let mut reading = unselected_reading();
    for line in [
        "perf_selection mode=first oid=abc",
        "details request round trip elapsed_ms=50",
        "perf_details_frame elapsed_ms=75",
        "diff request round trip elapsed_ms=60",
        "perf_diff_frame elapsed_ms=110",
        "perf_complete selection=first details=true diff=true graph=false scrolled=false",
    ] {
        absorb(line, &mut reading);
    }
    assert!(missing(&reading, &opts).is_ok());
    absorb(
        "INFO bench: perf_method frames=synced start=idle",
        &mut reading,
    );
    assert!(reading.frames_synced() && reading.starts_idle());
    let owed = missing(&reading, &opts).expect_err("the method's own lines are missing");
    for gap in [
        "perf_details_feedback",
        "perf_diff_feedback",
        "perf_first_idle",
    ] {
        assert!(owed.contains(gap), "{owed}");
    }
    absorb("perf_details_feedback elapsed_ms=9", &mut reading);
    absorb("perf_diff_feedback elapsed_ms=8", &mut reading);
    reading.idle_ms = Some(2_300);
    assert!(missing(&reading, &opts).is_ok());
    assert_eq!(reading.details_feedback_ms, vec![9.0]);
    let chained = options(&["--repo", ".", "--no-scroll", "--back-to-back"]);
    missing(&reading, &chained).expect_err("a run that started idle");
}

/// One feedback frame for each completion, and before it: a run whose two
/// sides do not line up is owed the method's promise, out either way.
#[test]
fn a_feedback_frame_and_its_completion_are_read_in_step() {
    let opts = options(&["--repo", ".", "--no-scroll"]);
    let timed = || {
        let mut reading = unselected_reading();
        for line in [
            "perf_selection mode=first oid=abc",
            "details request round trip elapsed_ms=50",
            "perf_details_feedback elapsed_ms=9",
            "perf_details_frame elapsed_ms=75",
            "diff request round trip elapsed_ms=60",
            "perf_diff_feedback elapsed_ms=8",
            "perf_diff_frame elapsed_ms=110",
            "perf_complete selection=first details=true diff=true graph=false scrolled=false",
            "INFO bench: perf_method frames=synced start=idle",
        ] {
            absorb(line, &mut reading);
        }
        reading.idle_ms = Some(2_300);
        reading
    };
    assert!(missing(&timed(), &opts).is_ok());
    // The answer came first.
    let mut after = timed();
    after.details_feedback_ms = vec![90.0];
    missing(&after, &opts).expect_err("a feedback frame after the answer");
    // A second operation was answered, with no feedback said for it: read
    // in pairs, its answer would be weighed against the first's feedback.
    let mut unpaired = timed();
    unpaired.diff_frame_ms.push(120.0);
    missing(&unpaired, &opts).expect_err("a completion with no feedback of its own");
}

#[test]
fn contradictory_or_empty_scenarios_are_rejected() {
    for args in [
        vec!["--no-open", "--runs", "0"],
        vec!["--repo", ".", "--no-select", "--file", "a.txt"],
        vec!["--repo", ".", "--no-diff", "--file", "a.txt"],
        vec!["--repo", ".", "--selection", "random"],
        vec!["--repo", ".", "--select-oid", "abbreviated"],
    ] {
        assert!(
            parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>()).is_err(),
            "{args:?}"
        );
    }
}

#[test]
fn an_empty_repository_requires_a_frame_but_has_no_first_chunk() {
    let opts = options(&["--repo", ".", "--no-select", "--no-scroll"]);
    let mut reading = unselected_reading();
    reading.first_chunk_ms = None;
    absorb(
        "perf_complete selection=none details=false diff=false graph=true scrolled=false rows=0",
        &mut reading,
    );
    assert!(missing(&reading, &opts).is_ok());
    reading.startup_ms = None;
    assert!(missing(&reading, &opts).is_err());
}

#[test]
fn requesting_a_frame_trace_rejects_a_partially_preserved_series() {
    let opts = options(&["--repo", ".", "--no-select", "--trace-frames"]);
    let mut reading = unselected_reading();
    absorb(
        "perf_complete selection=none details=false diff=false graph=true scrolled=true",
        &mut reading,
    );
    absorb(
        "scroll_bench fps=60 visible=true moved=100 frame_count=2",
        &mut reading,
    );
    absorb("perf_scroll_frame visible=true row=42", &mut reading);
    absorb(
        "perf_frame index=0 clock_ms=1000 interval_ms=16",
        &mut reading,
    );
    missing(&reading, &opts).expect_err("one frame is missing");
    absorb(
        "perf_frame index=1 clock_ms=1016 interval_ms=16",
        &mut reading,
    );
    assert!(missing(&reading, &opts).is_ok());
}

/// A shipped build says no `perf_*` line at all.
#[test]
fn a_shipped_run_owes_the_two_lines_a_build_without_the_harness_can_say() {
    let opts = options(&["--repo", ".", "--shipped"]);
    let bare = Reading {
        peak_working_set: 100,
        peak_private: 100,
        ..Reading::default()
    };
    let complaint = missing(&bare, &opts).expect_err("a run that said nothing");
    assert!(complaint.contains("graph stream finished"), "{complaint}");
    assert!(complaint.contains("first_chunk_ms"), "{complaint}");

    let whole = Reading {
        graph_ms: Some(1_100),
        first_chunk_ms: Some(180),
        ..bare.clone()
    };
    assert!(missing(&whole, &opts).is_ok());

    // No harness evidence is owed; the memory still is.
    let no_memory = Reading {
        peak_working_set: 0,
        ..whole
    };
    missing(&no_memory, &opts).expect_err("a weight is the one thing it is measured for");
}
#[test]
fn every_scroll_has_a_fresh_deadline_even_when_the_parent_misses_the_gap() {
    let scroll = super::Scroll::default();
    scroll.begin();
    assert!(scroll.running());
    let first = scroll.generation();
    scroll
        .ended
        .store(true, std::sync::atomic::Ordering::Relaxed);
    scroll.begin();
    assert!(scroll.running());
    assert_eq!(scroll.generation(), first + 1);
}

/// What the wait is told, in order, while the app says `lines` to a run
/// that drives the harness or to a `--shipped` one.
fn told(lines: &[&str], harness: bool) -> Vec<bool> {
    heard(lines, harness).0
}

/// The same, with the reading those lines came to.
fn heard(lines: &[&str], harness: bool) -> (Vec<bool>, Reading) {
    let yard = crate::yard::Yard::new("perf-told");
    let log = std::fs::File::create(yard.join("app.log")).expect("the run's log");
    let said = std::io::Cursor::new(lines.join("\n").into_bytes());
    // waits(measured): the run's clock, which each line is stamped with in the
    // log — nothing here reads it
    let started = Instant::now();
    let (told, _scroll, reader) = read_app(Some(said), started, log, harness);
    let reading = reader.join().expect("the reader to finish");
    (told.iter().collect(), reading)
}

/// The app's first line, as it writes it, from a build without the harness
/// and from one with it. The window comes up and the graph streams either
/// way; a `--shipped` run asks for the first of the two.
#[test]
fn a_build_without_the_harness_ends_the_run_that_drives_one() {
    let build_tree = |harness: bool| {
        format!(
            "2026-10-05T00:13:24.294891Z  INFO platitude_gg: build tree tree=\"a\" tag=\"v0.0.0\" \
             release=false harness={harness} commit=\"df976d24\""
        )
    };
    let loaded = "2026-10-05T00:13:24.888380Z  INFO platitude_gg: window loaded";
    let streamed = "INFO platitude_gg: graph stream finished elapsed_ms=8";

    let driven = told(&[&build_tree(false), loaded], true);
    assert_eq!(driven.first(), Some(&false), "{driven:?}");
    assert!(told(&[&build_tree(true), loaded, streamed], true).is_empty());
    assert_eq!(told(&[&build_tree(false), loaded, streamed], false), [true]);
}

/// Qt's word that no window is coming ends the run where it is said, in
/// either build: the app ends itself behind it, with nothing measured.
#[test]
fn qml_that_would_not_load_ends_the_run() {
    let refused = [
        "QQmlApplicationEngine failed to load component",
        "qrc:/qt/qml/platitude/ui/Main.qml:3:1: module \"platitude.auto\" is not installed",
    ];
    for harness in [true, false] {
        let (said, reading) = heard(&refused, harness);
        assert_eq!(said.first(), Some(&false), "harness={harness}: {said:?}");
        assert!(reading.decided.is_some(), "harness={harness}");
    }
}
