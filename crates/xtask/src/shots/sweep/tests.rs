//! `sweep`'s own tests, in a file of their own (structure.md §分割).

use super::{
    Duration, GRACE, Run, Scope, Whose, collect_orphans, collectable, collectable_frames,
    pictures_named_in, read_run, referenced_pictures, replaced, take,
};
use std::collections::BTreeSet;

fn run(seat: &str, label: &str, at: u128) -> Run {
    Run {
        label: label.to_string(),
        verb: String::new(),
        seat: seat.to_string(),
        at,
        side_by_side: false,
        compares: false,
        shots: Vec::new(),
    }
}

/// The board is shared: the narrow answer is the default, and the whole
/// board has to be asked for.
#[test]
fn a_prune_reaches_only_the_seats_it_was_given() {
    let mine = Scope::seats(vec!["c".to_string()]);
    assert!(mine.wants(&run("c", "x", 1)));
    assert!(!mine.wants(&run("a", "x", 1)));
    assert!(!mine.wants(&run("main", "x", 1)));
    let two = Scope::seats(vec!["c".to_string(), "d".to_string()]);
    assert!(two.wants(&run("d", "x", 1)));
    assert!(!two.wants(&run("e", "x", 1)));
    // No seat, no run: the second lock behind the command line's.
    assert!(!Scope::seats(Vec::new()).wants(&run("c", "x", 1)));
    let every = Scope {
        whose: Whose::Everything,
        label: None,
    };
    assert!(every.wants(&run("a", "x", 1)));
    assert!(every.wants(&run("main", "x", 1)));
}

#[test]
fn a_named_label_narrows_the_sweep_to_itself() {
    let scope = Scope {
        whose: Whose::Seats(vec!["a".to_string()]),
        label: Some("header mock 0".to_string()),
    };
    assert!(scope.wants(&run("a", "header mock 0", 1)));
    assert!(!scope.wants(&run("a", "header mock 2", 1)));
    assert!(!scope.wants(&run("b", "header mock 0", 1)));
}

/// Seat and label are the whole key — not the session that took it.
#[test]
fn a_retake_replaces_the_same_view_and_nothing_else() {
    let fresh = run("a", "graph-head", 200);
    assert!(replaced(&run("a", "graph-head", 100), &fresh));
    assert!(
        !replaced(&run("a", "graph-head — linux", 100), &fresh),
        "the other side of Done is another picture"
    );
    assert!(
        !replaced(&run("b", "graph-head", 100), &fresh),
        "another tree's picture says nothing about this one"
    );
    assert!(
        !replaced(&run("a", "graph-head", 300), &fresh),
        "a run taken later is not one this replaces"
    );
}

#[test]
fn only_an_old_picture_nothing_points_at_is_collected() {
    let referenced: BTreeSet<String> = ["img/kept.png".to_string()].into_iter().collect();
    let old = GRACE + Duration::from_secs(1);
    assert!(collectable("stray.png", &referenced, old));
    assert!(!collectable("kept.png", &referenced, old));
    assert!(
        !collectable("stray.png", &referenced, Duration::from_secs(1)),
        "a picture written a moment ago may be a run still writing"
    );
}

/// A run file that no longer parses still speaks for its pictures.
#[test]
fn a_reference_is_read_out_of_any_line_that_names_one() {
    let whole = "label\tx\nseat\ta\nat\t1\nshot\timg/a.png\tapp.png\t1\t1\n";
    assert_eq!(pictures_named_in(whole), vec!["img/a.png".to_string()]);
    // No label, no time: `parse_run` refuses this one.
    let broken = "shot\timg/b.png\tapp.png\t1\t1\nshot\timg/c.png\toverlay.png\t1\t1\n";
    assert_eq!(
        pictures_named_in(broken),
        vec!["img/b.png".to_string(), "img/c.png".to_string()]
    );
    assert!(pictures_named_in("label\tno pictures here\n").is_empty());
    let moving = "shot\timg/m.png\tnow.png\t1\t1\nframe\timg/m-frames/0000.png\t40\n";
    assert_eq!(
        pictures_named_in(moving),
        vec!["img/m.png".to_string(), "img/m-frames/0000.png".to_string()]
    );
}

/// A directory of frames is kept while any run names a file in it.
#[test]
fn only_an_old_directory_of_frames_nothing_points_into_is_collected() {
    let referenced: BTreeSet<String> = ["img/kept-frames/0000.png".to_string()]
        .into_iter()
        .collect();
    let old = GRACE + Duration::from_secs(1);
    assert!(collectable_frames("stray-frames", &referenced, old));
    assert!(!collectable_frames("kept-frames", &referenced, old));
    // A name that only starts like the kept one is another directory.
    assert!(collectable_frames("kept", &referenced, old));
    assert!(!collectable_frames(
        "stray-frames",
        &referenced,
        Duration::from_secs(1)
    ));
}

/// What a rebuild collects, once old: a picture and a directory of frames
/// no run names. A directory a run names a frame in stays.
#[test]
fn an_old_directory_of_frames_no_run_points_into_is_collected() {
    let board = crate::yard::Yard::new("sweep-collect-frames");
    for file in [
        "img/kept-frames/0000.png",
        "img/stray-frames/0000.png",
        "img/stray.png",
        "img/kept.png",
    ] {
        let path = board.join(file);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("its directory");
        std::fs::write(path, b"png").expect("a picture");
    }
    std::fs::create_dir_all(board.join("runs")).expect("the runs");
    std::fs::write(
        board.join("runs/1-a-k.tsv"),
        "label\tk\nseat\ta\nat\t1\nshot\timg/kept.png\tnow.png\t1\t1\n\
         frame\timg/kept-frames/0000.png\t40\n",
    )
    .expect("a run file");
    // waits(measured): a date handed to the files under test, awaited by nothing
    let old = std::time::SystemTime::now() - GRACE - Duration::from_secs(60);
    for path in [
        "img/kept-frames",
        "img/stray-frames",
        "img/stray.png",
        "img/kept.png",
    ] {
        dated(&board.join(path), old);
    }
    assert_eq!(collect_orphans(&board), 2);
    assert!(board.join("img/kept-frames/0000.png").exists());
    assert!(board.join("img/kept.png").exists());
    assert!(!board.join("img/stray-frames").exists());
    assert!(!board.join("img/stray.png").exists());
}

/// `path`, a file or a directory, dated `at`.
fn dated(path: &std::path::Path, at: std::time::SystemTime) {
    let mut open = std::fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // A directory opens only with FILE_FLAG_BACKUP_SEMANTICS.
        open.write(true).custom_flags(0x0200_0000);
    }
    #[cfg(not(windows))]
    open.read(true);
    open.open(path)
        .and_then(|handle| handle.set_modified(at))
        .expect("its date");
}

/// A run that moves goes with its frames and the directory they stood in.
#[test]
fn a_run_that_moves_goes_with_its_frames() {
    let board = crate::yard::Yard::new("sweep-take-frames");
    let (runs, frames) = (board.join("runs"), board.join("img/m-frames"));
    for dir in [&runs, &frames] {
        std::fs::create_dir_all(dir).expect("the board's directories");
    }
    for file in [
        "img/m.png",
        "img/m-frames/0000.png",
        "img/m-frames/0001.png",
    ] {
        std::fs::write(board.join(file), b"png").expect("a picture");
    }
    let path = runs.join("1-a-m.tsv");
    std::fs::write(
        &path,
        "label\tm\nseat\ta\nat\t1\nshot\timg/m.png\tnow.png\t1\t1\n\
         frame\timg/m-frames/0000.png\t40\nframe\timg/m-frames/0001.png\t60\n",
    )
    .expect("a run file");
    let run = read_run(&path).expect("a whole run");
    assert_eq!(run.shots[0].frames.len(), 2);
    take(&board, &run, &path).expect("taken");
    assert!(!board.join("img/m.png").exists());
    assert!(!frames.exists(), "the frames and their directory went");
}

/// A picture that will not go stops the sweep where it stands, and what
/// it leaves is pictures nothing names — never a run naming one already
/// gone.
#[test]
fn a_sweep_stopped_by_a_picture_leaves_no_run_naming_what_went() {
    let board = crate::yard::Yard::new("sweep-take");
    let (runs, img) = (board.join("runs"), board.join("img"));
    for dir in [&runs, &img] {
        std::fs::create_dir_all(dir).expect("the board's directories");
    }
    std::fs::write(img.join("gone.png"), b"png").expect("a picture that deletes");
    // A directory with something in it: `remove_file` refuses it on
    // every OS.
    let stuck = img.join("stuck.png");
    std::fs::create_dir_all(&stuck).expect("a picture that will not delete");
    std::fs::write(stuck.join("inside"), b"x").expect("something in it");
    let path = runs.join("1-a-x.tsv");
    std::fs::write(
        &path,
        "label\tx\nseat\ta\nat\t1\n\
         shot\timg/gone.png\tapp.png\t1\t1\nshot\timg/stuck.png\tapp.png\t1\t1\n",
    )
    .expect("a run file");
    let run = read_run(&path).expect("a whole run");
    assert!(
        take(&board, &run, &path).is_err(),
        "a picture that will not go is said"
    );
    assert!(
        !path.exists(),
        "the run file went before its pictures, so none of them is named while gone"
    );
}

/// `collect_orphans` runs on every rebuild, including the first.
#[test]
fn a_board_without_runs_references_nothing() {
    assert!(referenced_pictures(std::path::Path::new("no/such/runs")).is_empty());
}
