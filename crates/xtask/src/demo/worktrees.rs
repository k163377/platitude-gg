//! The preset for the WORKTREES section: every annotation `git worktree
//! list` can put on an entry, in one repository.

use super::repo::{DemoRepo, file_url, output_of};

/// Builds `preset` if it is one of this module's; `None` for the rest
/// (`super::presets::build`).
pub(super) fn build(preset: &str, repo: &mut DemoRepo) -> Option<Result<(), String>> {
    let made = match preset {
        "worktrees" => worktrees(repo),
        "longnames" => long_names(repo),
        "panel" => panel(repo),
        "carried" => carried(repo),
        "carried-many" => carried_many(repo),
        "carried-clashing" => carried_clashing(repo),
        "carried-conflicted" => carried_conflicted(repo),
        "worktree-detached" => worktree_detached(repo),
        "worktree-taken" => worktree_taken(repo),
        "worktree-picking" => worktree_picking(repo),
        "worktree-loose" => worktree_loose(repo),
        "nested-worktree" => nested_worktree(repo),
        "tracked-elsewhere" => tracked_elsewhere(repo),
        "worktree-places" => worktree_places(repo),
        _ => return None,
    };
    Some(made)
}

/// Other worktrees with something uncommitted in them, so the rows
/// they draw on the graph have something to say. Its own preset because
/// `worktrees` keeps its worktrees clean: a carried row in the graph would
/// move every row number its verbs address.
///
/// A worktree of each shape the row draws: standing where this window stands
/// (its row goes above the stash on the same commit), on a branch further
/// down the history, and clean (no row at all). The dirt differs so the
/// tallies do too.
pub(super) fn carried(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA repository whose other worktrees are holding work.\n",
        "docs: start the readme",
    )?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.git(&["switch", "--create", "feature/topic-a"])?;
    repo.commit("src/topic.txt", "topic draft\n", "feat: draft the topic")?;
    repo.git(&["switch", "main"])?;
    repo.commit("docs/guide.md", "guide v1\n", "docs: add a guide")?;

    // A stash on HEAD: the rows of the worktrees standing here go above it.
    repo.write("scratch.txt", "experiment\n")?;
    repo.git(&["stash", "push", "--include-untracked", "-m", "experiment"])?;

    // Standing where this window stands, holding two untracked files —
    // two so the pane's arrows have somewhere to step (`carried-read`).
    repo.git(&["worktree", "add", "-b", "side/here", "../here"])?;
    let here = repo.root.join("here");
    std::fs::write(here.join("jotted.txt"), "another note over here\n")
        .map_err(|e| format!("writing jotted.txt: {e}"))?;
    std::fs::write(here.join("notes.txt"), "jotted over here\n")
        .map_err(|e| format!("writing notes.txt: {e}"))?;

    // Further down the history, holding one path staged and then written
    // again: the pane shows it as one row, since nothing here can move
    // that worktree's index (`Kinds::folded`, `Bucket::Whole`).
    repo.git(&["worktree", "add", "../topic", "feature/topic-a"])?;
    let topic = repo.root.join("topic");
    std::fs::write(topic.join("src/topic.txt"), "topic redrafted\n")
        .map_err(|e| format!("writing topic.txt: {e}"))?;
    repo.git_at(&topic, &["add", "--", "src/topic.txt"])?;
    std::fs::write(topic.join("src/topic.txt"), "topic redrafted, and again\n")
        .map_err(|e| format!("writing topic.txt again: {e}"))?;

    // Clean: a worktree with nothing to say draws no row at all.
    repo.git(&["worktree", "add", "-b", "side/quiet", "../quiet"])?;

    // A name past the right pane's floor in any font, so the band, the
    // block and the diff's own header are read cut on this one
    // (`carried-read` on this worktree).
    repo.git(&[
        "worktree",
        "add",
        "-b",
        "side/an-extremely-long-branch-name-for-the-edge-case",
        "../an-extremely-long-worktree-folder-name-for-the-edge-case",
    ])?;
    let long = repo
        .root
        .join("an-extremely-long-worktree-folder-name-for-the-edge-case");
    std::fs::write(long.join("docs/guide.md"), "guide, rewritten over there\n")
        .map_err(|e| format!("writing the long worktree's guide: {e}"))?;

    // This window's own tree, so its row stands too and the two can be
    // told apart by the name only one of them wears.
    repo.write("docs/guide.md", "guide v2\n")?;
    Ok(())
}

/// How many more untracked files `carried-many` leaves in `../here`.
const CARRIED_MANY: usize = 40;

/// `carried`, with `here` holding forty more untracked files, so the pane
/// reading it overflows (`middle-hand carried`). Its own preset because
/// `carried`'s verbs read its counts.
fn carried_many(repo: &mut DemoRepo) -> Result<(), String> {
    carried(repo)?;
    let here = repo.root.join("here");
    for n in 0..CARRIED_MANY {
        let name = format!("scrap_{n:02}.txt");
        std::fs::write(here.join(&name), format!("scrap {n:02}\n"))
            .map_err(|e| format!("writing {name}: {e}"))?;
    }
    Ok(())
}

/// The same worktrees, over a clean tree and a branch whose one commit lands
/// on the line this one just moved (`wip-landing-stopped`). A replay is
/// refused over uncommitted work, so the tree starts clean and the stop's
/// conflicts dirty it.
fn carried_clashing(repo: &mut DemoRepo) -> Result<(), String> {
    carried(repo)?;
    repo.commit(
        "docs/guide.md",
        "guide v2\n",
        "docs: take the guide further",
    )?;
    repo.git(&["switch", "--create", "side/clash", "HEAD~1"])?;
    repo.commit(
        "docs/guide.md",
        "guide, the side's way\n",
        "docs: the side's guide",
    )?;
    repo.git(&["switch", "main"])?;

    // A worktree standing where the replay stops, holding work of its own:
    // the walk hands a carried row out at its worktree's commit
    // (`session::rows::CarriedRows::take_for`) and the replay leaves this
    // window detached there, so this row leads the held-back pass. Without
    // it the pass leads with an ordinary commit, which reads correctly
    // anyway, and the run would pass without asking. Holding the branch
    // the replay names is fine: git rebases onto it without a checkout
    // here.
    repo.git(&["worktree", "add", "../clashing", "side/clash"])?;
    let clashing = repo.root.join("clashing");
    std::fs::write(clashing.join("scratch.txt"), "held over on the side\n")
        .map_err(|e| format!("writing the clashing worktree's scratch: {e}"))?;
    Ok(())
}

/// `carried`, with a merge stopped on conflicts in `../here`: its row still
/// draws, and its work cannot be applied here — which side of the conflict
/// to bring is not decided (`carried-menu here`, デザイン規約 §別の worktree
/// を読む). The stop is proved by `MERGE_HEAD` in that worktree's own git
/// directory, as `DemoRepo::git_expecting_stop` proves one here.
fn carried_conflicted(repo: &mut DemoRepo) -> Result<(), String> {
    carried(repo)?;
    let here = repo.root.join("here");
    for (switch, way) in [
        (["switch", "--create", "side/clash"].as_slice(), "one way"),
        (["switch", "side/here"].as_slice(), "the other way"),
    ] {
        repo.git_at(&here, switch)?;
        std::fs::write(here.join("docs/guide.md"), format!("guide, {way}\n"))
            .map_err(|e| format!("writing the here worktree's guide: {e}"))?;
        repo.git_at(&here, &["add", "--", "docs/guide.md"])?;
        repo.git_at(&here, &["commit", "-m", &format!("docs: the guide {way}")])?;
    }
    output_of(&mut repo.command(&here, &["merge", "--no-edit", "side/clash"]))?;
    if !repo.work.join(".git/worktrees/here/MERGE_HEAD").exists() {
        return Err("the merge in ../here was expected to stop on its conflict".to_string());
    }
    Ok(())
}

/// One worktree in each state git can report: linked, detached, detached
/// and locked, locked with and without a reason, and one whose folder is
/// gone (`prunable`). This window opens the main checkout, so that row
/// wears the current mark.
///
/// The graph reads the same list — a green frame on a held branch, a
/// branchless worktree's folder name in one, a padlock for a lock
/// (デザイン規約 §ref の種別) — so each is on a row here.
///
/// `feature/topic-a` is out in `topic`, and git refuses `switch` and
/// `branch --delete` for a branch another worktree holds, so its BRANCHES
/// row is the one the menu has to answer for.
fn worktrees(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA repository with several worktrees.\n",
        "docs: start the readme",
    )?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.git(&["tag", "v0.1"])?;
    repo.commit("src/lib.txt", "lib v1\n", "feat: add the library")?;

    // A branch with history of its own, so the row leads somewhere.
    repo.git(&["switch", "--create", "feature/topic-a"])?;
    repo.commit("src/topic.txt", "topic draft\n", "feat: draft the topic")?;
    repo.git(&["switch", "main"])?;
    repo.commit("docs/guide.md", "guide v1\n", "docs: add a guide")?;

    // Ordinary: a second checkout of a branch this one is not on.
    repo.git(&["worktree", "add", "../topic", "feature/topic-a"])?;
    // A second, branchless worktree where the first stands: two green records
    // on one row, the one shape that repeats the front card's colour
    // (`RefChipStack.sheets`).
    // Named to sort after `topic`, so the rows the verbs address by number
    // stay put.
    repo.git(&[
        "worktree",
        "add",
        "--detach",
        "../topic-twin",
        "feature/topic-a",
    ])?;
    // Detached: no branch to name on the right of the row.
    repo.git(&["worktree", "add", "--detach", "../detached", "v0.1"])?;
    // Detached and locked: a name of its own with a padlock beside it, on
    // a commit nothing else names. Named to sort between `topic` and the
    // long one, so row numbers stay put.
    repo.git(&["worktree", "add", "--detach", "../vaulted", "main~1"])?;
    repo.git(&[
        "worktree",
        "lock",
        "--reason",
        "kept for the audit",
        "../vaulted",
    ])?;
    repo.git(&["worktree", "add", "-b", "hotfix/urgent", "../hotfix"])?;
    repo.git(&[
        "worktree",
        "lock",
        "--reason",
        "release run is using this checkout",
        "../hotfix",
    ])?;
    repo.git(&["worktree", "add", "-b", "spike/idea", "../spike"])?;
    repo.git(&["worktree", "lock", "../spike"])?;
    // Listed, but the folder it names is gone: `git worktree prune`
    // would drop it, and opening it can only fail.
    repo.git(&["worktree", "add", "-b", "gone/branch", "../gone"])?;
    let gone = repo.root.join("gone");
    std::fs::remove_dir_all(&gone).map_err(|e| format!("removing {}: {e}", gone.display()))?;
    // A folder and a branch both past the pane, on a row with a mark: the
    // seat, the elided name and the branch share the narrowest sidebar
    // (180) without overlapping. Named to sort last, so row numbers stay
    // put.
    repo.git(&[
        "worktree",
        "add",
        "-b",
        "release/2026-08-candidate-with-a-very-long-name",
        "../very-long-folder-name-for-a-release-candidate",
    ])?;
    repo.git(&[
        "worktree",
        "lock",
        "--reason",
        "held by the release run on the build machine, which is a reason long enough to run past any pane",
        "../very-long-folder-name-for-a-release-candidate",
    ])?;

    Ok(())
}

/// A branch that reads a remote and is checked out somewhere else: the
/// one shape in which a REMOTES row opens on all three of its lines — the
/// reading's own name, the branch measured against it, and the worktree
/// holding that branch (デザイン規約 §左メニューの所作). No other preset
/// holds a branch that tracks a remote in a second worktree. The commit made in the
/// worktree gives the line a count; a branch level with its reading draws none.
fn tracked_elsewhere(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA branch read from a remote and held by another worktree.\n",
        "docs: start the readme",
    )?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;

    repo.git(&["switch", "--create", "feature/topic-a"])?;
    repo.commit("src/topic.txt", "topic draft\n", "feat: draft the topic")?;
    repo.git(&["push", "--set-upstream", "origin", "feature/topic-a"])?;
    repo.git(&["switch", "main"])?;

    // Out in a worktree of its own, and one commit past what the remote
    // holds.
    repo.git(&["worktree", "add", "../topic", "feature/topic-a"])?;
    let topic = repo.root.join("topic");
    std::fs::write(topic.join("src/topic.txt"), "topic ready\n")
        .map_err(|e| format!("writing topic.txt: {e}"))?;
    repo.git_at(&topic, &["add", "--", "src/topic.txt"])?;
    repo.git_at(&topic, &["commit", "-m", "feat: finish the topic"])?;
    Ok(())
}

/// A worktree standing where no ref reaches: detached, with a commit
/// made in it, which is in the graph only because the walk names it
/// (`session::walk::WalkInputs::starts`) — `git log` reads only its own
/// tree's HEAD. Small, so the one row with no ref is easy to find.
fn worktree_detached(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nOne worktree is off on its own.\n",
        "docs: start the readme",
    )?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.commit("src/app.txt", "app v2\n", "feat: grow the app")?;

    // From here only the worktree listing names that commit.
    repo.git(&["worktree", "add", "--detach", "../spike"])?;
    let spike = repo.root.join("spike");
    std::fs::write(spike.join("idea.txt"), "an idea nobody named yet\n")
        .map_err(|e| format!("writing the spike's file: {e}"))?;
    repo.git_at(&spike, &["add", "idea.txt"])?;
    repo.git_at(
        &spike,
        &["commit", "-m", "spike: try the idea in a detached checkout"],
    )?;
    Ok(())
}

/// A worktree on no branch whose folder's name a branch already has: the
/// double-click on its chip cannot switch it to a new branch under that
/// name, so the bar over the graph asks for another
/// (`WorktreeBranchFlow`). Row 1 is the worktree's alone, row 2 the
/// branch's, so the clash is in view.
fn worktree_taken(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA worktree named as a branch.\n",
        "docs: start the readme",
    )?;
    repo.git(&["branch", "spike"])?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.commit("src/app.txt", "app v2\n", "feat: grow the app")?;
    repo.git(&["worktree", "add", "--detach", "../spike", "HEAD~1"])?;
    Ok(())
}

/// A worktree on no branch with a cherry-pick stopped in it on a conflict:
/// no branch it lands back on, and no `switch` git takes there while the
/// pick stands (`cannot switch branch while cherry-picking`). The road
/// into it makes no branch, asks for no name — a branch already has its
/// folder's, which would otherwise raise the question — and lands on the
/// pick's ways out (`WorktreeBranchFlow`). Row 1 is the worktree's alone.
fn worktree_picking(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA worktree stopped in a cherry-pick.\n",
        "docs: start the readme",
    )?;
    repo.git(&["branch", "picking"])?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.commit("src/app.txt", "app v2\n", "feat: grow the app")?;
    repo.git(&["worktree", "add", "--detach", "../picking", "HEAD~1"])?;
    let picking = repo.root.join("picking");
    std::fs::write(picking.join("src/app.txt"), "app here\n")
        .map_err(|e| format!("writing the picking worktree's file: {e}"))?;
    repo.git_at(&picking, &["commit", "-am", "feat: change the app here"])?;
    output_of(&mut repo.command(&picking, &["cherry-pick", "main"]))?;
    let marker = repo.work.join(".git/worktrees/picking/CHERRY_PICK_HEAD");
    if !marker.exists() {
        return Err(
            "the cherry-pick in ../picking was expected to stop, but none is standing".into(),
        );
    }
    Ok(())
}

/// Every worktree on no branch, the window in a linked one (`repo`). The
/// repository's own (`trunk`) stands beside it under a name a branch
/// already has, so the double-click on it asks for another, the house mark
/// ahead of it (`WorktreeBranchFlow`); no branch has `idle`'s, so that one
/// is entered unasked. Something is staged where the window stands, and a
/// `pre-commit` hook holds its commit as `slowhook`'s does: until it is let
/// go, a new branch's door there waits, whichever worktree the tab goes to.
/// Row 0 is that uncommitted work, row 2 `trunk`'s alone and row 3 `idle`'s.
fn worktree_loose(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nEvery worktree here is on no branch.\n",
        "docs: start the readme",
    )?;
    repo.git(&["branch", "trunk"])?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.commit("src/app.txt", "app v2\n", "feat: grow the app")?;
    repo.commit("src/app.txt", "app v3\n", "feat: finish the app")?;

    // The folder the window opens becomes a worktree of the repository
    // built in it, which moves beside.
    let trunk = repo.root.join("trunk");
    std::fs::rename(&repo.work, &trunk)
        .map_err(|e| format!("moving the repository to {}: {e}", trunk.display()))?;
    let window = repo.work.to_string_lossy().into_owned();
    for args in [
        ["switch", "--detach", "main~1"].as_slice(),
        &["worktree", "add", "--detach", "../idle", "main~2"],
        &["worktree", "add", "--detach", &window, "main"],
    ] {
        repo.git_at(&trunk, args)?;
    }

    repo.write("held.txt", "held by the hook\n")?;
    repo.git(&["add", "--", "held.txt"])?;
    super::remote::install_hook(
        &trunk.join(".git").join("hooks"),
        "pre-commit",
        &crate::verify::held_until_let_go(2),
    )
}

/// Where new worktrees would go, with something already in the way
/// of two of them — what the rows that make a worktree warn of before the
/// press (`worktrees::new_worktree_path`: `repo.worktrees/<branch>`).
/// `feature/free` has its folder to itself; `feature/blocked`'s holds a
/// file somebody left there; and git still lists a worktree at
/// `fix/listed`'s, whose folder was taken away by hand. One more branch
/// has a free folder too long for the menu row, which the hover gives back.
/// And `fix/rebasing` is held by a worktree of its own stopped part-way
/// through a rebase, which the list shows detached: git still refuses to
/// check the branch out anywhere else (`is already used by worktree at`).
fn worktree_places(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA repository with places for new worktrees.\n",
        "docs: start the readme",
    )?;
    repo.git(&["branch", "feature/a-name-long-enough-to-cut-its-folder"])?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.git(&["branch", "feature/blocked"])?;
    repo.git(&["branch", "fix/listed"])?;
    repo.commit("src/lib.txt", "lib v1\n", "feat: add the library")?;
    repo.git(&["branch", "feature/free"])?;
    repo.git(&["branch", "fix/rebasing"])?;
    repo.commit("docs/guide.md", "guide v1\n", "docs: add a guide")?;

    // Beside the places rather than in one, so the only thing in the way
    // of `fix/rebasing` is the rebase holding it.
    repo.git(&["worktree", "add", "../rebasing", "fix/rebasing"])?;
    let rebasing = repo.root.join("rebasing");
    output_of(&mut repo.command(&rebasing, &["rebase", "--exec", "exit 1", "HEAD~1"]))?;
    let marker = repo.work.join(".git/worktrees/rebasing/rebase-merge");
    if !marker.exists() {
        return Err("the rebase in ../rebasing was expected to stop, but none is standing".into());
    }

    let places = repo.root.join("repo.worktrees");
    let blocked = places.join("feature-blocked");
    std::fs::create_dir_all(&blocked).map_err(|e| format!("making {}: {e}", blocked.display()))?;
    std::fs::write(blocked.join("notes.txt"), "left here by hand\n")
        .map_err(|e| format!("writing the blocked folder's file: {e}"))?;
    repo.git(&[
        "worktree",
        "add",
        "--detach",
        "../repo.worktrees/fix-listed",
    ])?;
    let listed = places.join("fix-listed");
    std::fs::remove_dir_all(&listed).map_err(|e| format!("removing {}: {e}", listed.display()))?;
    Ok(())
}

/// Where [`nested_worktree`] puts its linked worktree, under the preset's
/// root. Shared with `verify::repos`, which opens the run at it rather
/// than at the path `demo::create` answers with.
pub const NESTED_WORKTREE: &str = "worktrees/nested";

/// One linked worktree a level below the root, the way gathered
/// worktrees are kept (`.claude/worktrees/<letter>` in this tree). The
/// nesting is the point: for a sibling worktree the folder above it and
/// the folder above the repository are the same, so a picker run could
/// not say which it was pointed at (`open-picker worktree`).
fn nested_worktree(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA repository whose worktree is kept below it.\n",
        "docs: start the readme",
    )?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.commit("src/lib.txt", "lib v1\n", "feat: add the library")?;
    repo.git(&[
        "worktree",
        "add",
        "-b",
        "side/nested",
        &format!("../{NESTED_WORKTREE}"),
    ])?;
    Ok(())
}

/// The branch [`long_names`] stands on. Long enough, on its own line,
/// that the panel's actions give their words up at a width over the
/// window's floor on both platforms' fonts (`band-actions`,
/// `band-actions-fold`).
const LONG_BRANCH: &str = "release/2026-08-candidate-with-a-very-long-branch-name-for-the-panel";

/// Every name the operation panel writes, long enough to be cut, so the
/// order it gives them up in and the shapes its actions take can be
/// photographed at widths a window can be dragged to — short names never
/// run the panel short. The history is the shortest that still gives the
/// branch an upstream, a remote that has moved on, and a worktree. The
/// branch's own line is what the panel pays for (the upstream goes under
/// it, `OpsPicker`), hence [`LONG_BRANCH`].
fn long_names(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nEvery name in the panel, long.\n",
        "docs: start the readme",
    )?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.add_origin()?;
    repo.git(&["switch", "--create", LONG_BRANCH])?;
    repo.commit(
        "src/release.txt",
        "release v1\n",
        "feat: prepare the release",
    )?;
    repo.git(&["push", "--set-upstream", "origin", LONG_BRANCH])?;
    // The remote moves on from a clone, unfetched here: with the commit
    // below, one each way, and a push git will not send.
    let seeder = repo.root.join("seeder");
    let url = file_url(&repo.root.join("origin.git"));
    let root = repo.root.clone();
    repo.git_at(&root, &["clone", &url, "seeder"])?;
    for (key, value) in [
        ("user.name", "Away Colleague"),
        ("user.email", "away@example.com"),
    ] {
        repo.git_at(&seeder.clone(), &["config", key, value])?;
    }
    repo.git_at(&seeder.clone(), &["switch", LONG_BRANCH])?;
    std::fs::write(seeder.join("src/release.txt"), "release v1\nremote work\n")
        .map_err(|e| e.to_string())?;
    repo.git_at(&seeder.clone(), &["add", "--", "src/release.txt"])?;
    repo.git_at(
        &seeder.clone(),
        &["commit", "-m", "feat: pushed while you slept"],
    )?;
    repo.git_at(&seeder.clone(), &["push"])?;
    // One commit the remote has not got, so the counts stand beside the
    // name and give way with it.
    repo.commit(
        "src/release.txt",
        "release v2\n",
        "feat: finish the release",
    )?;
    // …and a worktree with a name of its own, which the panel writes after
    // the repository's as one run.
    repo.git(&[
        "worktree",
        "add",
        "-b",
        "side/long-lived-integration-branch",
        "../a-very-long-linked-worktree-folder-name",
    ])?;
    Ok(())
}

/// The operation panel's two cards with something in every column — the
/// shape a repository being worked in gives them, where [`worktrees`]
/// gives the worktrees' states one at a time.
///
/// Every kind of row the branch card has: a folder of two (`topic/`), a
/// lone branch (`rig`), one parted from its remote (`feature/tracked`,
/// one each way — the counts and the cloud), and two out in other
/// worktrees (`worktree-a`, `worktree-b` — the tree mark). The current
/// branch is two ahead of its reading, whose name is longer, so the counts
/// are set against the end of the panel's longer second line.
/// `worktree-b`'s worktree is locked, so the worktrees' card has a row
/// with a mark in its seat beside one without.
fn panel(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA repository being worked in.\n",
        "docs: start the readme",
    )?;
    repo.commit("src/app.txt", "app v1\n", "feat: add the app")?;
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    repo.git(&["branch", "topic/competent-benz"])?;
    repo.git(&["branch", "topic/wizardly-ellis"])?;
    repo.git(&["branch", "rig"])?;
    // Pushed, then taken back a step and moved on from there: one commit
    // each side, with nothing fetched to arrange it.
    repo.git(&["switch", "--create", "feature/tracked"])?;
    repo.commit("src/tracked.txt", "tracked v1\n", "feat: track the topic")?;
    repo.git(&["push", "--set-upstream", "origin", "feature/tracked"])?;
    repo.git(&["reset", "--hard", "HEAD~1"])?;
    repo.commit(
        "src/tracked.txt",
        "tracked, the other way\n",
        "feat: track the topic another way",
    )?;
    repo.git(&["switch", "main"])?;
    repo.git(&["worktree", "add", "-b", "worktree-a", "../a"])?;
    repo.git(&["worktree", "add", "-b", "worktree-b", "../b"])?;
    repo.git(&["worktree", "lock", "../b"])?;
    repo.commit("src/app.txt", "app v2\n", "feat: grow the app")?;
    repo.commit("docs/guide.md", "guide v1\n", "docs: add a guide")?;
    Ok(())
}
