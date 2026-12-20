//! Presets about where a branch stands against a remote.

use super::repo::{DemoRepo, file_url};

/// Builds `preset` if it is one of this module's; `None` for the rest
/// (`super::presets::build`).
pub(super) fn build(preset: &str, repo: &mut DemoRepo) -> Option<Result<(), String>> {
    let made = match preset {
        "behind" => behind(repo),
        "diverged" => diverged(repo),
        "others-behind" => others_behind(repo),
        "others-merging" => others_merging(repo),
        "unpublished" => unpublished(repo),
        "gone" => gone(repo),
        "gone-out" => gone_out(repo),
        "orphan" => orphan(repo),
        "pull-refs" => pull_refs(repo),
        "shared-reading" => shared_reading(repo),
        "forkmark" => forkmark(repo),
        "forkdiverged" => forkdiverged(repo),
        "localbase" => localbase(repo),
        "localbase-marked" => localbase_marked(repo),
        "localbase-dotmark" => localbase_dotmark(repo),
        "localbase-beside" => localbase_beside(repo),
        "protected" => protected(repo),
        "outrun" => outrun(repo),
        "hooked" => hooked(repo),
        "slowhook" => slowhook(repo),
        "slowhook-beside" => slowhook_beside(repo),
        "slowmerge" => slowmerge(repo),
        "unreachable" => unreachable(repo),
        "remote-gone" => remote_gone(repo),
        "github" => github(repo),
        "upstream-shapes" => upstream_shapes(repo),
        _ => return None,
    };
    Some(made)
}

/// A branch that has never been sent anywhere, in a repository with two
/// remotes — so the first push's question has something to pick between.
///
/// A push meets each of the three names over there differently: `taken`
/// left the trunk with a commit of its own (refused), `carried` is behind
/// us on our own line (lands and moves somebody else's branch on), and
/// `outsider` was never fetched here (no answer from this end). The
/// checked-out branch has no upstream.
///
/// "Never fetched here" holds only because `verify::seed` turns the
/// opening's fetch off for this preset.
pub(super) fn unpublished(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;

    let fork = repo.root.join("fork.git");
    std::fs::create_dir_all(&fork).map_err(|e| e.to_string())?;
    repo.git_at(&fork.clone(), &["init", "--bare", "-b", "main"])?;
    let fork_url = file_url(&fork);
    repo.git(&["remote", "add", "fork", &fork_url])?;

    // `taken`: pushed without `-u`, so nothing here records that it went
    // anywhere.
    repo.git(&["switch", "--create", "taken"])?;
    repo.commit("src/app.txt", "app v2\n", "feat: theirs")?;
    repo.git(&["push", "origin", "taken"])?;

    // `outsider`, pushed from another clone.
    let seeder = repo.seeder("origin.git")?;
    repo.git_at(&seeder.clone(), &["switch", "--create", "outsider"])?;
    std::fs::write(seeder.join("elsewhere.txt"), "not here\n").map_err(|e| e.to_string())?;
    repo.git_at(&seeder.clone(), &["add", "--", "elsewhere.txt"])?;
    repo.git_at(&seeder.clone(), &["commit", "-m", "feat: somewhere else"])?;
    repo.git_at(&seeder.clone(), &["push", "origin", "outsider"])?;

    repo.git(&["switch", "main"])?;
    repo.git(&["switch", "--create", "feature/new-thing"])?;
    repo.commit("src/new.txt", "new\n", "feat: draft the new thing")?;
    // `carried`: sent from here under a second name, then left behind.
    repo.git(&["push", "origin", "HEAD:refs/heads/carried"])?;
    repo.commit("src/new.txt", "new v2\n", "feat: finish the new thing")?;
    Ok(())
}

/// Two remotes whose URLs name repositories on GitHub — `origin` and
/// `upstream` — and git sent to the bare repositories beside the worktree
/// in their place (`url.<bare>.insteadOf`): the app reads
/// `remote.<name>.url` as written, so its GitHub links stand while no
/// fetch or push leaves the machine.
///
/// Rows, newest first: `main`, ahead of both and on neither; the two
/// commits of `feature/login`, on origin alone; `upstream/main`, a fix
/// only upstream has; `origin/main`; and the first commit, tagged `v1.0`
/// on both remotes.
pub(super) fn github(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.git(&["tag", "-a", "v1.0", "-m", "first release"])?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main", "v1.0"])?;

    let upstream = repo.root.join("upstream.git");
    std::fs::create_dir_all(&upstream).map_err(|e| e.to_string())?;
    repo.git_at(&upstream.clone(), &["init", "--bare", "-b", "main"])?;
    let upstream_url = file_url(&upstream);
    repo.git(&["remote", "add", "upstream", &upstream_url])?;
    repo.git(&["push", "upstream", "main", "v1.0"])?;

    let seeder = repo.seeder("upstream.git")?;
    std::fs::write(seeder.join("src/app.txt"), "app v1, fixed\n").map_err(|e| e.to_string())?;
    repo.git_at(&seeder.clone(), &["add", "--", "src/app.txt"])?;
    repo.git_at(&seeder.clone(), &["commit", "-m", "fix: an upstream fix"])?;
    repo.git_at(&seeder.clone(), &["push"])?;
    repo.git(&["fetch", "upstream"])?;

    repo.git(&["switch", "--create", "feature/login"])?;
    repo.commit("src/login.txt", "form\n", "feat: draw the login form")?;
    repo.commit("src/login.txt", "form\ncheck\n", "feat: check the login")?;
    repo.git(&["push", "--set-upstream", "origin", "feature/login"])?;
    repo.git(&["switch", "main"])?;
    repo.commit("src/app.txt", "app v2\n", "chore: not sent yet")?;

    let origin_url = file_url(&repo.root.join("origin.git"));
    for (name, bare, url) in [
        ("origin", origin_url, "https://github.com/octo/demo.git"),
        ("upstream", upstream_url, "git@github.com:octo-org/demo.git"),
    ] {
        repo.git(&["config", &format!("url.{bare}.insteadOf"), url])?;
        repo.git(&["remote", "set-url", name, url])?;
    }
    Ok(())
}

/// A fork workflow: the branch fetches from `origin`, and its own
/// `branch.main.pushRemote` sends every push to `fork`.
///
/// git weighs the branch's mark before the repository's (git-config(5)),
/// so a destination worked out from the repository's alone names `origin`
/// while the push goes to the fork (`push-target`, デザイン規約
/// §リモートへ送る). The fork holds nothing yet, so nothing here tracks
/// the branch over there and no counts speak for the push.
pub(super) fn forkmark(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;

    let fork = repo.root.join("fork.git");
    std::fs::create_dir_all(&fork).map_err(|e| e.to_string())?;
    repo.git_at(&fork.clone(), &["init", "--bare", "-b", "main"])?;
    let fork_url = file_url(&fork);
    repo.git(&["remote", "add", "fork", &fork_url])?;
    repo.git(&["config", "branch.main.pushRemote", "fork"])?;

    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    Ok(())
}

/// [`forkmark`] with the fork holding a `main` of its own, fetched: a
/// commit there ours lacks (made by a second clone), and ours one it
/// lacks. Against origin the push reads `ready`; against the fork, where
/// it goes, `diverged` — git refuses the plain push there
/// (`[rejected] (non-fast-forward)`), and the overwrite leases to
/// `fork/main`.
pub(super) fn forkdiverged(repo: &mut DemoRepo) -> Result<(), String> {
    forkmark(repo)?;
    repo.git(&["push", "fork", "HEAD~1:refs/heads/main"])?;

    let seeder = repo.seeder("fork.git")?;
    std::fs::write(seeder.join("NOTES.md"), "kept on the fork\n").map_err(|e| e.to_string())?;
    repo.git_at(&seeder.clone(), &["add", "--", "NOTES.md"])?;
    repo.git_at(
        &seeder.clone(),
        &["commit", "-m", "docs: a note only the fork has"],
    )?;
    repo.git_at(&seeder.clone(), &["push"])?;

    repo.git(&["fetch", "fork"])?;
    Ok(())
}

/// HEAD on `topic`, two commits ahead of the branch here it is measured
/// against (`remote = .`), which is called `origin/base` beside origin's
/// own `base`: `git status` names that upstream exactly as it would
/// origin's, so only configuration says it is here. origin holds `topic`
/// level with ours. Nothing marks a remote, so there is nowhere to send
/// it and the push is out, saying why (`push-hover`, デザイン規約
/// §リモートへ送る).
pub(super) fn localbase(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    repo.git(&["push", "origin", "main:refs/heads/base"])?;
    repo.git(&["branch", "origin/base", "main"])?;
    repo.git(&[
        "switch",
        "--track",
        "--create",
        "topic",
        "refs/heads/origin/base",
    ])?;
    repo.commit("src/topic.txt", "topic v1\n", "feat: start the topic")?;
    repo.commit("src/topic.txt", "topic v2\n", "feat: finish the topic")?;
    repo.git(&["push", "origin", "refs/heads/topic:refs/heads/topic"])?;
    repo.git(&["fetch", "origin"])?;
    Ok(())
}

/// [`localbase`] with `topic`'s own mark on origin: the push goes to
/// `origin/topic` under the branch's own name and is counted there —
/// level, so nothing to send, however far ahead of the branch here
/// (`push-target`).
pub(super) fn localbase_marked(repo: &mut DemoRepo) -> Result<(), String> {
    localbase(repo)?;
    repo.git(&["config", "branch.topic.pushRemote", "origin"])?;
    Ok(())
}

/// [`localbase`] with `.` — git's name for this repository — as the mark
/// of both branches: `topic`'s, measured against the branch here, and
/// `main`'s, measured against origin's `main`. A send there would move
/// `origin/base` up to `topic`, and push `main` onto itself; neither sends
/// anything anywhere, so both pushes are out, saying their upstream is not
/// supported (`push-hover`, `push-branch-menu main`).
pub(super) fn localbase_dotmark(repo: &mut DemoRepo) -> Result<(), String> {
    localbase(repo)?;
    repo.git(&["config", "branch.topic.pushRemote", "."])?;
    repo.git(&["config", "branch.main.pushRemote", "."])?;
    Ok(())
}

/// [`localbase`] with HEAD on `beside`, a commit ahead of origin's own
/// `base`, which it tracks, and origin marked as where every push goes:
/// `git status` names that upstream `remotes/origin/base`, the short name
/// being the branch here's. The toolbar names it as the send does —
/// `origin/base`, the mark's own remote, so its counts speak
/// (`push-target`).
pub(super) fn localbase_beside(repo: &mut DemoRepo) -> Result<(), String> {
    localbase(repo)?;
    repo.git(&[
        "switch",
        "--create",
        "beside",
        "--track",
        "refs/remotes/origin/base",
    ])?;
    repo.commit("src/beside.txt", "beside\n", "feat: work beside the base")?;
    repo.git(&["config", "remote.pushDefault", "origin"])?;
    Ok(())
}

/// The remote holds commits a fetch would bring in (made by a second
/// clone). This repo has not fetched yet.
pub(super) fn behind(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("a.txt", "v1\n", "feat: one")?;
    repo.commit("a.txt", "v2\n", "feat: two")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;

    let seeder = repo.seeder("origin.git")?;
    std::fs::write(seeder.join("a.txt"), "v2\nremote work\n").map_err(|e| e.to_string())?;
    repo.git_at(&seeder.clone(), &["add", "--", "a.txt"])?;
    repo.git_at(
        &seeder.clone(),
        &["commit", "-m", "feat: pushed while you slept"],
    )?;
    repo.git_at(&seeder.clone(), &["push"])?;
    Ok(())
}

/// [`behind`] with work of our own on top and nothing fetched since: the
/// remote moved on and this end does not know, so the toolbar offers a
/// plain `push`.
///
/// A window over this must open with the fetch off (`verify::seed`), or
/// what is on screen is [`diverged`].
pub(super) fn outrun(repo: &mut DemoRepo) -> Result<(), String> {
    behind(repo)?;
    repo.commit("b.txt", "ours\n", "feat: work of our own")?;
    Ok(())
}

/// A branch that still names an upstream the far side no longer holds:
/// git answers `[gone]` for it (デザイン規約 §左メニューの所作).
///
/// The prune is what makes it gone: without it the remote-tracking ref
/// stays and the branch reads as tracking. The name carries no slash,
/// which would fold the row under a folder.
pub(super) fn gone(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    repo.git(&["switch", "--create", "release-1.2"])?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.git(&["push", "--set-upstream", "origin", "release-1.2"])?;
    repo.git(&["push", "origin", "--delete", "release-1.2"])?;
    repo.git(&["fetch", "--prune", "origin"])?;
    repo.git(&["switch", "main"])?;
    Ok(())
}

/// [`gone`] with that branch the one checked out: what is asked of the
/// worktree's own branch is asked of one whose upstream is gone.
pub(super) fn gone_out(repo: &mut DemoRepo) -> Result<(), String> {
    gone(repo)?;
    repo.git(&["switch", "release-1.2"])?;
    Ok(())
}

/// `basic`, its changes and stash included, with a reading
/// `refs/remotes/gone/main` that no configured remote fetches into — what
/// a hand edit of the config leaves behind (`git remote remove` takes the
/// readings with it). git owns it to no remote (`remote::Owners`): the
/// delete over there has no remote to go to and greys
/// (`menu::Why::Unowned`); a press on it lands on `main`, the name past its
/// first segment as git names it — the branch out here, so it asks to move
/// it —, and a branch made off it git sets to track nothing.
pub(super) fn orphan(repo: &mut DemoRepo) -> Result<(), String> {
    super::basic::basic(repo)?;
    repo.git(&["update-ref", "refs/remotes/gone/main", "main~1"])?;
    Ok(())
}

/// `basic`, its changes and stash included, with `origin` holding a pull
/// request's head (`refs/pull/12/head`, on `main`) and a fetch refspec of
/// the repository's own reading it into `refs/remotes/prs/12` — outside
/// `origin`'s name, fetched from no branch. git owns it to `origin` and
/// tracks it (`switch --track prs/12` makes `12`), so the row's move and
/// `worktree add` stand and only the delete over there greys
/// (`menu::Why::Branchless`). A local branch `review` tracks it, so its
/// deletes over there grey for the same reason.
pub(super) fn pull_refs(repo: &mut DemoRepo) -> Result<(), String> {
    super::basic::basic(repo)?;
    let pulls = "+refs/pull/*/head:refs/remotes/prs/*";
    repo.git(&["push", "origin", "main:refs/pull/12/head"])?;
    repo.git(&["config", "--add", "remote.origin.fetch", pulls])?;
    repo.git(&["fetch", "origin", pulls])?;
    repo.git(&["branch", "--no-track", "review", "refs/remotes/prs/12"])?;
    repo.git(&["branch", "--set-upstream-to=refs/remotes/prs/12", "review"])?;
    Ok(())
}

/// `basic`, its changes and stash included, with a second remote `mirror`
/// on `origin`'s URL whose fetch refspec writes `origin`'s readings too
/// (`+refs/heads/*:refs/remotes/origin/*`) — a hand edit of the config,
/// which git calls a configuration error when it is asked to track one.
/// Two remotes fetch into every `origin/*` reading, so git owns them to
/// neither (`remote::Owning::Shared`): the delete over there greys
/// (`menu::Why::Shared`), and a press makes the local branch at the row's
/// commit, which git then sets to track nothing (`switch-remote`).
pub(super) fn shared_reading(repo: &mut DemoRepo) -> Result<(), String> {
    super::basic::basic(repo)?;
    let url = repo.git(&["remote", "get-url", "origin"])?;
    repo.git(&["remote", "add", "mirror", url.trim()])?;
    repo.git(&[
        "config",
        "--replace-all",
        "remote.mirror.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ])?;
    Ok(())
}

/// Puts one hook into `hooks` and makes it runnable (the exec bit matters
/// off Windows). `script` is the whole file, shebang included.
pub(super) fn install_hook(
    hooks: &std::path::Path,
    name: &str,
    script: &str,
) -> Result<(), String> {
    std::fs::create_dir_all(hooks).map_err(|e| e.to_string())?;
    let path = hooks.join(name);
    std::fs::write(&path, script).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// A repository whose own `pre-commit` hook says no, with an unstaged
/// change for it to say it about.
///
/// Like a wrapped linter, the hook writes its complaint to stdout and its
/// noise to stderr — which says whether both streams reach the report
/// (`commit::refused`).
pub(super) fn hooked(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.write("src/app.txt", "app v2\t\n")?;

    install_hook(
        &repo.work.join(".git").join("hooks"),
        "pre-commit",
        "#!/bin/sh\n\
         echo \"src/app.txt:1: trailing whitespace\"\n\
         echo \"style: 1 problem found, nothing committed\" >&2\n\
         exit 1\n",
    )
}

/// A repository whose own `pre-commit` hook holds the commit, with
/// something already staged — so a run's one write is the commit itself,
/// still in flight when the verbs close the window, raise a menu across it
/// or type into the boxes it went out from.
///
/// Under a verify-ui run the hook ([`crate::verify::held_until_let_go`])
/// holds until the run's driver lets it go or the app is on its way out;
/// which verb lets it go, and when, is its driver's to say
/// (`WindowDialogActs`' `quitTimer`, `AutoActMenuWaitVerbs`'
/// `menuWaitTimer`, `AutoActWipVerbs`' `commitTypingTimer`). A clock would
/// end the commit wherever the run stood — on a busy machine before the
/// completion, or between it and the pictures. In a repository opened by
/// hand there is no run, and the hold is two seconds.
pub(super) fn slowhook(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.write("held.txt", "held by the hook\n")?;
    repo.git(&["add", "--all"])?;
    install_hook(
        &repo.work.join(".git").join("hooks"),
        "pre-commit",
        &crate::verify::held_until_let_go(2),
    )
}

/// [`slowhook`] with a linked worktree beside and an `origin` with two
/// branches more, each on a commit nothing else holds. The pushes are held
/// the same way and go through, but that `origin` keeps `feature/kept` — a
/// commit, or the delete of either branch, the tab walks away from before
/// git answers it (`write-left`, `switch-held <branch>:busy`).
fn slowhook_beside(repo: &mut DemoRepo) -> Result<(), String> {
    slowhook(repo)?;
    repo.add_origin()?;
    repo.git(&["push", "origin", "main"])?;
    for branch in ["feature/far", "feature/kept"] {
        // Made without a checkout: the hook above holds every commit made
        // in one.
        let subject = format!("feat: the one commit of {branch}");
        let tip = repo.git(&["commit-tree", "main^{tree}", "-p", "main", "-m", &subject])?;
        let pushed = format!("{}:refs/heads/{branch}", tip.trim());
        repo.git(&["push", "origin", &pushed])?;
    }
    repo.git(&["worktree", "add", "-b", "side/here", "../here"])?;
    install_hook(
        &repo.root.join("origin.git").join("hooks"),
        "pre-receive",
        "#!/bin/sh\n\
         while read -r old new ref; do\n\
         if [ \"$ref\" = refs/heads/feature/kept ]; then\n\
         echo \"error: GH006: Protected branch update failed for $ref.\" >&2\n\
         exit 1\n\
         fi\n\
         done\n",
    )?;
    install_hook(
        &repo.work.join(".git").join("hooks"),
        "pre-push",
        &crate::verify::held_until_let_go(2),
    )
}

/// A merge still running with `MERGE_HEAD` standing: `side` and `main`
/// each carry a commit of their own, so `merge side` writes a merge commit,
/// and a `prepare-commit-msg` hook holds that commit — git writes
/// `MERGE_HEAD` before the hooks run and takes it away after the commit
/// (git 2.55 measured), so the tree reads as `MERGING` while the write is
/// out (`menu-wait merge`).
///
/// Under a verify-ui run the hook ([`crate::verify::held_until_let_go`])
/// holds the commit until the app's trail says it is joining its writes on
/// the way out — the verb's driver never lets it go sooner (`AutoActMenuWaitVerbs`'
/// `menuWaitTimer`), and its pictures are taken by then — as
/// `--slow-git … until=writes-joining` holds a git call
/// (`verify::git_shim`): the app hands the run's `_PGG_SHOT_DIR` to every
/// git it starts, and git to its hooks. A clock would end the merge
/// wherever the run stood: one that outlasts the paced read bringing
/// `MERGING` in and the menu raised after it does so by under a second on
/// an idle machine, and between the completion and the pictures on a busy
/// one. The ceiling is the run's own watchdog's. In a repository opened by
/// hand (`demo-repo`) there is no trail, and the hold is eight seconds.
pub(super) fn slowmerge(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.git(&["switch", "-q", "-c", "side"])?;
    repo.commit("side.txt", "the side's own\n", "feat: the side's own")?;
    repo.git(&["switch", "-q", "main"])?;
    repo.commit("main.txt", "main's own\n", "feat: main's own")?;
    install_hook(
        &repo.work.join(".git").join("hooks"),
        "prepare-commit-msg",
        &crate::verify::held_until_let_go(8),
    )
}

/// Both sides moved on and the fetch is part of the preset, so the toolbar
/// offers the overwrite (`push -f`) from the moment the window opens.
/// Breaking the remote's URL afterwards photographs the refused overwrite.
pub(super) fn diverged(repo: &mut DemoRepo) -> Result<(), String> {
    behind(repo)?;
    repo.git(&["fetch", "origin"])?;
    repo.commit("b.txt", "ours\n", "feat: work of our own")?;
    Ok(())
}

/// Branches beside the checked-out one, each tracking its own name on
/// `origin` and standing differently against it once the fetch at the end
/// has read the far side: `release` behind (two commits pushed from another
/// clone), `feature/mine` ahead with a commit of its own, `feature/split`
/// both, `scratch` tracking nothing, and `stacked` tracking `main` here
/// (`remote = .`). The `pull` of a branch the tree is not on (デザイン規約
/// §取り込んで合流させる): `release` takes it, the two with commits of
/// their own grey it, `scratch` and `stacked` have no row. Their `push`
/// (§リモートへ送る): `scratch` asks where it goes, `stacked`'s is out.
pub(super) fn others_behind(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    for name in ["release", "feature/mine", "feature/split"] {
        repo.git(&["branch", name])?;
        repo.git(&["push", "--set-upstream", "origin", name])?;
    }
    repo.git(&["branch", "scratch"])?;
    repo.git(&["branch", "--track", "stacked", "main"])?;

    let seeder = repo.seeder("origin.git")?;
    for (branch, file, message) in [
        ("release", "CHANGELOG.md", "docs: note the release"),
        ("release", "src/app.txt", "fix: patch the release"),
        (
            "feature/split",
            "src/split.txt",
            "feat: theirs on the split",
        ),
    ] {
        repo.git_at(&seeder.clone(), &["switch", branch])?;
        let body = format!("{message}\n");
        std::fs::write(seeder.join(file), body).map_err(|e| e.to_string())?;
        repo.git_at(&seeder.clone(), &["add", "--", file])?;
        repo.git_at(&seeder.clone(), &["commit", "-m", message])?;
        repo.git_at(&seeder.clone(), &["push", "origin", branch])?;
    }

    for (name, file) in [
        ("feature/mine", "src/mine.txt"),
        ("feature/split", "src/ours.txt"),
    ] {
        repo.git(&["switch", name])?;
        repo.commit(file, "ours\n", "feat: work of our own")?;
    }
    repo.git(&["switch", "main"])?;
    repo.git(&["fetch", "origin"])?;
    Ok(())
}

/// [`others_behind`] with a merge stopped on conflicts in the tree: still on
/// `main`, which tracks `origin/main`, with `release` still behind its own.
/// Every `pull` row is there and greyed while the merge stands — `git
/// pull` on `main` and the fast-forward of `release` alike (デザイン規約
/// §取り込んで合流させる) — and so are merge / rebase and the rows that
/// make a name (§進行中の操作から出る).
pub(super) fn others_merging(repo: &mut DemoRepo) -> Result<(), String> {
    others_behind(repo)?;
    repo.git(&["switch", "--create", "feature/clash"])?;
    repo.commit("src/app.txt", "app v2, theirs\n", "feat: change the app")?;
    repo.git(&["switch", "main"])?;
    repo.commit("src/app.txt", "app v2, ours\n", "fix: change the app too")?;
    // Sent, so a rebase onto `release` would rewrite a commit origin has:
    // the note the rebase row wears where it is live, and not while greyed.
    repo.git(&["push", "origin", "main"])?;
    repo.git_expecting_stop(&["merge", "--no-edit", "feature/clash"])?;
    Ok(())
}

/// A remote nothing can reach for now: `origin` is pushed to and tracked,
/// then its URL names a host the network has no address for — a failure
/// that may pass, so the timer tries again and stops at the third
/// (`fetch-fail`, `fetch-resume`; the runs carry `--allow-write-failure`).
/// No ssh runs and no network is asked: `core.sshCommand` says OpenSSH's
/// words for it.
pub(super) fn unreachable(repo: &mut DemoRepo) -> Result<(), String> {
    tracked_pair(repo)?;
    repo.git(&["config", "ssh.variant", "ssh"])?;
    repo.git(&[
        "config",
        "core.sshCommand",
        "echo 'ssh: Could not resolve hostname forge.test: Name or service not known' >&2; exit 255 #",
    ])?;
    let away = "ssh://git@forge.test/demo/app.git";
    repo.git(&["config", "remote.origin.url", away])?;
    Ok(())
}

/// Two commits, sent to the `origin` they track.
fn tracked_pair(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    Ok(())
}

/// The same with no repository at the URL any more: what no retry mends,
/// so the first failure stops the timer (`fetch-fail 1:stops`).
///
/// The URL is absolute so a template copy rebinds it to its own root with
/// the rest of git's metadata (`template::rebind`).
pub(super) fn remote_gone(repo: &mut DemoRepo) -> Result<(), String> {
    tracked_pair(repo)?;
    let gone = file_url(&repo.root.join("gone.git"));
    repo.git(&["config", "remote.origin.url", &gone])?;
    Ok(())
}

/// A remote that keeps what it holds: every push to it is turned away by a
/// `pre-receive` hook, in GitHub's words for a protected ref. A forge's
/// protection and a hook reach this end as the same `[remote rejected]`.
pub(super) fn protected(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "docs: start the readme")?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    repo.git(&["switch", "--create", "feature/topic-a"])?;
    repo.commit("src/app.txt", "app v2\n", "feat: carry on with the app")?;
    repo.git(&["push", "origin", "feature/topic-a"])?;
    repo.git(&["switch", "main"])?;
    // A tag on both sides, pushed before the hook goes in: the delete row
    // is offered only where the remote holds the name (`tag-refused`).
    repo.git(&["tag", "v1.0"])?;
    repo.git(&["push", "origin", "refs/tags/v1.0"])?;

    // The words follow the ref, as GitHub's do (`Protected tag` /
    // `Protected branch`): the report quotes them as they came. The refs
    // arrive on stdin as `<old> <new> <ref>`.
    install_hook(
        &repo.root.join("origin.git").join("hooks"),
        "pre-receive",
        "#!/bin/sh\n\
         while read -r old new ref; do\n\
         case \"$ref\" in\n\
         refs/tags/*) kind=tag ;;\n\
         *) kind=branch ;;\n\
         esac\n\
         echo \"error: GH006: Protected $kind update failed for $ref.\" >&2\n\
         echo \"error: Cannot delete a protected $kind\" >&2\n\
         done\n\
         exit 1\n",
    )
}

/// Every shape a remote branch and the branches naming it as their
/// upstream fold and wear the cloud on the graph by
/// (`RemoteBranches::folded_counterpart` / `level_counterpart`), each case
/// on rows of its own whose subjects name it — numbered as
/// `refs::tests::upstream_cases`, case 1 the top row. One branch naming
/// it: under its name (1) or another (2), level with it, or apart (3).
/// Two: both level, one under its name (4); the one under its name apart,
/// the other level — `main` behind, `investigate` out in a worktree, as
/// `worktree add -b` from `origin/main` leaves it (5); both level, neither
/// under its name (6); the one under its name level, the other apart (7);
/// both apart (8). And a branch measured against a branch here on its own
/// row (9): what the chip card's line says of an upstream that is a row of
/// the card (`RowHoverHost.mateOf`). `main` is checked out at the bottom
/// row.
pub(super) fn upstream_shapes(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# demo\n", "start")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    repo.git(&["switch", "--create", "chain"])?;
    // Oldest first, so case 1 is the top row.
    let mut step = 0;
    let mut commit = |repo: &mut DemoRepo, subject: &str| {
        step += 1;
        repo.commit(&format!("steps/{step}.txt"), "step\n", subject)
    };
    let publish = |repo: &mut DemoRepo, name: &str| {
        repo.git(&["push", "origin", &format!("HEAD:refs/heads/{name}")])
    };
    let track = |repo: &mut DemoRepo, name: &str, upstream: &str| {
        repo.git(&["branch", "--no-track", name])?;
        repo.git(&[
            "branch",
            &format!("--set-upstream-to=origin/{upstream}"),
            name,
        ])
    };

    commit(repo, "case 9: stack on base-here, a branch here")?;
    repo.git(&["branch", "base-here"])?;
    repo.git(&["branch", "--track", "stack", "base-here"])?;

    commit(repo, "case 8: origin/far")?;
    publish(repo, "far")?;
    commit(repo, "case 8: far-a, one past origin/far")?;
    track(repo, "far-a", "far")?;
    commit(repo, "case 8: far-b, two past origin/far")?;
    track(repo, "far-b", "far")?;

    commit(repo, "case 7: next on origin/next")?;
    publish(repo, "next")?;
    track(repo, "next", "next")?;
    commit(repo, "case 7: next-work, one past origin/next")?;
    track(repo, "next-work", "next")?;

    commit(repo, "case 6: topic-a and topic-b on origin/base")?;
    publish(repo, "base")?;
    track(repo, "topic-a", "base")?;
    track(repo, "topic-b", "base")?;

    commit(repo, "case 5: investigate on origin/main, main behind")?;
    publish(repo, "main")?;
    repo.git(&[
        "worktree",
        "add",
        "--track",
        "-b",
        "investigate",
        "../investigate",
        "origin/main",
    ])?;

    commit(repo, "case 4: pair and pair-copy on origin/pair")?;
    publish(repo, "pair")?;
    track(repo, "pair", "pair")?;
    track(repo, "pair-copy", "pair")?;

    commit(repo, "case 3: origin/drift")?;
    publish(repo, "drift")?;
    commit(repo, "case 3: drift, one past origin/drift")?;
    track(repo, "drift", "drift")?;

    commit(repo, "case 2: mine on origin/theirs")?;
    publish(repo, "theirs")?;
    track(repo, "mine", "theirs")?;

    commit(repo, "case 1: solo on origin/solo")?;
    publish(repo, "solo")?;
    track(repo, "solo", "solo")?;

    repo.git(&["switch", "main"])?;
    repo.git(&["branch", "--delete", "--force", "chain"])?;
    Ok(())
}
