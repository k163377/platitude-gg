//! What a run leaves behind: the stamps a green step and a green commit
//! earn, when they are reused and when they are not, and the one gate a
//! tree holds while it runs.

use crate::support::{ALWAYS, Ran, Sandbox, XTASK, output_past_a_busy_image, set, without_always};
use crate::wait::{Budget, LOOK_AGAIN, Wait};

#[test]
fn a_copied_reader_reuses_the_graph_despite_its_new_timestamp() {
    let sb = Sandbox::new("graph-reader-copy");
    sb.gate_ok(&sb.repo, &["--dry-run"]);
    let copy = sb
        .root
        .join(format!("reader{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(XTASK, &copy).expect("copy the same reader");
    let stamp = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    std::fs::File::options()
        .write(true)
        .open(&copy)
        .expect("reader copy")
        .set_times(std::fs::FileTimes::new().set_modified(stamp))
        .expect("different timestamp");
    let run = || {
        let mut command = std::process::Command::new(&copy);
        command.args(["gate", "--dry-run", "--dir"]).arg(&sb.seat);
        sb.env(&mut command);
        let out = output_past_a_busy_image(&mut command, || {}).expect("run the copied reader");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{text}");
        text
    };
    let reused = run();
    assert!(
        reused.contains(" (kept)"),
        "same bytes in another tree: {reused}"
    );

    // Bytes past the loaded image leave a PE / ELF runnable.
    {
        use std::io::Write;
        let mut file =
            open_past_another_holder(std::fs::OpenOptions::new().append(true), &copy, || {})
                .expect("reader copy");
        file.write_all(b"graph-cache-reader-probe")
            .expect("change the reader bytes");
        file.set_times(std::fs::FileTimes::new().set_modified(stamp))
            .expect("keep its timestamp");
    }
    let changed = run();
    assert!(!changed.contains(" (kept)"), "changed bytes: {changed}");
    {
        use std::io::{Seek, SeekFrom, Write};
        let mut file =
            open_past_another_holder(std::fs::OpenOptions::new().write(true), &copy, || {})
                .expect("reader copy");
        let replacement = b"Graph-cache-reader-probe";
        file.seek(SeekFrom::End(-(replacement.len() as i64)))
            .expect("same-sized trailing bytes");
        file.write_all(replacement)
            .expect("change bytes without changing length");
        file.set_times(std::fs::FileTimes::new().set_modified(stamp))
            .expect("keep timestamp again");
    }
    let same_metadata = run();
    assert!(
        !same_metadata.contains(" (kept)"),
        "same length and time, different bytes: {same_metadata}"
    );
    assert!(run().contains(" (kept)"));
}

/// What refuses the copy above after a run comes too rarely to catch, so
/// a handle that does not share writing stands in for it here.
#[test]
#[cfg(windows)]
fn a_copy_held_without_shared_writing_is_opened_for_writing_once_the_handle_goes() {
    use std::os::windows::fs::OpenOptionsExt;

    // Only for the temp root: nothing here gates.
    let sb = Sandbox::new("held-copy");
    let copy = sb
        .root
        .join(format!("reader{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(XTASK, &copy).expect("copy the reader");
    // `FILE_SHARE_READ` alone: readers may open the copy beside it, writers
    // may not.
    let holder = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&copy)
        .expect("hold the copy without sharing writing");
    let mut append = std::fs::OpenOptions::new();
    append.append(true);
    let refused = append
        .open(&copy)
        .expect_err("a writer while the copy is held");
    assert_eq!(refused.raw_os_error(), Some(SHARING_VIOLATION));

    open_past_another_holder(&append, &copy, move || drop(holder))
        .expect("open the copy once the handle goes");
}

/// `ERROR_SHARING_VIOLATION`: Windows refusing an open that something
/// holding the file does not share — another handle's share mode, or a
/// mapped image asked for `write`. `EPIPE`'s number elsewhere.
const SHARING_VIOLATION: i32 = 32;

/// Opens `path` as `options` ask, retrying while Windows answers with a
/// sharing violation.
///
/// After a run of the copied reader, its next open for writing has been
/// refused so (32, `ErrorKind::Uncategorized`) — the append after the run
/// and the write open of `a_copied_reader_reuses_the_graph_despite_its_new_timestamp`,
/// only under the whole suite (gate, `cargo test -p xtask`), never
/// reproduced alone. The holder is not identified: the suite's opens share
/// writing (std's default) and the sandbox paths are its own, so it is
/// something outside. A running image refuses a `write` open only, never an
/// `append`: a 32 on an append is another handle, not the image. Every
/// open of such a copy for writing comes through here.
/// Every attempt is the real open; the retries run under the suite's
/// budget, and a file still held at the end reaches the caller as a
/// failure. POSIX has no share modes, so elsewhere the first answer is
/// the answer.
fn open_past_another_holder(
    options: &std::fs::OpenOptions,
    path: &std::path::Path,
    on_held: impl FnOnce(),
) -> std::io::Result<std::fs::File> {
    let mut wait = Wait::new(path.display().to_string(), Budget::SUITE, LOOK_AGAIN);
    let mut on_held = Some(on_held);
    loop {
        let answer = options.open(path);
        let held = match &answer {
            Err(error) if cfg!(windows) && error.raw_os_error() == Some(SHARING_VIOLATION) => {
                error.to_string()
            }
            _ => return answer,
        };
        if let Some(notify) = on_held.take() {
            notify();
        }
        wait.saw(held);
        if let Err(expired) = wait.look_again("its other holder to let go") {
            return Err(std::io::Error::other(expired.to_string()));
        }
    }
}

#[test]
fn a_changed_tree_invalidates_the_graph_and_cache_io_failures_are_reported() {
    let sb = Sandbox::new("graph-verdicts");
    let first = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(!first.contains(" (kept)"), "{first}");
    let again = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(again.contains(" (kept)"), "{again}");
    sb.write_refs(&sb.seat, 12);
    sb.commit_all(&sb.seat, "test: change graph input", &[]);
    let changed = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(!changed.contains(" (kept)"), "{changed}");

    let blocked = Sandbox::new("graph-cache-io");
    blocked.write(
        &blocked.repo,
        ".git/pgg-gate/graphs",
        "a file, not a directory\n",
    );
    let text = blocked.gate_ok(&blocked.seat, &["--dry-run"]);
    assert!(text.contains("not saved"), "{text}");
    assert!(!text.contains(" (kept)"), "{text}");
}

#[test]
fn a_truncated_graph_is_rebuilt_and_hidden_untracked_files_prevent_reuse() {
    let sb = Sandbox::new("graph-reuse");
    sb.gate_ok(&sb.seat, &["--dry-run"]);
    let warm = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(warm.contains(" (kept)"), "{warm}");
    let shelf = sb.repo.join(".git/pgg-gate/graphs");
    let cached: Vec<_> = std::fs::read_dir(&shelf)
        .expect("graph shelf")
        .map(|entry| entry.expect("entry").path())
        .collect();
    assert_eq!(cached.len(), 1);
    let text = std::fs::read_to_string(&cached[0]).expect("cached graph");
    let first_edge = text.find("\nD\t").expect("graph edges");
    std::fs::write(&cached[0], &text[..first_edge + 1]).expect("truncate at record boundary");
    let rebuilt = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(!rebuilt.contains(" (kept)"), "{rebuilt}");
    let again = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(again.contains(" (kept)"), "{again}");
    sb.git_ok(&sb.seat, &["config", "status.showUntrackedFiles", "no"]);
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/Untracked.qml",
        "Item {}\n",
    );
    let dirty = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(!dirty.contains(" (kept)"), "{dirty}");
}

#[test]
fn a_step_is_asked_again_only_when_what_it_reads_changed() {
    let sb = Sandbox::new("cache");
    sb.write(&sb.seat, "crates/platitude-core/src/stash.rs", "pub fn stash() { let _ = 3; }\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn t() { stash() }\n}\n");
    sb.commit_all(&sb.seat, "feat(core): three", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let first = without_always(&sb.ran());
    assert!(
        first.contains("test platitude-core 1") && first.contains("test platitude-app 1"),
        "{first:?}"
    );

    let text = sb.gate_ok(&sb.seat, &[]);
    assert!(text.contains("cached test platitude-core 1"), "{text}");
    assert_eq!(
        sb.ran(),
        set(&ALWAYS),
        "a second run of one commit runs nothing twice"
    );

    // The diff now holds both modules: the core step (two filters) is new;
    // the app's unit tests read stash, which did not move; the verbs and
    // the shipped build read the whole core, which did.
    sb.write_refs(&sb.seat, 4);
    sb.commit_all(&sb.seat, "feat(core): four", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let second = without_always(&sb.ran());
    assert!(second.contains("test platitude-core 2"), "{second:?}");
    assert!(
        !second.contains("test platitude-app 1"),
        "the app reads stash, not refs: {second:?}"
    );
    assert!(
        second.contains("shipped") && second.contains("verify stash --preset basic"),
        "{second:?}"
    );
}

#[test]
fn markdown_beside_code_does_not_invalidate_passed_steps() {
    let sb = Sandbox::new("markdown-cache");
    sb.write_refs(&sb.seat, 4);
    sb.commit_all(&sb.seat, "feat(core): four", &[]);
    sb.gate_ok(&sb.seat, &[]);
    assert!(!without_always(&sb.ran()).is_empty());
    for content in [Some("# First\n"), Some("# Second\n"), None] {
        let path = "crates/platitude-core/src/README.md";
        if let Some(content) = content {
            sb.write(&sb.seat, path, content);
        } else {
            std::fs::remove_file(sb.seat.join(path)).expect("delete markdown");
        }
        sb.commit_all(&sb.seat, "docs: change beside code", &[]);
        sb.gate_ok(&sb.seat, &[]);
        assert_eq!(sb.ran(), set(&ALWAYS), "markdown invalidated a passed step");
    }
}

#[test]
fn a_host_only_run_stamps_half_and_the_both_sides_run_reuses_it() {
    let sb = Sandbox::new("host-only");
    sb.write_refs(&sb.seat, 5);
    sb.commit_all(&sb.seat, "feat(core): five", &[]);
    sb.gate_ok(&sb.seat, &["--host-only"]);
    let daily = sb.ran();
    assert!(
        daily.contains("test platitude-core 1") && !daily.contains("test platitude-core 1 linux"),
        "{daily:?}"
    );
    let refused = sb.git(&sb.repo, &["merge", "--ff-only", "worktree-a"], &[]);
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("host-only")),
        "{refused:?}"
    );
    sb.gate_ok(&sb.seat, &[]);
    let rest = without_always(&sb.ran());
    assert!(
        rest.contains("test platitude-core 1 linux") && !rest.contains("test platitude-core 1"),
        "{rest:?}"
    );
    sb.git_ok(&sb.repo, &["merge", "--ff-only", "worktree-a"]);
}

/// `--keep-going` runs past the red, so the other side's passed steps
/// keep their stamps.
#[test]
fn a_red_step_leaves_main_where_it_was() {
    let sb = Sandbox::new("red");
    sb.write_refs(&sb.seat, 7);
    sb.commit_all(&sb.seat, "feat(core): seven", &[]);
    let (ok, text) = sb.gate(
        &sb.seat,
        &["--keep-going"],
        &[("PGGDEV_GATE_FAKE_FAIL", "test platitude-core 1")],
    );
    assert!(!ok, "{text}");
    let merge = sb.git(&sb.repo, &["merge", "--ff-only", "worktree-a"], &[]);
    assert!(merge.is_err(), "a red gate stamped nothing: {merge:?}");
    let _ = sb.ran();
    sb.gate_ok(&sb.seat, &[]);
    let again = without_always(&sb.ran());
    assert!(again.contains("test platitude-core 1"), "{again:?}");
    assert!(
        !again.contains("test platitude-core 1 linux"),
        "the linux side was green and stays so: {again:?}"
    );
}

/// A step reads the working tree, and its key names what the commit held:
/// one that passed over a file edited meanwhile (`PGGDEV_GATE_FAKE_EDIT`)
/// has passed something else, so it is red and the commit's own text is
/// still owed.
#[test]
fn a_step_whose_input_is_edited_under_it_is_red_and_owed_again() {
    let sb = Sandbox::new("edited-input");
    sb.write_refs(&sb.seat, 61);
    sb.commit_all(&sb.seat, "feat(core): sixty-one", &[]);
    let edited = "crates/platitude-core/src/refs.rs";
    let (ok, text) = sb.gate(
        &sb.seat,
        &[],
        &[(
            "PGGDEV_GATE_FAKE_EDIT",
            &format!("test platitude-core 1={edited}"),
        )],
    );
    assert!(
        !ok,
        "a green over an edited file stood for the commit:\n{text}"
    );
    let ledger = sb.ledger(&sb.seat);
    assert!(
        ledger
            .iter()
            .any(|(_, id, outcome)| id == "test platitude-core 1" && outcome == "FAIL"),
        "{ledger:?}"
    );
    let _ = sb.ran();

    sb.git_ok(&sb.seat, &["checkout", "--", edited]);
    sb.gate_ok(&sb.seat, &[]);
    let owed = without_always(&sb.ran());
    assert!(owed.contains("test platitude-core 1"), "{owed:?}");
}

/// The always-steps have no key to be held to, and a key leaves Markdown
/// out, so an edit neither sees is the commit stamp's to refuse: it names
/// the tree whole. The steps' greens stand, so the next run owes nothing
/// but the always-steps.
#[test]
fn a_commit_is_not_stamped_once_the_tree_is_no_longer_its_own() {
    let sb = Sandbox::new("edited-tree");
    sb.write_refs(&sb.seat, 62);
    sb.commit_all(&sb.seat, "feat(core): sixty-two", &[]);
    let edited = "written-meanwhile.md";
    let (ok, text) = sb.gate(
        &sb.seat,
        &[],
        &[(
            "PGGDEV_GATE_FAKE_EDIT",
            &format!("test platitude-core 1={edited}"),
        )],
    );
    assert!(!ok, "{text}");
    assert!(text.contains(edited), "the file is named: {text}");
    let merge = sb.git(&sb.repo, &["merge", "--ff-only", "worktree-a"], &[]);
    assert!(merge.is_err(), "the commit was stamped: {merge:?}");
    let _ = sb.ran();

    std::fs::remove_file(sb.seat.join(edited)).expect("the file written meanwhile");
    sb.gate_ok(&sb.seat, &[]);
    assert_eq!(sb.ran(), set(&ALWAYS), "a step that passed was owed again");
    sb.git_ok(&sb.repo, &["merge", "--ff-only", "worktree-a"]);
}

/// A step's key is held to the tree only as that step is stamped, so an
/// input edited after it is the commit stamp's to refuse. The stamp
/// already written is of the commit's own text: the edit, committed, owes
/// again the steps that read it and no other.
#[test]
fn an_input_edited_once_its_step_is_stamped_is_refused_at_the_commits() {
    let sb = Sandbox::new("edited-after");
    let edited = "crates/xtask/src/seats.rs";
    let suite = ["test xtask 1", "test xtask 1 linux"];
    let verb = "verify stash --preset basic";
    let seats = std::fs::read_to_string(sb.seat.join(edited)).expect("the tool's module");
    sb.write(&sb.seat, edited, &format!("{seats}// read again\n"));
    sb.write_pane(&sb.seat, 6);
    sb.commit_all(&sb.seat, "feat: a pane, and a module of the tool's", &[]);
    let (ok, text) = sb.gate(
        &sb.seat,
        &["--keep-going"],
        &[("PGGDEV_GATE_FAKE_FAIL", verb)],
    );
    assert!(!ok, "{text}");
    sb.ran().holds(&suite);

    let (ok, text) = sb.gate(
        &sb.seat,
        &[],
        &[("PGGDEV_GATE_FAKE_EDIT", &format!("{verb}={edited}"))],
    );
    assert!(!ok && text.contains(edited), "{text}");
    assert_eq!(without_always(&sb.ran()), set(&[verb]));
    let merge = sb.git(&sb.repo, &["merge", "--ff-only", "worktree-a"], &[]);
    assert!(merge.is_err(), "the commit was stamped: {merge:?}");

    sb.commit_all(&sb.seat, "chore(xtask): what was edited meanwhile", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = sb.ran();
    ran.holds(&suite);
    ran.lacks(&[verb]);
}

/// The verbs of a side share nothing but the release the first one
/// builds, so under `--keep-going` a red one stops none of the others.
#[test]
fn a_red_verb_stops_no_other_verb_and_the_rerun_owes_it_alone() {
    let sb = Sandbox::new("red-verb");
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nstash --preset basic\t-\n\
         stash-menu --preset basic\t-\n\
         stash-open --preset basic\t-\n",
    );
    sb.write_pane(&sb.seat, 2);
    sb.commit_all(&sb.seat, "feat(app-ui): pane", &[]);
    let red = "verify stash-open --preset basic";
    let (ok, text) = sb.gate(
        &sb.seat,
        &["--jobs", "2", "--keep-going"],
        &[("PGGDEV_GATE_FAKE_FAIL", red)],
    );
    assert!(!ok, "{text}");
    let ran = sb.ran();
    ran.holds(&[
        "verify stash --preset basic",
        "verify stash-menu --preset basic",
        red,
        "verify-linux stash --preset basic",
    ]);
    sb.gate_ok(&sb.seat, &["--jobs", "2"]);
    let again = without_always(&sb.ran());
    assert_eq!(again, set(&[red]));
}

/// A verb stamped by another tree while this one queued built nothing
/// here; read as a build, the verbs after it would judge whatever release
/// lies in this tree — stale or absent. Nothing outside can land in that
/// window, so the runner's switch stands in (`PGGDEV_GATE_FAKE_STAMP`).
#[test]
fn a_verb_stamped_while_it_queued_does_not_earn_the_block_its_no_build() {
    let sb = Sandbox::new("stamped-while-queued");
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nstash --preset basic\t-\n\
         stash-menu --preset basic\t-\n\
         stash-open --preset basic\t-\n",
    );
    sb.write_pane(&sb.seat, 3);
    sb.commit_all(&sb.seat, "feat(app-ui): pane", &[]);
    // The host's first verb in plan order: the one that would build the
    // release for the rest.
    let first = "verify stash --preset basic";
    let (ok, text) = sb.gate(
        &sb.seat,
        &["--jobs", "2"],
        &[("PGGDEV_GATE_FAKE_STAMP", first)],
    );
    assert!(ok, "{text}");
    let ledger = sb.ledger(&sb.seat);
    assert!(
        ledger
            .iter()
            .any(|(_, id, outcome)| id == first && outcome == "cached-late"),
        "the window was never entered: {ledger:?}"
    );
    let told = sb.told_not_to_build();
    assert!(
        !told.contains("verify stash-menu --preset basic"),
        "the verb after the stamped one was told to reuse a release nothing built here: {told:?}"
    );
    assert!(
        told.contains("verify stash-open --preset basic"),
        "the block never reached a verb that could reuse the build: {told:?}"
    );
}

/// The container's records check reuses the release its verbs built:
/// `bare`, which builds no app and stands between them in the plan, does
/// not cut the block (`gate::sides::against_the_build`).
#[test]
fn the_containers_records_check_reuses_the_build_with_bare_in_the_plan() {
    let sb = Sandbox::new("records-linux-reuse");
    sb.write_pane(&sb.seat, 4);
    sb.commit_all(&sb.seat, "feat(app-ui): pane", &[]);
    sb.gate_ok(&sb.seat, &["--whole"]);
    sb.ran().holds(&[
        "verify-linux stash --preset basic",
        "records-check-linux",
        "bare",
    ]);
    let told = sb.told_not_to_build();
    assert!(
        told.contains("records-check-linux"),
        "the container's records check built the release again: {told:?}"
    );
    assert!(
        !told.contains("verify-linux stash --preset basic"),
        "nothing built the container's release: {told:?}"
    );
}

#[test]
fn a_pseudo_run_off_main_is_reused_after_the_rebase() {
    let sb = Sandbox::new("pseudo");
    sb.write(&sb.repo, "internal-docs/notes.md", "# notes\n\nmoved\n");
    sb.commit_all(&sb.repo, "docs: main moved", &[("PGGDEV_GATE_SKIP", "1")]);
    sb.write_refs(&sb.seat, 9);
    let tip = sb.commit_all(&sb.seat, "feat(core): nine", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let pseudo = without_always(&sb.ran());
    assert!(pseudo.contains("test platitude-core 1"), "{pseudo:?}");
    let update = sb.git(&sb.seat, &["update-ref", "refs/heads/main", &tip], &[]);
    assert!(
        update.as_ref().is_err_and(|e| e.contains("off main")),
        "{update:?}"
    );

    let (ok, text) = sb.land("worktree-a");
    assert!(ok, "{text}");
    assert_ne!(sb.head(&sb.seat), tip, "the rebase rewrote the commit");
    assert_eq!(sb.ran(), set(&ALWAYS), "the rebase owed nothing new");
    assert_eq!(sb.main_sha(), sb.head(&sb.seat));
}

#[test]
fn a_rebase_that_touches_a_step_s_inputs_reruns_that_step_only() {
    let sb = Sandbox::new("rebase-inputs");
    sb.write(&sb.repo, "crates/platitude-core/src/stash.rs", "pub fn stash() { let _ = 10; }\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn t() { stash() }\n}\n");
    sb.commit_all(
        &sb.repo,
        "feat(core): main moved",
        &[("PGGDEV_GATE_SKIP", "1")],
    );
    sb.write_refs(&sb.seat, 11);
    sb.commit_all(&sb.seat, "feat(core): eleven", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let _ = sb.ran();
    let (ok, text) = sb.land("worktree-a");
    assert!(ok, "{text}");
    let again = without_always(&sb.ran());
    // The refs step reads refs.rs and, in the it binary, refs_integration
    // and support: none moved. clippy reads the whole crate, which did.
    assert!(
        !again.contains("test platitude-core 1"),
        "refs' inputs did not move: {again:?}"
    );
    assert!(
        again.contains("clippy platitude-core"),
        "the crate as a whole moved: {again:?}"
    );
}

#[test]
fn a_second_gate_in_the_same_tree_is_refused_while_the_first_holds_it() {
    let sb = Sandbox::new("one-gate");
    sb.write_refs(&sb.seat, 17);
    sb.commit_all(&sb.seat, "feat(core): seventeen", &[]);
    let target = sb.seat.join("target");
    std::fs::create_dir_all(&target).expect("the seat's target");
    std::fs::write(
        target.join("gate-running"),
        "pid 424242\nsince 0\nwhat gate --whole\n",
    )
    .expect("the first gate's note");
    let held = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(target.join("gate-running.lock"))
        .expect("the first gate's lock");
    held.try_lock()
        .expect("held from here, as the first gate holds it");

    let (ok, text) = sb.gate(&sb.seat, &[], &[]);
    assert!(!ok, "a second gate ran beside the first:\n{text}");
    assert!(text.contains("424242"), "{text}");
    assert!(sb.ran().is_empty(), "the refused gate ran a step");
    let (ok, text) = sb.gate(&sb.seat, &["--dry-run"], &[]);
    assert!(
        ok,
        "a dry run holds nothing and is held by nothing:\n{text}"
    );

    held.unlock().expect("let the first gate's lock go");
    drop(held);
    sb.gate_ok(&sb.seat, &[]);
    assert!(
        !target.join("gate-running").exists(),
        "the note comes down with the gate that wrote it"
    );
}

/// Why every lock here is released by unlocking and not by closing
/// (rules-refs/core.md「lock は unlock で離す」): a closed lock stays with
/// any child holding the description, and the next gate is refused.
/// Linux only: that inheritance is what `flock(2)` promises there.
#[test]
#[cfg(target_os = "linux")]
fn a_lock_frees_the_tree_when_unlocked_and_not_when_merely_closed() {
    use std::process::{Command, Stdio};

    let sb = Sandbox::new("carried");
    sb.write_refs(&sb.seat, 18);
    sb.commit_all(&sb.seat, "feat(core): eighteen", &[]);
    let target = sb.seat.join("target");
    std::fs::create_dir_all(&target).expect("the seat's target");
    let note = target.join("gate-running");
    let lock = target.join("gate-running.lock");
    let first_gate = || {
        std::fs::write(&note, "pid 424242\nsince 0\nwhat gate --whole\n")
            .expect("the first gate's note");
        let held = std::fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock)
            .expect("the first gate's lock");
        held.try_lock().expect("held from here");
        held
    };
    // Holding the description as stdin, the child stands in for a
    // neighbour's forked child before its `execve`.
    let carry = |held: &std::fs::File| {
        Command::new("sleep")
            .arg("60")
            .stdin(Stdio::from(
                held.try_clone()
                    .expect("a second handle on the description"),
            ))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("a child handed the lock's description")
    };

    // The closed half goes last: after it a neighbour's forked child may
    // still hold the lock, so nothing here may take it again.
    let held = first_gate();
    let mut unlocking = carry(&held);
    held.unlock().expect("let the first gate's lock go");
    drop(held);
    sb.gate_ok(&sb.seat, &[]);
    assert!(
        unlocking.try_wait().expect("ask after the child").is_none(),
        "the child let the description go before the tree was asked for"
    );
    unlocking.kill().expect("the child that carried it");
    unlocking.wait().expect("the child that carried it");
    assert!(
        !note.exists(),
        "the note comes down with the gate that wrote it"
    );

    let held = first_gate();
    let mut closing = carry(&held);
    drop(held);
    let (ok, text) = sb.gate(&sb.seat, &[], &[]);
    assert!(
        !ok && text.contains("424242"),
        "a lock let go of by closing it was not carried by the child:\n{text}"
    );
    closing.kill().expect("the child that carried it");
    closing.wait().expect("the child that carried it");
}

/// The gate itself writes nothing of the tree (its steps are faked here),
/// and the table of lines is no step's input, so a row moved runs nothing
/// a stamp answers for.
#[test]
fn a_gate_writes_nothing_of_the_tree_and_a_moved_row_owes_no_step_again() {
    let sb = Sandbox::new("writes-nothing");
    sb.write_pane(&sb.seat, 3);
    sb.commit_all(&sb.seat, "feat(app-ui): pane", &[]);
    sb.gate_ok(&sb.seat, &[]);
    assert_eq!(
        sb.git_ok(&sb.seat, &["status", "--porcelain"]),
        "",
        "the tree stands as it was committed"
    );
    let _ = sb.ran();
    sb.git_ok(&sb.repo, &["merge", "--ff-only", "worktree-a"]);
    // A row moved by hand: the next gate reads the new table and owes
    // nothing again — the row's step reads the tree, not the table, and
    // the table is the plan's own input, not a file no step knows.
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "# lines\n*\t-\nstash --preset basic\tStashPane\n",
    );
    sb.commit_all(&sb.seat, "chore(xtask): a row", &[]);
    let text = sb.gate_ok(&sb.seat, &[]);
    assert!(
        !text.contains("verify stash") && !text.contains("\n  crates/xtask/verb-lines.txt\n"),
        "{text}"
    );
    assert_eq!(
        sb.ran(),
        set(&ALWAYS),
        "the table is no step's input, so a row moved owes nothing new"
    );
    // A row added is a line no stamp answers for: it runs, and alone.
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "# lines\n*\t-\nstash --preset basic\tStashPane\nstash-open --preset basic\t-\n",
    );
    sb.commit_all(&sb.seat, "chore(xtask): another row", &[]);
    let text = sb.gate_ok(&sb.seat, &[]);
    assert!(!text.contains("verify stash --preset basic"), "{text}");
    let ran = sb.ran();
    assert!(
        ran.contains("verify stash-open --preset basic")
            && !ran.contains("verify stash --preset basic"),
        "{ran:?}"
    );
}

/// A host-only stamp over a both-sides one would send the landing back through
/// a container side that already passed.
#[test]
fn a_daily_run_keeps_a_both_sides_stamp_it_finds() {
    let sb = Sandbox::new("keep-both");
    sb.write_refs(&sb.seat, 18);
    sb.commit_all(&sb.seat, "feat(core): eighteen", &[]);
    sb.gate_ok(&sb.seat, &[]);
    sb.gate_ok(&sb.seat, &["--host-only"]);
    sb.git_ok(&sb.repo, &["merge", "--ff-only", "worktree-a"]);
}

/// The steps that build and run the app key on the two product
/// directories whole, test targets included — which is what catches a
/// file the product opens by a path no source scan can follow (here
/// spelled across two files). Pins the absence of a narrower key
/// (why: `plan::steps::binary_steps`, at `binary_inputs`).
#[test]
fn a_file_the_product_opens_is_owed_though_no_scan_could_find_it() {
    let sb = Sandbox::new("path-across-two-files");
    // The steps are faked, so nothing checks that the reader opens this
    // file: both are built from the same pieces so they cannot drift.
    let package = "crates/platitude-app";
    let [root, under, name] = ["tests", "qml", "Probe.qml"];
    let read = format!("{package}/{root}/{under}/{name}");
    // A product change, so the steps below are selected at all; their key
    // is what is under test.
    sb.write_pane(&sb.seat, 7);
    sb.write(
        &sb.seat,
        &format!("{package}/src/paths.rs"),
        &format!("pub const TEST_ROOT: &str = \"{root}\";\n"),
    );
    sb.write(
        &sb.seat,
        &format!("{package}/src/probe.rs"),
        &format!(
            "use crate::paths::TEST_ROOT;\npub fn read() -> String {{\n    let p = \
             std::path::Path::new(env!(\"CARGO_MANIFEST_DIR\"))\n        \
             .join(TEST_ROOT)\n        .join(\"{under}\")\n        .join(\"{name}\");\n    \
             std::fs::read_to_string(p).unwrap()\n}}\n"
        ),
    );
    sb.write(
        &sb.seat,
        &format!("{package}/src/main.rs"),
        "mod models;\nmod paths;\nmod probe;\nfn main() {}\n",
    );
    sb.write(&sb.seat, &read, "Item {}\n");
    sb.commit_all(&sb.seat, "feat(app): a reader of a file under tests", &[]);
    sb.gate_ok(&sb.seat, &[]);
    // Green first, so the second run is about a stamp.
    let built = ["shipped", "bare", "verify stash --preset basic"];
    let first = without_always(&sb.ran());
    first.holds(&built);

    sb.write(&sb.seat, &read, "Item {\n    property int x: 1\n}\n");
    sb.commit_all(&sb.seat, "test(app-ui): the file it opens", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let again = without_always(&sb.ran());
    for id in built {
        assert!(
            again.contains(id),
            "{id} kept a stamp over a file the product opens: {again:?}"
        );
    }
}

/// A suite of the tool's own shoots the runner, and the runner reads the
/// product tree and the hook. The suite lays out its own product, so a
/// product change leaves its green standing; a change to the runner's
/// code, or to the hook it reads off the real tree, does not.
#[test]
fn a_tool_suites_green_stands_across_a_product_change_and_falls_with_what_it_reads() {
    let sb = Sandbox::new("suite-key");
    sb.write(
        &sb.seat,
        "crates/xtask/src/main.rs",
        "mod qmltest;\nmod seats;\nfn main() { seats::seat(); }\n",
    );
    let reads = |n: u32| {
        format!(
            "pub fn seat() -> [&'static str; 2] {{ let _ = {n}; [\"crates/platitude-app/src/ui\", \
             \".githooks/reference-transaction\"] }}\n"
        )
    };
    sb.write(&sb.seat, "crates/xtask/src/seats.rs", &reads(0));
    sb.write(
        &sb.seat,
        "crates/xtask/tests/probe.rs",
        "const XTASK: &str = env!(\"CARGO_BIN_EXE_xtask\");\n#[test]\nfn shoots() { assert!(!XTASK.is_empty()); }\n",
    );
    let base = sb.commit_all(&sb.seat, "test: a suite of the tool's own", &[]);
    let suite = ["test probe (all)", "test probe (all) linux"];

    sb.write(&sb.seat, "crates/xtask/src/seats.rs", &reads(1));
    sb.commit_all(&sb.seat, "feat(xtask): seats", &[]);
    sb.gate_ok(&sb.seat, &["--main", &base]);
    let ran = sb.ran();
    ran.holds(&suite);

    // The product moved under the branch: the suite's green stands.
    sb.write_pane(&sb.seat, 5);
    sb.commit_all(&sb.seat, "feat(app-ui): pane", &[]);
    let text = sb.gate_ok(&sb.seat, &["--main", &base]);
    let ran = sb.ran();
    for spared in suite {
        assert!(
            !ran.contains(spared),
            "{spared} ran again for a product change; ran: {ran:?}\n{text}"
        );
    }
    for standing in [
        "cached [host ] test probe (all)",
        "cached [linux] test probe (all) linux",
    ] {
        assert!(
            text.contains(standing),
            "{standing} not in the plan:\n{text}"
        );
    }
    assert!(ran.contains("verify stash --preset basic"), "{ran:?}");

    // The hook the runner reads off the real tree moved: it runs again.
    let hook = sb.seat.join(".githooks").join("reference-transaction");
    let script = std::fs::read_to_string(&hook).expect("the hook");
    std::fs::write(&hook, format!("{script}# probe\n")).expect("the hook");
    sb.commit_all(&sb.seat, "chore: the hook", &[]);
    sb.gate_ok(&sb.seat, &["--main", &base]);
    let ran = sb.ran();
    ran.holds(&suite);

    // And so does the runner's own code.
    sb.write(&sb.seat, "crates/xtask/src/seats.rs", &reads(2));
    sb.commit_all(&sb.seat, "feat(xtask): seats again", &[]);
    sb.gate_ok(&sb.seat, &["--main", &base]);
    let ran = sb.ran();
    ran.holds(&suite);
}

/// What each build step owes again for a change that no graph of the
/// sources sees but every build reads.
const EVERY_BUILD: [&str; 11] = [
    "test platitude-core (all)",
    "test platitude-app (all)",
    "test xtask (all)",
    "test it (all)",
    "clippy platitude-core",
    "clippy platitude-app",
    "clippy xtask",
    "shipped",
    "verify stash --preset basic",
    "bare",
    "deny",
];

/// A crate patched in from `vendor/` is built into what depends on it:
/// its source and its headers ask every build again, selected and keyed
/// alike — a selection alone would meet the earlier run's stamps. Its notes
/// ask nothing.
#[test]
fn a_patched_in_crate_s_code_asks_every_build_again_and_its_notes_do_not() {
    let sb = Sandbox::new("vendor-key");
    let patched = "vendor/patched";
    sb.write(
        &sb.seat,
        &format!("{patched}/src/lib.rs"),
        "pub fn f() {}\n",
    );
    sb.write(&sb.seat, &format!("{patched}/include/f.h"), "void f();\n");
    sb.write(&sb.seat, &format!("{patched}/NOTES.md"), "# patched\n");
    sb.commit_all(&sb.seat, "build(deps): a patched crate", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let first = without_always(&sb.ran());
    first.holds(&EVERY_BUILD);

    for (file, text) in [
        ("src/lib.rs", "pub fn f() { let _ = 1; }\n"),
        ("include/f.h", "void f(int);\n"),
    ] {
        sb.write(&sb.seat, &format!("{patched}/{file}"), text);
        sb.commit_all(&sb.seat, "fix(deps): the patched crate", &[]);
        sb.gate_ok(&sb.seat, &[]);
        let again = without_always(&sb.ran());
        for id in EVERY_BUILD {
            assert!(
                again.contains(id),
                "{id} kept its stamp over {file}: {again:?}"
            );
        }
    }

    sb.write(
        &sb.seat,
        &format!("{patched}/NOTES.md"),
        "# patched, said again\n",
    );
    sb.commit_all(&sb.seat, "docs: the patched crate's notes", &[]);
    sb.gate_ok(&sb.seat, &[]);
    assert_eq!(sb.ran(), set(&ALWAYS), "the notes asked a build again");
}

/// cargo's configuration is read by every build it configures — its `[env]`
/// reaches every C and C++ compile a build script runs — so a change to it
/// asks each build again, and not only the selection.
#[test]
fn a_cargo_config_change_asks_every_build_again() {
    let sb = Sandbox::new("cargo-config-key");
    let config = ".cargo/config.toml";
    sb.write(&sb.seat, config, "[env]\nCFLAGS = \"-DFIRST\"\n");
    sb.commit_all(&sb.seat, "build: a flag", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let first = without_always(&sb.ran());
    first.holds(&EVERY_BUILD);

    sb.write(&sb.seat, config, "[env]\nCFLAGS = \"-DSECOND\"\n");
    sb.commit_all(&sb.seat, "build: another flag", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let again = without_always(&sb.ran());
    for id in EVERY_BUILD {
        assert!(
            again.contains(id),
            "{id} kept its stamp over {config}: {again:?}"
        );
    }
}

/// Stamps included: a cached path that filed nothing would leave the
/// table short by exactly the verbs it never ran. The gate checks its
/// books against the plan, so such a path is a red run.
#[test]
fn a_run_that_ran_nothing_still_files_a_row_for_every_step() {
    let sb = Sandbox::new("ledger-cached");
    // A change the registered line answers for, so the verbs are in the
    // plan (`selection::a_core_change_owes_what_reads_it_and_nothing_beside_it`).
    sb.write(
        &sb.seat,
        "crates/platitude-core/src/stash.rs",
        "pub fn stash() { let _ = 41; }\n#[cfg(test)]\nmod tests {\n    use super::*;\n    \
         #[test]\n    fn t() { stash() }\n}\n",
    );
    sb.commit_all(&sb.seat, "feat(core): forty-one", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = sb.ran();
    assert!(
        ran.iter().any(|id| id.starts_with("verify ")),
        "the first run owes the registered line: {ran:?}"
    );

    sb.gate_ok(&sb.seat, &[]);
    assert!(
        without_always(&sb.ran()).is_empty(),
        "the second run of one commit runs nothing a stamp answers for"
    );
    let ledger = sb.ledger(&sb.seat);
    assert!(!ledger.is_empty(), "a ledger beside the record");
    let verbs: Vec<&(String, String, String)> = ledger
        .iter()
        .filter(|(_, id, _)| id.starts_with("verify"))
        .collect();
    assert!(verbs.len() >= 2, "the verb on both sides: {ledger:?}");
    for row in &verbs {
        assert_eq!(row.2, "cached", "{row:?}");
    }
    // The always-steps carry no stamp of their own.
    assert!(
        ledger
            .iter()
            .all(|(_, id, outcome)| outcome == "cached" || ALWAYS.contains(&id.as_str())),
        "a run that ran nothing has nothing else to say: {ledger:?}"
    );
}

/// A red stops its group; the steps behind it get a `not-run` row, so the
/// books stay whole and a skipped step is told apart from a lost one.
#[test]
fn a_red_leaves_the_steps_behind_it_named_rather_than_missing() {
    let sb = Sandbox::new("ledger-red");
    sb.write_refs(&sb.seat, 43);
    sb.commit_all(&sb.seat, "feat(core): forty-three", &[]);
    let (ok, text) = sb.gate(
        &sb.seat,
        &["--keep-going"],
        &[("PGGDEV_GATE_FAKE_FAIL", "test platitude-core 1")],
    );
    assert!(!ok, "{text}");
    let ledger = sb.ledger(&sb.seat);
    let plan = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(
        plan.contains(&format!("steps ({}):", ledger.len())),
        "every planned step has a row: {ledger:?}\n{plan}"
    );
    assert!(
        ledger
            .iter()
            .any(|(_, id, outcome)| id == "test platitude-core 1" && outcome == "FAIL"),
        "{ledger:?}"
    );
    assert!(
        ledger.iter().any(|(_, _, outcome)| outcome == "not-run"),
        "the steps the red stopped it short of: {ledger:?}"
    );
}
