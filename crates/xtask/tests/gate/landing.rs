//! `land`: the rebase, the gate and the fast-forward in order, the build
//! slot it steps out of, and the seats it refuses.

use std::process::Command;

use crate::support::{Sandbox, XTASK, output_past_a_busy_image, without_always};

#[test]
fn land_keeps_the_readers_identity_when_it_leaves_the_build_slot() {
    let sb = Sandbox::new("land-graph-reader");
    sb.write_refs(&sb.seat, 8);
    sb.commit_all(&sb.seat, "feat(core): eight", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let slot = sb.seat.join("target/debug");
    std::fs::create_dir_all(&slot).expect("build slot");
    let running = slot.join(format!("xtask{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(XTASK, &running).expect("the same reader in the build slot");
    let (ok, text) = sb.land_from(&running, "worktree-a");
    assert!(ok, "{text}");
    assert!(!running.exists(), "{text}");
    assert!(text.contains(" (kept)"), "{text}");
    assert_eq!(sb.main_sha(), sb.head(&sb.seat));
}

#[test]
fn land_rebases_then_gates_then_fast_forwards() {
    let sb = Sandbox::new("land");
    sb.write(&sb.repo, "internal-docs/notes.md", "# notes\n\nmoved\n");
    let moved = sb.commit_all(&sb.repo, "docs: main moved", &[("PGGDEV_GATE_SKIP", "1")]);
    sb.write_refs(&sb.seat, 8);
    let before = sb.commit_all(&sb.seat, "feat(core): eight", &[]);
    assert!(
        sb.git(
            &sb.repo,
            &["merge-base", "--is-ancestor", "main", "worktree-a"],
            &[]
        )
        .is_err()
    );

    let (ok, text) = sb.land("worktree-a");
    assert!(ok, "{text}");
    let records = std::fs::read_dir(sb.seat.join("target/land-runs"))
        .expect("landing records")
        .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 1);
    assert!(
        records[0].contains("PASS") && records[0].contains("queue "),
        "{records:?}"
    );
    let after = sb.head(&sb.seat);
    assert_ne!(after, before, "the rebase rewrote the commit");
    assert_eq!(sb.main_sha(), after, "main is the seat's tip");
    assert_eq!(
        sb.git_ok(&sb.seat, &["rev-parse", "HEAD~1"]),
        moved,
        "on top of what main had"
    );
    let ran = without_always(&sb.ran());
    assert!(ran.contains("test platitude-core 1"), "{ran:?}");
    assert!(
        sb.git_ok(&sb.repo, &["tag", "-l"]).is_empty(),
        "a landing that moves no version is tagged: {text}"
    );
    let (ok, text) = sb.land("worktree-a");
    assert!(ok, "{text}");
    assert_eq!(sb.main_sha(), after, "nothing was left to land");
}

/// A lock whose app is built with `qtbridge` at `version`.
fn lock_with_qtbridge(version: &str) -> String {
    format!(
        "version = 4\n\n[[package]]\nname = \"platitude-app\"\nversion = \"0.0.0\"\n\
         dependencies = [\n \"qtbridge\",\n]\n\n[[package]]\nname = \"qtbridge\"\n\
         version = \"{version}\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n"
    )
}

/// A landing that moves a version the shipped build is made from lands
/// between two tags, pushed where main goes: the last main on the old
/// versions, and the main the update and its follow-up arrived at. A
/// second update the same day counts on.
#[test]
fn a_version_move_lands_between_two_pushed_tags() {
    let sb = Sandbox::new("land-tags");
    sb.git_ok(&sb.root, &["init", "-q", "--bare", "origin.git"]);
    let origin = sb.root.join("origin.git");
    let url = origin.display().to_string().replace('\\', "/");
    sb.git_ok(&sb.repo, &["remote", "add", "origin", &url]);
    sb.git_ok(&sb.repo, &["config", "branch.main.remote", "origin"]);
    let tags_of = |dir: &std::path::Path| {
        sb.git_ok(dir, &["tag", "-l"])
            .lines()
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let at = |tag: &str| sb.git_ok(&sb.repo, &["rev-parse", &format!("{tag}^{{commit}}")]);
    let said = |tag: &str| sb.git_ok(&sb.repo, &["tag", "-l", "--format=%(contents)", tag]);
    let day = || {
        sb.git_ok(
            &sb.repo,
            &["log", "-1", "--format=%cd", "--date=short", "main"],
        )
    };

    let seed = sb.main_sha();
    sb.write(&sb.seat, "Cargo.lock", &lock_with_qtbridge("0.2.1"));
    sb.commit_all(&sb.seat, "chore: build with qtbridge", &[]);
    let (ok, text) = sb.land("worktree-a");
    assert!(ok, "{text}");
    let first = day();
    let [before, after] = [
        format!("deps/{first}/before"),
        format!("deps/{first}/after"),
    ];
    assert_eq!(at(&before), seed);
    assert_eq!(at(&after), sb.main_sha());
    assert!(
        said(&before).contains("\n+ qtbridge 0.2.1"),
        "{}",
        said(&before)
    );
    assert!(said(&after).contains(&before), "{}", said(&after));
    assert_eq!(tags_of(&origin), tags_of(&sb.repo));

    let old_main = sb.main_sha();
    sb.write(&sb.seat, "Cargo.lock", &lock_with_qtbridge("0.3.0"));
    sb.commit_all(&sb.seat, "chore: qtbridge 0.3", &[]);
    sb.write_refs(&sb.seat, 8);
    sb.commit_all(&sb.seat, "perf(core): after the update", &[]);
    let (ok, text) = sb.land("worktree-a");
    assert!(ok, "{text}");
    // Two landings a midnight apart are two days, and neither counts on.
    let second = day();
    let stem = if second == first {
        format!("deps/{second}-2")
    } else {
        format!("deps/{second}")
    };
    let [before, after] = [format!("{stem}/before"), format!("{stem}/after")];
    assert_eq!(at(&before), old_main);
    assert_eq!(at(&after), sb.main_sha());
    assert!(
        said(&after).contains("\nqtbridge 0.2.1 -> 0.3.0"),
        "{}",
        said(&after)
    );
    assert!(said(&after).contains(": 2 commit(s)"), "{}", said(&after));
    assert_eq!(tags_of(&origin).len(), 4);
    assert_eq!(tags_of(&origin), tags_of(&sb.repo));
}

/// Main has moved by the time the tags go out, so a push that fails
/// leaves the landing green, the tags here, and the command that
/// finishes the push said.
#[test]
fn an_unpushed_pair_stays_here_and_says_how_to_push_it() {
    let sb = Sandbox::new("land-tags-unpushed");
    let nowhere = sb.root.join("no-such-remote.git");
    let url = nowhere.display().to_string().replace('\\', "/");
    sb.git_ok(&sb.repo, &["remote", "add", "origin", &url]);
    sb.git_ok(&sb.repo, &["config", "branch.main.remote", "origin"]);
    sb.write(&sb.seat, "Cargo.lock", &lock_with_qtbridge("0.2.1"));
    sb.commit_all(&sb.seat, "chore: build with qtbridge", &[]);
    let (ok, text) = sb.land("worktree-a");
    assert!(ok, "{text}");
    assert_eq!(sb.main_sha(), sb.head(&sb.seat));
    let day = sb.git_ok(
        &sb.repo,
        &["log", "-1", "--format=%cd", "--date=short", "main"],
    );
    assert!(
        text.contains(&format!(
            "git push --atomic origin refs/tags/deps/{day}/before refs/tags/deps/{day}/after"
        )),
        "{text}"
    );
    assert_eq!(
        sb.git_ok(&sb.repo, &["tag", "-l"]),
        format!("deps/{day}/after\ndeps/{day}/before")
    );
}

/// The gate's steps rebuild the seat's task runner after the rebase, and
/// `land` is itself the binary in that slot. Windows cannot replace a
/// running image, so the slot is freed before the first step, and an
/// earlier landing's undeletable image is swept on the way past.
#[test]
fn land_steps_out_of_the_build_slot_the_gate_builds_into() {
    let sb = Sandbox::new("slot");
    // Main moves under the seat, so the rebase brings sources the task
    // runner in the slot no longer matches.
    sb.write(
        &sb.repo,
        "crates/xtask/src/qmltest/mod.rs",
        "pub fn run() { let _ = 15; }\n",
    );
    sb.commit_all(
        &sb.repo,
        "feat(xtask): main moved",
        &[("PGGDEV_GATE_SKIP", "1")],
    );
    sb.write_refs(&sb.seat, 16);
    sb.commit_all(&sb.seat, "feat(core): sixteen", &[]);

    // As cargo leaves it: the image in its unit's `out/`
    // (`build/xtask/<hash>/out/`), and the slot a hard link to it. A running
    // image is refused under either name, so freeing only the one started
    // from stops the gate's first `cargo build -p xtask` at the other.
    let slot = sb.seat.join("target").join("debug");
    let out = slot
        .join("build")
        .join("xtask")
        .join("a1b2c3d4e5f60718")
        .join("out");
    std::fs::create_dir_all(&out).expect("the unit");
    let suffix = std::env::consts::EXE_SUFFIX;
    let linked = out.join(format!("xtask{suffix}"));
    std::fs::copy(XTASK, &linked).expect("the runner cargo wrote");
    let running = slot.join(format!("xtask{suffix}"));
    std::fs::hard_link(&linked, &running).expect("the slot cargo links to it");
    let left_behind = slot.join(format!("xtask-inflight-424242{suffix}"));
    std::fs::write(&left_behind, b"an earlier landing's image").expect("what Windows leaves");
    // Images that are not the running one stay where cargo put them:
    // another unit's build of the runner, and the `--bin xtask` unit-test
    // harness in a unit of its own.
    let units = slot.join("build").join("xtask");
    let other_build = units
        .join("0f1e2d3c4b5a6978")
        .join("out")
        .join(format!("xtask{suffix}"));
    let harness = units
        .join("8899aabbccddeeff")
        .join("out")
        .join(format!("xtask-8899aabbccddeeff{suffix}"));
    for (image, bytes) in [
        (&other_build, &b"another build of the runner"[..]),
        (&harness, &b"the unit-test harness"[..]),
    ] {
        std::fs::create_dir_all(image.parent().expect("its out/")).expect("its unit");
        std::fs::write(image, bytes).expect("an image cargo wrote");
    }

    let (ok, text) = sb.land_from(&running, "worktree-a");
    assert!(ok, "{text}");
    assert!(
        !running.exists(),
        "the slot the gate's cargo has to write is still taken:\n{text}"
    );
    assert!(
        !linked.exists(),
        "the name in the unit's `out/` the slot was linked to is still the running image's, and \
         the link step of the gate's first build is refused there:\n{text}"
    );
    assert!(
        !left_behind.exists(),
        "an earlier landing's image was left in the slot's directory:\n{text}"
    );
    assert!(
        other_build.exists() && harness.exists(),
        "a unit's image that is not the running one was moved out of its `out/`:\n{text}"
    );
    assert_eq!(sb.main_sha(), sb.head(&sb.seat));
}

/// A gate still running in the seat (one that went to the background and
/// looked finished) starts the task runner from the slot by name and
/// reads the tree: the landing refuses before it steps out of the slot or
/// rebases, and lands once that gate is over.
#[test]
fn land_refuses_a_seat_its_gate_is_running_in_and_moves_nothing() {
    let sb = Sandbox::new("busy-seat");
    sb.write(
        &sb.repo,
        "crates/xtask/src/qmltest/mod.rs",
        "pub fn run() { let _ = 17; }\n",
    );
    sb.commit_all(
        &sb.repo,
        "feat(xtask): main moved",
        &[("PGGDEV_GATE_SKIP", "1")],
    );
    sb.write_refs(&sb.seat, 17);
    let tip = sb.commit_all(&sb.seat, "feat(core): seventeen", &[]);
    let before = sb.main_sha();
    let slot = sb.seat.join("target").join("debug");
    std::fs::create_dir_all(&slot).expect("the build slot");
    let running = slot.join(format!("xtask{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(XTASK, &running).expect("the runner cargo wrote");
    // The seat's gate, as `lanes::sole` holds it: the lock beside its note.
    let lock = std::fs::File::create(sb.seat.join("target").join("gate-running.lock"))
        .expect("the gate's lock file");
    lock.lock().expect("the seat's gate");

    let (ok, text) = sb.land_from(&running, "worktree-a");
    assert!(!ok, "{text}");
    assert!(running.exists(), "stepped out from under the gate:\n{text}");
    assert_eq!(sb.head(&sb.seat), tip, "rebased under the gate:\n{text}");
    assert_eq!(sb.main_sha(), before, "{text}");

    drop(lock);
    let (ok, text) = sb.land_from(&running, "worktree-a");
    assert!(ok, "{text}");
    assert_eq!(sb.main_sha(), sb.head(&sb.seat));
}

/// The landing holds the seat's gate from its turn on — through the step
/// out of the build slot and the rebase, up to its own gate — so a gate
/// shot in the seat in between is refused. Seen from inside the rebase:
/// its `pre-rebase` hook copies the seat's gate note, which only the
/// holder of the lock beside it writes, and which comes down before the
/// lock is let go (`lanes::sole`).
#[test]
fn a_landing_holds_the_seats_gate_from_its_turn_through_its_rebase() {
    let sb = Sandbox::new("held-from-turn");
    sb.write(&sb.repo, "internal-docs/notes.md", "# notes\n\nmoved\n");
    sb.commit_all(&sb.repo, "docs: main moved", &[("PGGDEV_GATE_SKIP", "1")]);
    sb.write_refs(&sb.seat, 9);
    sb.commit_all(&sb.seat, "feat(core): nine", &[]);
    let slashed = |path: &std::path::Path| path.display().to_string().replace('\\', "/");
    let note = slashed(&sb.seat.join("target").join("gate-running"));
    let saw = sb.root.join("pre-rebase-saw.txt");
    // Where the sandbox's `core.hooksPath` points (`gate install`).
    let hook = sb.repo.join(".git/pgg-gate/hooks/pre-rebase");
    std::fs::write(
        &hook,
        format!(
            "#!/bin/sh\ncat '{note}' > '{saw}' 2>/dev/null || echo 'no note' > '{saw}'\n",
            saw = slashed(&saw)
        ),
    )
    .expect("the rebase's probe");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755))
            .expect("the probe runnable");
    }

    let (ok, text) = sb.land("worktree-a");
    assert!(ok, "{text}");
    let seen = std::fs::read_to_string(&saw).expect("the rebase ran its hook");
    assert!(
        seen.contains("what land"),
        "the seat's gate was not held when the landing rebased: {seen}\n{text}"
    );
    assert_eq!(sb.main_sha(), sb.head(&sb.seat), "{text}");
}

/// A runner published by `fs::copy` can be held open by a neighbour's
/// fork, too briefly to catch, so it is held open here on purpose.
///
/// Linux only: POSIX says `execve` *may* refuse a file open for writing,
/// and Linux does.
#[test]
#[cfg(target_os = "linux")]
fn a_runner_held_open_for_writing_is_run_once_the_handle_goes() {
    // Only for the temp root: nothing here gates.
    let sb = Sandbox::new("busy");
    let slot = sb.root.join("slot");
    std::fs::create_dir_all(&slot).expect("the build slot");
    let running = slot.join("xtask");
    std::fs::copy(XTASK, &running).expect("the runner in the slot");

    // Opened as it is: the file stays the runner throughout.
    let handle = std::fs::OpenOptions::new()
        .write(true)
        .open(&running)
        .expect("hold the published runner open for writing");
    let refused = Command::new(&running)
        .output()
        .expect_err("a file open for writing is not executable on linux");
    assert_eq!(refused.kind(), std::io::ErrorKind::ExecutableFileBusy);

    let (busy, saw_busy) = std::sync::mpsc::channel();
    let runner = std::thread::spawn(move || {
        // No command: the runner prints its usage and touches nothing.
        let mut command = Command::new(&running);
        output_past_a_busy_image(&mut command, move || busy.send(()).expect("report ETXTBSY"))
    });
    saw_busy.recv().expect("the first execution was refused");
    drop(handle);
    let out = runner
        .join()
        .expect("the runner")
        .expect("run the published runner");
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("cargo xtask"),
        "the published file is not the runner: {out:?}"
    );
}

#[test]
fn land_refuses_a_dirty_seat_and_a_rebase_that_stops_is_walked_back() {
    let sb = Sandbox::new("refusals");
    sb.write_refs(&sb.seat, 12);
    let tip = sb.commit_all(&sb.seat, "feat(core): twelve", &[]);
    sb.write(
        &sb.seat,
        "crates/platitude-core/src/extra.rs",
        "// unsaved\n",
    );
    let (ok, text) = sb.land("worktree-a");
    assert!(!ok, "{text}");
    let failures = std::fs::read_dir(sb.seat.join("target/land-runs"))
        .expect("failed landing record")
        .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(failures.len(), 1);
    assert!(failures[0].contains("FAIL:") && failures[0].contains("uncommitted"));
    std::fs::remove_file(sb.seat.join("crates/platitude-core/src/extra.rs")).expect("clean");

    sb.write_refs(&sb.repo, 13);
    let main_before = sb.commit_all(
        &sb.repo,
        "feat(core): thirteen",
        &[("PGGDEV_GATE_SKIP", "1")],
    );
    let (ok, text) = sb.land("worktree-a");
    // The file the rebase stopped on: it had begun.
    assert!(!ok && text.contains("refs.rs"), "{text}");
    assert_eq!(sb.head(&sb.seat), tip, "the seat stands where it did");
    assert!(
        sb.git(
            &sb.seat,
            &["rev-parse", "--verify", "--quiet", "REBASE_HEAD"],
            &[]
        )
        .is_err(),
        "no rebase left in flight"
    );
    assert_eq!(sb.main_sha(), main_before);
}

/// git asks the hook about the ref with the primary's files already the
/// branch's: a fast-forward refused there leaves the checkout as main has
/// it, with what somebody left edited in it.
#[test]
fn a_refused_fast_forward_leaves_the_primary_as_main_has_it() {
    let sb = Sandbox::new("land-refused-forward");
    // A hook that lets no main move, which the landing installs from the
    // primary's own files: an edit there beside the landing's.
    sb.write(
        &sb.repo,
        ".githooks/reference-transaction",
        "#!/bin/sh\nwhile read -r _ _ ref; do\n  \
         [ \"$1 $ref\" != \"prepared refs/heads/main\" ] || exit 1\ndone\nexit 0\n",
    );
    sb.write(&sb.repo, "internal-docs/aside.md", "# aside\n");
    sb.git_ok(&sb.repo, &["add", "internal-docs/aside.md"]);
    // Past the landings' own directory, which the line of landings makes.
    let stands = || {
        sb.git_ok(
            &sb.repo,
            &["status", "--porcelain", "--", ".", ":!.permits"],
        )
    };
    let edits = stands();
    let main_before = sb.main_sha();

    sb.write_refs(&sb.seat, 14);
    sb.write(&sb.seat, "internal-docs/added.md", "# added\n");
    std::fs::remove_file(sb.seat.join("internal-docs/notes.md")).expect("a file given up");
    sb.commit_all(&sb.seat, "feat(core): fourteen", &[]);
    let (ok, text) = sb.land("worktree-a");
    assert!(!ok && text.contains("fast-forward"), "{text}");
    assert_eq!(sb.main_sha(), main_before);
    assert_eq!(stands(), edits, "{text}");
}

/// No run writes the table of lines, so a seat dirty with it is dirty
/// with somebody's edit, and refused like any other.
#[test]
fn land_refuses_a_seat_dirty_with_the_table_of_lines() {
    let sb = Sandbox::new("land-lines-dirty");
    sb.write_refs(&sb.seat, 22);
    let before = sb.commit_all(&sb.seat, "feat(core): twenty-two", &[]);
    let main_before = sb.main_sha();
    let lines = std::fs::read_to_string(sb.seat.join("crates/xtask/verb-lines.txt"))
        .expect("the table in the seat");
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        &format!("{lines}stash --preset extra\t-\n"),
    );
    let (ok, text) = sb.land("worktree-a");
    assert!(!ok && text.contains("verb-lines.txt"), "{text}");
    assert_eq!(sb.head(&sb.seat), before, "nothing was committed for it");
    assert_eq!(sb.main_sha(), main_before);
}

/// Whoever's claim was on the seat comes off (CLAUDE.md §ビルド・テスト):
/// a claim is never lifted for its process being gone, so a letter the
/// landing left claimed would be one nobody hands back.
#[test]
fn a_landed_seat_goes_back_to_the_roster() {
    let sb = Sandbox::new("claim");
    let seat = sb.seat.display().to_string().replace('\\', "/");
    let lock = |reason: &str| {
        sb.git_ok(&sb.repo, &["worktree", "lock", "--reason", reason, &seat]);
    };
    let locks = || sb.git_ok(&sb.repo, &["worktree", "list", "--porcelain"]);
    sb.write_refs(&sb.seat, 8);
    sb.commit_all(&sb.seat, "feat(core): eight", &[]);
    lock("claude-seat mine");

    let (ok, text) = sb.land_as("worktree-a", "mine");
    assert!(ok, "{text}");
    assert!(
        !locks().contains("locked"),
        "the seat the landing emptied stayed claimed"
    );

    lock("claude-seat mine pid 4242");
    sb.write_refs(&sb.seat, 16);
    sb.commit_all(&sb.seat, "feat(core): sixteen", &[]);
    let (ok, text) = sb.land_as("worktree-a", "somebody-else");
    assert!(ok, "{text}");
    assert!(
        !locks().contains("locked"),
        "the user had this branch landed, so the letter is theirs to hand out"
    );

    // A lock a person wrote is nobody's to lift.
    lock("parked by hand");
    sb.write_refs(&sb.seat, 32);
    sb.commit_all(&sb.seat, "feat(core): thirty-two", &[]);
    let (ok, text) = sb.land_as("worktree-a", "mine");
    assert!(ok, "{text}");
    assert!(
        locks().contains("locked parked by hand"),
        "a person's lock stays through a landing"
    );
}

#[test]
fn landing_an_already_merged_seat_releases_every_clean_claim() {
    let sb = Sandbox::new("land-again");
    let seat = sb.seat.display().to_string();
    let before = sb.main_sha();
    for (reason, dirty, released) in [
        ("claude-seat mine", false, true),
        ("claude-seat gone pid 2147483645", false, true),
        ("claude-seat theirs", false, true),
        ("claude-seat", false, true),
        ("parked by hand", false, false),
        ("claude-seat mine", true, false),
    ] {
        sb.git_ok(&sb.repo, &["worktree", "lock", "--reason", reason, &seat]);
        if dirty {
            sb.write_refs(&sb.seat, 64);
        }
        let (ok, text) = sb.land_as("worktree-a", "mine");
        assert!(ok, "{text}");
        let listing = sb.git_ok(&sb.repo, &["worktree", "list", "--porcelain"]);
        assert_eq!(!listing.contains("locked"), released, "{reason}: {text}");
        assert_eq!(sb.main_sha(), before);
        if !released {
            sb.git_ok(&sb.repo, &["worktree", "unlock", &seat]);
        }
    }
}

#[test]
fn codex_identity_releases_a_claim_without_a_claude_environment() {
    let sb = Sandbox::new("codex-claim");
    let seat = sb.seat.display().to_string();
    sb.git_ok(
        &sb.repo,
        &[
            "worktree",
            "lock",
            "--reason",
            "claude-seat codex-test",
            &seat,
        ],
    );
    let mut command = Command::new(XTASK);
    sb.env(&mut command);
    command
        .args(["land", "worktree-a", "--dir"])
        .arg(&sb.repo)
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("CLAUDE_PID")
        .env("CODEX_THREAD_ID", "codex-test");
    let output = output_past_a_busy_image(&mut command, || {}).expect("spawn xtask");
    assert!(output.status.success(), "{output:?}");
    let listing = sb.git_ok(&sb.repo, &["worktree", "list", "--porcelain"]);
    assert!(!listing.contains("locked"), "{listing}");
}

/// The user's latest message as the prompt hook records it
/// (`hook::permit`): asked for main, `at` seconds since the epoch.
fn ask(sb: &Sandbox, session: &str, at: u64) {
    let permits = sb.repo.join(".permits");
    std::fs::create_dir_all(&permits).expect("the permits' directory");
    std::fs::write(
        permits.join(format!("{session}.land")),
        format!("open\t{at}\t/land\n"),
    )
    .expect("the permit");
}

fn now() -> u64 {
    // waits(measured): when the fixtures say they were written, handed to the code under test
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock past the epoch")
        .as_secs()
}

/// What a seat put on the board after the user asked for main is UI the
/// user has not approved, and the landing would take it off unseen: it
/// stops before anything moves, and the next ask lands it (CLAUDE.md §Git
/// 運用).
#[test]
fn a_landing_waits_for_approval_of_pictures_put_up_after_the_ask() {
    let sb = Sandbox::new("land-approval");
    let seat = sb.roster_tree("b", "worktree-b");
    sb.write_refs(&seat, 21);
    let tip = sb.commit_all(&seat, "feat(core): twenty-one", &[]);
    let before = sb.main_sha();
    let asked = now() - 60;
    ask(&sb, "mine", asked);
    let shown = sb.put_up("b", "見せる前の絵", u128::from(asked - 60) * 1000);
    let unseen = sb.put_up("b", "行メニューの影", u128::from(asked + 30) * 1000);

    let (ok, text) = sb.land_as("worktree-b", "mine");
    assert!(!ok, "{text}");
    assert!(
        text.contains("「行メニューの影」") && !text.contains("見せる前の絵"),
        "only what went up after the ask waits: {text}"
    );
    assert_eq!(sb.main_sha(), before, "nothing moved: {text}");
    assert_eq!(sb.head(&seat), tip, "{text}");

    // A landing run by a person, with no session behind it, is theirs to
    // look at.
    let mut command = Command::new(XTASK);
    sb.env(&mut command);
    command
        .args(["land", "worktree-b", "--dir"])
        .arg(&sb.repo)
        .current_dir(&sb.repo)
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("CODEX_THREAD_ID")
        .env_remove("CLAUDE_PID");
    let output = output_past_a_busy_image(&mut command, || {}).expect("spawn xtask");
    assert!(output.status.success(), "{output:?}");
    assert_eq!(sb.main_sha(), tip, "{output:?}");
    assert!(
        !shown.exists() && !unseen.exists(),
        "the seat's pictures leave the board with the landing"
    );
}

/// The user looked and asked again: what went up before the new ask goes
/// with the landing.
#[test]
fn the_next_ask_lands_what_the_user_was_shown() {
    let sb = Sandbox::new("land-approved");
    let seat = sb.roster_tree("b", "worktree-b");
    sb.write_refs(&seat, 22);
    sb.commit_all(&seat, "feat(core): twenty-two", &[]);
    let shown = now() - 60;
    let run = sb.put_up("b", "行メニューの影", u128::from(shown) * 1000);
    ask(&sb, "mine", shown + 30);

    let (ok, text) = sb.land_as("worktree-b", "mine");
    assert!(ok, "{text}");
    assert_eq!(sb.main_sha(), sb.head(&seat));
    assert!(!run.exists(), "{text}");
}
