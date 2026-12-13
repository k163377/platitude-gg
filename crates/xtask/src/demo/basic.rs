//! The everyday presets: a repository with ordinary history, and the
//! small states around it.

use super::repo::DemoRepo;

/// Branches, a remote one commit behind, tags in both places, a stash,
/// and a dirty working tree — the state most verbs can act on.
pub(super) fn basic(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA repository for kicking tires.\n",
        "docs: start the readme",
    )?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.commit("src/lib.txt", "lib v1\n", "feat: add the library")?;
    repo.commit(
        "src/app.txt",
        "app v1\nwith settings\n",
        "feat: read settings",
    )?;
    repo.git(&["tag", "-a", "v0.1", "-m", "first cut"])?;
    repo.commit("docs/guide.md", "guide v1\n", "docs: add a guide")?;
    // Japanese on purpose: every shot of this preset exercises CJK
    // rendering, and 直 / 骨 show a Chinese-variant glyph at a glance.
    repo.commit(
        "docs/guide.md",
        "guide v1\n\n## 使い方\n直感的な操作の案内。骨組みだけ先に日本語で書く。\n",
        "docs: 利用案内の骨子を日本語で直す",
    )?;
    repo.commit("src/lib.txt", "lib v2\n", "fix: harden the library")?;

    repo.git(&["switch", "--create", "feature/topic-a"])?;
    repo.commit("src/topic.txt", "topic draft\n", "feat: draft the topic")?;
    repo.commit("src/topic.txt", "topic ready\n", "feat: finish the topic")?;
    repo.git(&["switch", "main"])?;

    repo.commit(
        "src/app.txt",
        "app v2\nwith settings\n",
        "feat: rework the app",
    )?;
    repo.git(&["tag", "v0.2"])?;

    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    repo.git(&["push", "origin", "feature/topic-a", "v0.1", "v0.2"])?;

    // A branch that exists only on the remote: push it, drop the local.
    repo.git(&["switch", "--create", "feature/remote-only", "main"])?;
    repo.commit("src/remote.txt", "remote work\n", "feat: work kept remote")?;
    repo.git(&["push", "origin", "feature/remote-only"])?;
    repo.git(&["switch", "main"])?;
    repo.git(&["branch", "-D", "feature/remote-only"])?;

    // Ahead of origin/main by one, so push has something to do.
    repo.commit("docs/guide.md", "guide v2\n", "docs: extend the guide")?;
    // A tag only this clone has.
    repo.git(&["tag", "v0.3-local"])?;

    repo.write("src/lib.txt", "lib v2\nstashed experiment\n")?;
    repo.git(&["stash", "push", "-m", "experiment on the library"])?;
    // Staged, unstaged, untracked. The unstaged edit replaces the first
    // line: the stage-line / discard-line hooks pick body line 0, and a
    // context line there would select nothing.
    repo.write("src/app.txt", "app v2\nwith settings\nstaged line\n")?;
    repo.git(&["add", "--", "src/app.txt"])?;
    repo.write("docs/guide.md", "guide v2, reworded\nunstaged line\n")?;
    repo.write("notes.txt", "untracked scratch\n")?;
    Ok(())
}

/// Every WIP bucket at once: staged, unstaged, staged+unstaged on one
/// file, a staged rename, and an untracked file.
pub(super) fn dirty(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("a.txt", "a v1\n", "feat: a")?;
    repo.commit("b.txt", "b v1\n", "feat: b")?;
    repo.commit("c.txt", "c v1\n", "feat: c")?;
    repo.commit(
        "renamed-from.txt",
        "moves around\n",
        "feat: file that moves",
    )?;

    repo.write("a.txt", "a v1\nstaged\n")?;
    repo.git(&["add", "--", "a.txt"])?;
    repo.write("b.txt", "b v1\nunstaged\n")?;
    repo.write("c.txt", "c v1\nstaged\n")?;
    repo.git(&["add", "--", "c.txt"])?;
    repo.write("c.txt", "c v1\nstaged\nand unstaged on top\n")?;
    repo.git(&["mv", "renamed-from.txt", "renamed-to.txt"])?;
    // Long enough that its all-additions diff reads as a file, and runs
    // several rows past the diff pane of a window on its floor — which holds
    // the log's floor too, open or not (`diff-step`). The floor is read off
    // the face each platform draws in, so the rows past it differ between
    // systems: one step must stop short of the bottom on every one, and
    // `diff-step-edge`'s 20 must reach it.
    repo.write(
        "untracked.txt",
        "Notes for the next release\n\
         \n\
         - decide what goes in the first tag\n\
         - write the install steps down\n\
         - check the licence headers\n\
         - measure the cold start once more\n\
         - pin the oldest git it runs on\n\
         - try the offline build on a clean machine\n\
         - list the shortcuts in one place\n\
         - ask for a second look at the icons\n\
         - read the settings file back after a crash\n\
         - time a fetch over a slow link\n\
         - see what the log says when git is missing\n\
         - sort the release notes by area\n\
         - note which settings need a restart\n\
         - check the window comes back where it was left\n\
         - run the tests once on each system\n\
         - write down what changed in the menus\n\
         - keep the screenshots for the store page\n\
         - look at the memory after a long session\n\
         \n\
         Nothing here is recorded yet.\n",
    )?;
    Ok(())
}

/// Repositories of their own inside the working tree, which `status`
/// lists as one `vendor/nest/` entry whatever it is asked about untracked
/// files.
///
/// `vendor/nest` has a commit (what a stage of the row would point at),
/// `vendor/fresh` has none (what `git add` refuses on); the loose file
/// beside them is a plain new directory, listed file by file.
pub(super) fn embedded(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA repository with others in it.\n",
        "docs: start the readme",
    )?;
    repo.write("vendor/loose.txt", "in this repository\n")?;
    for (name, commit) in [("nest", true), ("fresh", false)] {
        let dir = repo.work.join("vendor").join(name);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        repo.git_at(&dir, &["init", "-b", "main"])?;
        repo.write(
            &format!("vendor/{name}/inside.txt"),
            "another repository's\n",
        )?;
        if commit {
            repo.git_at(&dir, &["add", "--", "inside.txt"])?;
            // The nested repository has no identity configured; one
            // commit is all it needs.
            repo.git_at(
                &dir,
                &[
                    "-c",
                    "user.name=Demo User",
                    "-c",
                    "user.email=demo@example.com",
                    "commit",
                    "-m",
                    "feat: the commit a pointer would name",
                ],
            )?;
        }
    }
    Ok(())
}

/// A repository of its own committed inside this one as a gitlink (no
/// `.gitmodules`), whose own history has moved on since: the change
/// `diff` answers as `-Subproject commit <old>` / `+Subproject commit
/// <new>`, which a patch of one line of it cannot carry.
pub(super) fn gitlink(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA repository with another committed inside it.\n",
        "docs: start the readme",
    )?;
    let dir = repo.work.join("vendor").join("nest");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    repo.git_at(&dir, &["init", "-b", "main"])?;
    let inner_commit = |repo: &mut DemoRepo, text: &str, message: &str| {
        repo.write("vendor/nest/inside.txt", text)?;
        repo.git_at(&dir, &["add", "--", "inside.txt"])?;
        // The nested repository has no identity configured.
        repo.git_at(
            &dir,
            &[
                "-c",
                "user.name=Demo User",
                "-c",
                "user.email=demo@example.com",
                "commit",
                "-m",
                message,
            ],
        )
        .map(drop)
    };
    inner_commit(repo, "v1\n", "feat: the commit the pointer names")?;
    repo.git(&["add", "--", "vendor/nest"])?;
    repo.git(&["commit", "-m", "chore: pin the nested library"])?;
    inner_commit(repo, "v2\n", "feat: move the nested library on")?;
    Ok(())
}

/// Mode changes, committed and not. In the history, `hook.sh` is added,
/// made executable alone, then edited and made plain again, with notes in
/// between — graph rows 3, 5 and 6 under the WIP row are its three commits,
/// two of them changing its mode (`graph-choose-diff hook.sh`). Every mode
/// is named with `--chmod`, which every OS takes the same way.
///
/// Then three scripts committed executable whose working copies are not:
/// written plain and read with `core.filemode` on (Windows has no bit to
/// set, and the written file has none elsewhere). `tool.sh` changed its
/// mode alone (`100755 → 100644`, no line); `build.sh` its mode and two
/// lines far apart, two hunks the mode rides beside; `flip.sh` its mode and
/// every line's ending (LF → CRLF), the mode line over the line-ending
/// warning.
pub(super) fn modes(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "hook.sh",
        "#!/bin/sh\necho one\necho two\n",
        "feat: add the hook",
    )?;
    repo.git(&["update-index", "--chmod=+x", "--", "hook.sh"])?;
    repo.git(&["commit", "-m", "chore: make the hook executable"])?;
    repo.commit("notes.txt", "a\n", "docs: a note")?;
    repo.write("hook.sh", "#!/bin/sh\necho one\necho TWO\n")?;
    repo.git(&["update-index", "--chmod=-x", "--", "hook.sh"])?;
    repo.git(&["commit", "-m", "fix: reword the hook, not run directly"])?;
    repo.commit("notes.txt", "a\nb\n", "docs: another note")?;
    let steps = |name: &str| -> String {
        std::iter::once("#!/bin/sh\n".to_string())
            .chain((1..=30).map(|n| format!("echo \"{name} step {n:02}\"\n")))
            .collect()
    };
    let flip: String = (1..=6).map(|n| format!("echo {n}\n")).collect();
    repo.write("flip.sh", &flip)?;
    repo.git(&["add", "--chmod=+x", "--", "flip.sh"])?;
    for name in ["tool", "build"] {
        repo.write(&format!("{name}.sh"), &steps(name))?;
        repo.git(&["add", "--chmod=+x", "--", &format!("{name}.sh")])?;
    }
    repo.git(&["commit", "-m", "feat: the scripts"])?;
    repo.git(&["config", "core.filemode", "true"])?;
    repo.write(
        "build.sh",
        &steps("build")
            .replace("build step 02\"", "build step 02, reworded\"")
            .replace("build step 25\"", "build step 25, reworded\""),
    )?;
    repo.write("flip.sh", &flip.replace('\n', "\r\n"))?;
    Ok(())
}

/// `basic`, HEAD on a branch whose name holds an `&` (`r&d`, made at
/// `main` with the changes carried) and `main` a commit past it: Qt reads an
/// `&` in a control's words as the mark of an access key, and every other
/// row's menu says the branch HEAD is on (`merge into r&d`) — where a
/// name's `&` would become a key of a row that can run
/// (`amp-key d:nav:branch:main`).
pub(super) fn ampnames(repo: &mut DemoRepo) -> Result<(), String> {
    basic(repo)?;
    repo.git(&["switch", "--create", "r&d"])?;
    // Made without leaving `r&d`, so the carried changes stay as they are.
    let ahead = repo.git(&[
        "commit-tree",
        "main^{tree}",
        "-p",
        "main",
        "-m",
        "docs: settle the guide's wording",
    ])?;
    repo.git(&["update-ref", "refs/heads/main", ahead.trim()])?;
    Ok(())
}

/// `basic`, with a lock on `refs/heads/held` as another git would hold it
/// mid-write: a rename onto that name git turns down for a reason no name
/// box can see (`rename-taken held`). git lists no branch for a `.lock`.
pub(super) fn reflock(repo: &mut DemoRepo) -> Result<(), String> {
    basic(repo)?;
    let lock = repo.work.join(".git/refs/heads/held.lock");
    std::fs::write(&lock, "").map_err(|e| format!("writing {}: {e}", lock.display()))
}

/// HEAD made empty on purpose (`--allow-empty`, a release marker) over a
/// clean tree: the amend that only rewrites its message, which git turns
/// down without `--allow-empty` (`amend "<message>"`).
pub(super) fn marker(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.git(&["commit", "--allow-empty", "-m", "chore: mark the release"])?;
    Ok(())
}

/// HEAD's one change taken back in the index: an amend now would leave
/// HEAD changing nothing, which the commit button refuses (`amend-tip`).
pub(super) fn undone(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.commit("src/app.txt", "app v2\n", "feat: grow the app")?;
    repo.write("src/app.txt", "app v1\n")?;
    repo.git(&["add", "--", "src/app.txt"])?;
    Ok(())
}

/// All four line-ending cases at once, in a directory with a house style.
///
/// The neighbours make the two estimated cases sayable: three usable votes
/// are needed and `flipped.kt`, `mixed.kt` and `bare.kt` cannot vote. The
/// four plain ones sort ahead of `flipped.kt`, so the sample is unanimous
/// LF and the notice may say "here".
pub(super) fn eol(repo: &mut DemoRepo) -> Result<(), String> {
    for name in ["alpha", "beta", "delta", "gamma"] {
        repo.commit(
            &format!("src/{name}.kt"),
            &format!("fun {name}() = \"{name}\"\n"),
            &format!("feat: {name}"),
        )?;
    }
    repo.commit(
        "src/flipped.kt",
        "fun one() = 1\nfun two() = 2\nfun three() = 3\n",
        "feat: three of them",
    )?;
    // Long enough that the untouched lines outnumber the changed one, so
    // the notice can name what the file uses.
    repo.commit(
        "src/mixed.kt",
        "fun a() = 1\nfun b() = 2\nfun c() = 3\nfun d() = 4\nfun e() = 5\n",
        "feat: five of them",
    )?;
    repo.commit("src/bare.kt", "fun bare() = 0", "feat: no ending at all")?;
    // An ordinary change with nothing to say, so "a file is marked" and
    // "this commit carries a marked file" can be told apart.
    repo.commit("src/plain.kt", "fun plain() = 1\n", "feat: an ordinary one")?;
    // Neighbours at the root, enough for a file there to be judged against
    // (`commit`, below).
    for name in ["one", "two", "three", "four"] {
        repo.commit(&format!("{name}.txt"), "plain\n", &format!("feat: {name}"))?;
    }
    // (e) the same path in both buckets, each with a change of its own to
    // say: staged to CRLF, then the working tree back to LF. **After the
    // last commit**: `git commit` records the whole index, so a commit after
    // this `add` would carry the staged change into HEAD.
    repo.commit("src/twice.kt", "fun twice() = 2\n", "feat: twice")?;
    repo.write("src/twice.kt", "fun twice() = 2\r\n")?;
    repo.git(&["add", "--", "src/twice.kt"])?;
    repo.write("src/twice.kt", "fun twice() = 2\n")?;

    // (a) every line's ending changes, and nothing else does.
    repo.write(
        "src/flipped.kt",
        "fun one() = 1\r\nfun two() = 2\r\nfun three() = 3\r\n",
    )?;
    // (b) one line lands with the other ending.
    repo.write(
        "src/mixed.kt",
        "fun a() = 1\nfun b() = 2\nfun c() = 3\r\nfun d() = 4\nfun e() = 5\n",
    )?;
    // (d) the file that had none gains its first.
    repo.write("src/bare.kt", "fun bare() = 0\r\n")?;
    repo.write("src/plain.kt", "fun plain() = 1\nfun alsoPlain() = 2\n")?;
    // A file at the root named like the commit button's own card target
    // (`commit`): the card its row asks for is the file's, not the button's
    // (`eol-hover commit`).
    repo.write("commit", "first\r\nsecond\r\n")?;
    // (c) a file the repository has never seen, disagreeing with its
    // neighbours.
    repo.write(
        "src/fresh.kt",
        "fun fresh() = \"new\"\r\nfun alsoFresh() = \"new\"\r\n",
    )?;
    Ok(())
}

/// Commits and no remote at all: the first push opens the remote dialog
/// by itself, name prefilled `origin`.
pub(super) fn noremote(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    Ok(())
}

/// Three stashes; the newest carries an untracked file.
pub(super) fn stashes(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("work.txt", "v1\n", "feat: work")?;
    repo.commit("other.txt", "v1\n", "feat: other")?;
    repo.write("work.txt", "v1\nfirst try\n")?;
    repo.git(&["stash", "push", "-m", "first try"])?;
    repo.write("other.txt", "v1\nsecond angle\n")?;
    repo.git(&["stash", "push", "-m", "second angle"])?;
    repo.write("work.txt", "v1\nthird pass\n")?;
    repo.write("sketch.txt", "untracked sketch\n")?;
    repo.git(&[
        "stash",
        "push",
        "--include-untracked",
        "-m",
        "third, with a sketch",
    ])?;
    Ok(())
}

/// The stash presets, by name: `stashes`, `stash-left-out`,
/// `stash-over-work` and `stash-conflicts`.
pub(super) fn stash_scene(preset: &str, repo: &mut DemoRepo) -> Result<(), String> {
    match preset {
        "stashes" => stashes(repo),
        "stash-left-out" => stash_left_out(repo),
        "stash-over-work" => stash_over_work(repo),
        "stash-conflicts" => stash_conflicts(repo),
        other => Err(format!("unknown stash preset: {other}")),
    }
}

/// One stash entry changing `guide.md` and holding the untracked
/// `app.txt` and `notes.txt`, and a `notes.txt` of other content here: the
/// apply or pop lands but for `notes.txt`, left out and told, the entry kept
/// (`stash-apply-row --preset stash-left-out`).
fn stash_left_out(repo: &mut DemoRepo) -> Result<(), String> {
    repo.write("README.md", "# demo\n")?;
    repo.write("guide.md", "guide v1\n")?;
    repo.git(&["add", "--", "README.md", "guide.md"])?;
    repo.git(&["commit", "-m", "docs: start the readme"])?;
    repo.write("guide.md", "guide v2, from the stash\n")?;
    repo.write("app.txt", "app, from the stash\n")?;
    repo.write("notes.txt", "notes, from the stash\n")?;
    repo.git(&[
        "stash",
        "push",
        "--include-untracked",
        "-m",
        "work in progress",
    ])?;
    repo.write("notes.txt", "my own notes\n")?;
    Ok(())
}

/// One stash entry changing the second line of `config.md`, `notes.md`
/// and `todo.md`, and those lines changed again here, unstaged: the apply
/// or pop would conflict in each file over that work, so it is turned down
/// before git runs it, with nothing written (`stash-apply-row` /
/// `stash-pop-row refused`).
fn stash_over_work(repo: &mut DemoRepo) -> Result<(), String> {
    const FILES: [&str; 3] = ["config.md", "notes.md", "todo.md"];
    for file in FILES {
        repo.write(file, &format!("# {file}\nfirst\n"))?;
    }
    repo.git(&["add", "--", "config.md", "notes.md", "todo.md"])?;
    repo.git(&["commit", "-m", "docs: start the notes"])?;
    for file in FILES {
        repo.write(file, &format!("# {file}\nfrom the stash\n"))?;
    }
    repo.git(&["stash", "push", "-m", "work in progress"])?;
    for file in FILES {
        repo.write(file, &format!("# {file}\nmy own edit\n"))?;
    }
    Ok(())
}

/// One stash entry changing the second line of `config.md`, `notes.md`
/// and `todo.md`, and a commit made since changing those lines too, the
/// tree clean: the pop lands on a conflict in each and keeps the entry
/// (`stash-pop-row kept`).
fn stash_conflicts(repo: &mut DemoRepo) -> Result<(), String> {
    const FILES: [&str; 3] = ["config.md", "notes.md", "todo.md"];
    for file in FILES {
        repo.write(file, &format!("# {file}\nfirst\n"))?;
    }
    repo.git(&["add", "--", "config.md", "notes.md", "todo.md"])?;
    repo.git(&["commit", "-m", "docs: start the notes"])?;
    for file in FILES {
        repo.write(file, &format!("# {file}\nfrom the stash\n"))?;
    }
    repo.git(&["stash", "push", "-m", "work in progress"])?;
    for file in FILES {
        repo.write(file, &format!("# {file}\non main\n"))?;
    }
    repo.git(&["commit", "-a", "-m", "docs: name the notes"])?;
    Ok(())
}

/// A straight run for the interactive-rebase plan: five steps on main,
/// origin holding all but the newest, a branch on the commit the default
/// plan lands on, and a clean tree. Linear because the plan refuses a
/// range with a merge in it.
pub(super) fn plan(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("notes.txt", "v1\n", "docs: start the notes")?;
    repo.commit("src/one.txt", "one\n", "feat: the first step")?;
    repo.commit("src/two.txt", "two\n", "feat: the second step")?;
    repo.commit("src/three.txt", "three\n", "feat: the third step")?;
    repo.commit("src/four.txt", "four\n", "feat: the fourth step")?;
    repo.git(&["branch", "base", "HEAD~3"])?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    // Ahead by one, so the plan's newest row is this clone's own.
    repo.commit("src/five.txt", "five\n", "feat: the newest step")?;
    Ok(())
}

/// HEAD detached at a tagged commit.
pub(super) fn detached(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("a.txt", "v1\n", "feat: one")?;
    repo.commit("a.txt", "v2\n", "feat: two")?;
    repo.commit("a.txt", "v3\n", "feat: three")?;
    repo.git(&["tag", "v1.0", "HEAD~1"])?;
    repo.commit("a.txt", "v4\n", "feat: four")?;
    repo.git(&["switch", "--detach", "v1.0"])?;
    Ok(())
}

/// A merge inside the stretch a rewrite of the newest commit would
/// replay, so a fold or a drop of the tip is turned down before git is
/// asked (`report::rewrite_across_merge`).
pub(super) fn rewrite_merge(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.git(&["switch", "--create", "side"])?;
    repo.commit("side.txt", "side v1\n", "feat: work on the side")?;
    repo.git(&["switch", "main"])?;
    repo.commit("main.txt", "main v1\n", "feat: work on main")?;
    repo.git(&["merge", "--no-ff", "--no-edit", "side"])?;
    repo.commit("main.txt", "main v2\n", "feat: carry on after the merge")?;
    Ok(())
}

/// The branches `octopus` joins at its tip: seven, so the merge has eight
/// parents — more than the details pane's parent line holds at its
/// default width, and fewer than it holds wide.
const OCTOPUS_ARMS: [&str; 7] = ["api", "cli", "docs", "i18n", "perf", "store", "ui"];

/// A merge of two under a merge of eight, HEAD on the latter: what the
/// details pane's parent line is drawn for (`HashPlate.qml`).
/// Each arm writes a file of its own, so git's octopus strategy takes
/// them all in one commit.
pub(super) fn octopus(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.git(&["switch", "--create", "feature/login"])?;
    repo.commit("login.txt", "login v1\n", "feat: sign in with a password")?;
    repo.git(&["switch", "main"])?;
    repo.commit("README.md", "# demo\n\nTidied.\n", "docs: tidy the readme")?;
    repo.git(&["merge", "--no-ff", "--no-edit", "feature/login"])?;
    let mut arms = Vec::new();
    for arm in OCTOPUS_ARMS {
        let branch = format!("topic/{arm}");
        repo.git(&["switch", "--create", &branch, "main"])?;
        repo.commit(
            &format!("{arm}.txt"),
            &format!("{arm} v1\n"),
            &format!("feat: add {arm}"),
        )?;
        arms.push(branch);
    }
    repo.git(&["switch", "main"])?;
    let mut merge = vec!["merge", "--no-ff", "--no-edit"];
    merge.extend(arms.iter().map(String::as_str));
    repo.git(&merge)?;
    Ok(())
}

/// One co-author and three, written as `co-authors` writes them
/// (`authorship::co_authors`).
const ONE_MATE: &str = "Co-authored-by: Claude Opus 5 <noreply@anthropic.com>";
const THREE_MATES: &str = "Co-authored-by: Claude Opus 5 <noreply@anthropic.com>\n\
     Co-authored-by: Claude Fable 5 <noreply@anthropic.com>\n\
     Co-authored-by: Claude Opus 4.8 <noreply@anthropic.com>";

/// Merges that credit co-authors, whose names share the date line with
/// the parent line's room: two parents with one co-author, two with
/// three, four with one, eight with three — HEAD on the last. Under them
/// all, and made first so the rows above keep their numbers: thirteen
/// parents crediting twelve, by an author with a long name — both counts
/// in two digits.
pub(super) fn octopus_mates(repo: &mut DemoRepo) -> Result<(), String> {
    const MERGES: [(&[&str], &str); 4] = [
        (&["feature/login"], ONE_MATE),
        (&["feature/cache"], THREE_MATES),
        (&["topic/api", "topic/cli", "topic/docs"], ONE_MATE),
        (
            &[
                "wave/a", "wave/b", "wave/c", "wave/d", "wave/e", "wave/f", "wave/g",
            ],
            THREE_MATES,
        ),
    ];
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    // Twelve branches and main: thirteen parents, so the kept form's count has two digits. A
    // hundred and one mates, so the folded credit's count has three: the date line at its floor
    // and the kept form then overrun the pane's floor by a digit or more in every face, and the
    // parent line stands at its mark (`details-parents-card 16:min`). Two digits are not enough:
    // in Linux's face the two meet exactly at the floor, and the line keeps its one link.
    let crowd: Vec<String> = (1..=12).map(|i| format!("crowd/{i:02}")).collect();
    let mates: Vec<String> = (1..=101)
        .map(|i| format!("Co-authored-by: Pair Programmer {i:03} <pair{i:03}@example.com>"))
        .collect();
    merge_crediting(
        repo,
        &crowd.iter().map(String::as_str).collect::<Vec<_>>(),
        &mates.join("\n"),
        Some("Alexandria Montgomery-Vanderbilt"),
    )?;
    for (branches, mates) in MERGES {
        merge_crediting(repo, branches, mates, None)?;
    }
    Ok(())
}

/// A commit on each of `branches` off main, then one merge of them all
/// into main whose message credits `mates`, by `author` where one is
/// named.
fn merge_crediting(
    repo: &mut DemoRepo,
    branches: &[&str],
    mates: &str,
    author: Option<&str>,
) -> Result<(), String> {
    for branch in branches {
        repo.git(&["switch", "--create", branch, "main"])?;
        let file = format!("{}.txt", branch.replace('/', "-"));
        repo.commit(&file, "v1\n", &format!("feat: add {branch}"))?;
    }
    repo.git(&["switch", "main"])?;
    // git's own subject, and the trailers as the last paragraph.
    let quoted: Vec<String> = branches.iter().map(|b| format!("'{b}'")).collect();
    let subject = match quoted.split_last() {
        Some((last, [])) => format!("Merge branch {last}"),
        Some((last, rest)) => format!("Merge branches {} and {last}", rest.join(", ")),
        None => return Err("a merge of nothing".into()),
    };
    let message = format!("{subject}\n\n{mates}");
    let name = author.map(|a| format!("user.name={a}"));
    let mut merge = Vec::new();
    if let Some(name) = name.as_deref() {
        merge.extend(["-c", name]);
    }
    merge.extend(["merge", "--no-ff", "-m", message.as_str()]);
    merge.extend(branches.iter().copied());
    repo.git(&merge)?;
    Ok(())
}

/// One commit on the branch, first and newest at once, so a fold has
/// nothing to fold into and a drop would take the whole history
/// (`report::fold_first_commit` / `report::drop_all_commits`).
///
/// `apart` holds one more that main never took, committed last so the
/// graph draws it first: the refusal about a commit the current branch
/// cannot see (`report::rewrite_off_branch`). Keep this history
/// merge-free — a merge in the branch is refused first, since the range
/// is read before the commit is looked for in it.
pub(super) fn one_commit(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nJust the one.\n",
        "docs: start the readme",
    )?;
    repo.git(&["switch", "--create", "apart"])?;
    repo.commit("apart.txt", "apart v1\n", "feat: work nobody took")?;
    repo.git(&["switch", "main"])?;
    Ok(())
}

/// Branch names three folders deep, the current branch at the bottom —
/// the shape that shows where its stand-in sits when a fold along that
/// path closes over its row (`HeadPinRow.seatedUnder`, デザイン規約
/// §左メニューの所作).
///
/// Each level forks, or a fold of one level cannot be told from a fold of
/// the one under it. `main` is pushed so its row has a line to open: it is
/// the depth-0 row above every fold, and resting on it is how the seat is
/// made to move while the stand-in stands in it.
pub(super) fn nested(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nNames with folders in them.\n",
        "docs: start the readme",
    )?;
    for name in [
        "team/backend/api/add-cache",
        "team/backend/db/migrate",
        "team/web/landing",
    ] {
        repo.git(&["branch", name])?;
    }
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    repo.git(&["switch", "--create", "team/backend/api/fix-auth"])?;
    repo.commit("src/auth.txt", "auth v1\n", "fix: the sign-in path")?;
    Ok(())
}

/// A `--depth` clone, so the commit under the oldest row was never fetched
/// and a fold of the newest one is turned down before git is asked
/// (`report::rewrite_unfetched_base`).
///
/// Depth 2 is what puts the refusal on the tip: the fold's range bottoms
/// out at the oldest commit held, whose parent is missing. A drop of the
/// same tip plans fine.
pub(super) fn shallow(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.commit("src/one.txt", "one\n", "feat: the first step")?;
    repo.commit("src/two.txt", "two\n", "feat: the second step")?;
    repo.commit("src/three.txt", "three\n", "feat: the third step")?;
    repo.commit("src/four.txt", "four\n", "feat: the fourth step")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    repo.reclone_shallow(2)?;
    Ok(())
}

const MERGE_TOOLS: usize = 12;

/// A dozen merge editors in the repository's own config
/// (`mergetool.<name>.cmd`): more than the chooser's card shows at once,
/// whatever this machine has installed — the one shape in which that card
/// scrolls (`settings-hand tools`).
pub(super) fn mergetools(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    for n in 1..=MERGE_TOOLS {
        repo.git(&[
            "config",
            &format!("mergetool.editor{n:02}.cmd"),
            "true \"$MERGED\"",
        ])?;
    }
    Ok(())
}
