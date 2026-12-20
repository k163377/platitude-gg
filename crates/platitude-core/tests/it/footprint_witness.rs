//! The witness outside the footprints the writes name (`footprint::Footprint`,
//! each write's arm in `session::writes`): each write is shot in a throwaway repository, what actually moved is measured
//! before and after — refs, the repository's config, the stash list, the
//! worktree list, each remote's tags as `ls-remote` answers, the index and
//! the tree's status, the operation stopped — and every moved thing is read
//! as the reliance a reader of it holds. The footprint the session named at
//! the ask has to meet each one.
//!
//! The other side is held on the same shot, for a write of each kind of
//! thing (`leaves`): the readers of what it cannot move — another branch's
//! tip, another remote-tracking ref, a tag, the stash, the tree — which its
//! footprint has to leave be ([`left_alone`]). A footprint widened to be on
//! the safe side still meets everything it moved, and holds back presses the
//! write has nothing to do with: only this side goes red for it.
//!
//! Both sides are held once more as another worktree of the repository
//! reads the write (`Footprint::elsewhere`), for the press that goes to the
//! worktree a branch is out in: what `worktree list` says of which worktree
//! has which branch out.
//!
//! A reader's reliance is built the way the menu's rows build theirs: a
//! branch's config is read with the upstream the branch had at the ask, so
//! its reliance names that upstream's anchor (`Tracking`) as well — the
//! relation a write named only by its arguments reaches the branch
//! through. Not the upstream the write leaves: that relation is the
//! write's own doing, which only naming the branch's config says.

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;

use platitude_core::OperationKind;
use platitude_core::branch::{CheckoutTarget, ResetMode};
use platitude_core::commit::CommitOptions;
use platitude_core::conflict::Side;
use platitude_core::footprint::{Footprint, HeadThere, Reliance, Scope};
use platitude_core::integrate::StopSeen;
use platitude_core::remote::{PushForce, PushSpec};
use platitude_core::session::{
    ElsewhereWrite, FarTagWrite, HistoryWrite, NameWrite, RemoteWrite, SessionEvent, StashWrite,
    TreeWrite, Write,
};
use platitude_core::stage::DiscardSide;
use platitude_core::stash::PushOptions;
use platitude_core::worktrees::WorktreeOn;

use crate::support::remote::{far, far_tag, moved_over_there, origin_and_clone, row};
use crate::support::session::{opened, write_answer, write_settled};
use crate::support::{TestRepo, oid};

/// The origin and the clone a write is shot in.
///
/// The clone: `main` tracking `origin/main`; `topic` pushed and tracked,
/// `copy` tracking the same name; `side` local only; `v1` here and over
/// there, `v2` here only; one stash entry.
struct Scene {
    bare: TestRepo,
    work: TestRepo,
}

fn scene() -> Scene {
    let (bare, mut work) = origin_and_clone();
    work.git(&["branch", "--set-upstream-to=origin/main", "main"]);
    work.git(&["switch", "-c", "topic"]);
    work.commit_file("topic.txt", "ours\n", "our work");
    work.git(&["push", "-u", "origin", "topic"]);
    work.git(&["switch", "main"]);
    work.git(&["branch", "--track", "copy", "origin/topic"]);
    work.git(&["branch", "side"]);
    work.git(&["tag", "v1"]);
    work.git(&["push", "origin", "v1"]);
    work.git(&["tag", "v2"]);
    work.write_file("a.txt", "kept aside\n");
    work.git(&["stash", "push", "-m", "aside"]);
    Scene { bare, work }
}

impl Seen {
    /// Where each worktree is and the branch it has out, this one's first.
    fn branches_out(&self) -> Vec<&str> {
        std::iter::once(&self.own_worktree)
            .chain(&self.worktrees)
            .flat_map(|entry| entry.lines())
            .filter(|line| line.starts_with("worktree ") || line.starts_with("branch "))
            .collect()
    }
}

impl Scene {
    fn tip(&mut self, rev: &str) -> platitude_core::Oid {
        oid(&self.work.git(&["rev-parse", rev]))
    }
}

/// What a write can move, as git reads it back.
#[derive(Debug, PartialEq)]
struct Seen {
    refs: BTreeMap<String, String>,
    /// Each local branch's upstream, as its full ref.
    upstreams: BTreeMap<String, String>,
    config: BTreeMap<String, Vec<String>>,
    stash: String,
    /// This worktree's entry is its HEAD — the tree's; the others are the
    /// worktree list's.
    own_worktree: String,
    worktrees: Vec<String>,
    /// Each remote's tags, by name, as `ls-remote` answers them; `None`
    /// for a remote that does not answer.
    far_tags: BTreeMap<String, Option<BTreeMap<String, String>>>,
    tree: Vec<String>,
    /// The index's entries (`ls-files --stage`): a switch over a clean tree
    /// moves them and leaves the status as clean.
    index: String,
    /// The marks of an operation stopped, by name, that stand in the git
    /// directory.
    operation: Vec<String>,
    /// Where HEAD stands: the status's `# branch.oid` / `# branch.head`.
    head_at: Vec<String>,
    head: String,
}

fn seen(work: &mut TestRepo) -> Seen {
    let refs = work
        .git(&["for-each-ref", "--format=%(refname) %(objectname)"])
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(name, _)| *name != "refs/stash")
        .map(|(name, tip)| (name.to_string(), tip.to_string()))
        .collect();
    let upstreams = work
        .git(&[
            "for-each-ref",
            "--format=%(refname:lstrip=2) %(upstream)",
            "refs/heads",
        ])
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(_, upstream)| !upstream.is_empty())
        .map(|(branch, upstream)| (branch.to_string(), upstream.to_string()))
        .collect();
    let mut config: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in work.git(&["config", "--local", "--list"]).lines() {
        let (key, value) = line.split_once('=').unwrap_or((line, ""));
        config
            .entry(key.to_string())
            .or_default()
            .push(value.to_string());
    }
    let stash = work.git(&["stash", "list", "--format=%H %gs"]);
    let mut worktrees: Vec<String> = work
        .git(&["worktree", "list", "--porcelain"])
        .split("\n\n")
        .map(str::to_string)
        .collect();
    let own_worktree = worktrees.remove(0);
    let remotes = work.git(&["remote"]);
    let far_tags = remotes
        .lines()
        .map(|remote| {
            let path = work.path.clone();
            let out = work.git_attempt(&path, &["ls-remote", "--tags", remote]);
            let answer = out.status.success().then(|| {
                let mut tags: BTreeMap<String, String> = BTreeMap::new();
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    let Some((tip, name)) = line.split_once('\t') else {
                        continue;
                    };
                    let name = name.strip_prefix("refs/tags/").unwrap_or(name);
                    let name = name.strip_suffix("^{}").unwrap_or(name);
                    tags.entry(name.to_string()).or_default().push_str(tip);
                }
                tags
            });
            (remote.to_string(), answer)
        })
        .collect();
    // The tree's own lines apart from HEAD's; the compare lines
    // (`# branch.upstream` / `# branch.ab`) are HEAD's branch's, read
    // through its refs.
    let status = work.git(&[
        "status",
        "--porcelain=v2",
        "--branch",
        "--untracked-files=all",
    ]);
    let (head_at, tree): (Vec<String>, Vec<String>) = status
        .lines()
        .filter(|line| !line.starts_with("# branch.upstream") && !line.starts_with("# branch.ab"))
        .map(str::to_string)
        .partition(|line| line.starts_with("# branch."));
    let path = work.path.clone();
    let head = work.git_attempt(&path, &["symbolic-ref", "-q", "--short", "HEAD"]);
    let head = String::from_utf8_lossy(&head.stdout).trim().to_string();
    let index = work.git(&["ls-files", "--stage"]);
    let git_dir = std::path::PathBuf::from(work.git(&["rev-parse", "--absolute-git-dir"]).trim());
    let operation = [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "REBASE_HEAD",
        "BISECT_LOG",
        "sequencer",
        "rebase-merge",
        "rebase-apply",
    ]
    .into_iter()
    .filter(|mark| git_dir.join(mark).exists())
    .map(str::to_string)
    .collect();
    Seen {
        refs,
        upstreams,
        config,
        stash,
        own_worktree,
        worktrees,
        far_tags,
        tree,
        index,
        operation,
        head_at,
        head,
    }
}

/// The scope of the remote-tracking ref git names in full (`refs/remotes/...`).
fn tracking(full: &str) -> Scope {
    let short = full
        .strip_prefix("refs/remotes/")
        .expect("a remote-tracking ref");
    Scope::Tracking(platitude_core::remote::TrackingRef::listed(short))
}

/// The reliance a reader of where a branch stands holds: its ref, and
/// where HEAD stands where it is HEAD's branch.
fn tip_reader(name: &str, before: &Seen) -> Reliance {
    let head = (!before.head.is_empty()).then_some(before.head.as_str());
    Reliance::nothing().branch(name, head)
}

/// The reliance a reader of what a branch is set to holds: its
/// configuration, HEAD's where it is HEAD's branch, and the anchor of the
/// upstream it had at the ask — a remote branch's delete untracks it
/// through that.
fn config_reader(name: &str, before: &Seen) -> Reliance {
    let head = (!before.head.is_empty()).then_some(before.head.as_str());
    let reliance = Reliance::nothing().branch_config(name, head);
    match before.upstreams.get(name) {
        Some(upstream) => match upstream.strip_prefix("refs/heads/") {
            Some(local) => reliance.branch(local, head),
            None => reliance.on(tracking(upstream)),
        },
        None => reliance,
    }
}

/// Every moved thing, named, with the reliance a reader of it holds.
fn moved(before: &Seen, after: &Seen) -> Vec<(String, Reliance)> {
    let mut out = Vec::new();
    for name in changed_keys(&before.refs, &after.refs) {
        // The discard record's one reader is the restore band, which waits
        // on every write out whatever its footprint.
        if name.starts_with("refs/pgg/") {
            continue;
        }
        let reliance = if let Some(branch) = name.strip_prefix("refs/heads/") {
            tip_reader(branch, before)
        } else if name.starts_with("refs/remotes/") {
            // One that came or moved may put a commit on a remote: the
            // `already pushed` warnings read that (`Scope::Published`).
            let reliance = Reliance::nothing().on(tracking(&name));
            if after.refs.contains_key(&name) {
                out.push((
                    format!("{name} published"),
                    Reliance::nothing().on(Scope::Published),
                ));
            }
            reliance
        } else if let Some(tag) = name.strip_prefix("refs/tags/") {
            Reliance::nothing().on(Scope::Tag(tag.to_string()))
        } else {
            panic!("a ref no scope names moved: {name}")
        };
        out.push((name, reliance));
    }
    for key in changed_keys(&before.config, &after.config) {
        let reliance = if let Some(rest) = key.strip_prefix("branch.") {
            let (branch, _) = rest.rsplit_once('.').expect("branch.<name>.<key>");
            config_reader(branch, before)
        } else if key.starts_with("remote.") || key == "checkout.defaultremote" {
            Reliance::nothing().on(Scope::Remotes)
        } else if key == "merge.tool" || key.starts_with("mergetool.") {
            Reliance::nothing().on(Scope::ToolConfig)
        } else {
            panic!("a config key no scope names moved: {key}")
        };
        out.push((format!("config {key}"), reliance));
    }
    if before.stash != after.stash {
        // An entry gone, or kept under other words (a rename), is read by a
        // row on it (`Scope::StashEntry`); one come, or the same entries
        // reordered, by what reads the list.
        let entries = |listed: &str| -> std::collections::BTreeMap<String, String> {
            listed
                .lines()
                .filter_map(|line| {
                    line.split_once(' ')
                        .map(|(oid, words)| (oid.to_string(), words.to_string()))
                })
                .collect()
        };
        let (was, is) = (entries(&before.stash), entries(&after.stash));
        for (oid, words) in &was {
            if is.get(oid) == Some(words) {
                continue;
            }
            let entry = platitude_core::Oid::from_hex(oid.as_bytes()).expect("an oid");
            out.push((
                format!("stash entry {oid}"),
                Reliance::nothing().on(Scope::StashEntry(entry)),
            ));
        }
        let kept: std::collections::BTreeSet<&String> = was.keys().collect();
        let now: std::collections::BTreeSet<&String> = is.keys().collect();
        if now.difference(&kept).next().is_some() || kept == now {
            out.push(("stash".into(), Reliance::nothing().on(Scope::Stash)));
        }
    }
    if before.worktrees != after.worktrees {
        out.push(("worktrees".into(), Reliance::nothing().on(Scope::Worktrees)));
    }
    for remote in changed_keys(&before.far_tags, &after.far_tags) {
        // A remote that came, went or stopped answering is the remote
        // list's; otherwise each tag that reads otherwise is that tag's.
        match (before.far_tags.get(&remote), after.far_tags.get(&remote)) {
            (Some(Some(was)), Some(Some(is))) => {
                for tag in changed_keys(was, is) {
                    let reliance = Reliance::nothing().on(Scope::far_tag(&remote, &tag));
                    out.push((format!("tag {tag} on {remote}"), reliance));
                }
            }
            _ => out.push((
                format!("tags on {remote}"),
                Reliance::nothing().on(Scope::Remotes),
            )),
        }
    }
    if before.tree != after.tree || before.index != after.index {
        out.push(("tree".into(), Reliance::nothing().on(Scope::Tree)));
    }
    if before.operation != after.operation {
        out.push((
            format!("operation {:?} -> {:?}", before.operation, after.operation),
            Reliance::nothing().on(Scope::Operation),
        ));
    }
    if before.head_at != after.head_at
        || before.head != after.head
        || before.own_worktree != after.own_worktree
    {
        out.push(("HEAD".into(), Reliance::nothing().on(Scope::Head)));
    }
    out
}

fn changed_keys<V: PartialEq>(
    before: &BTreeMap<String, V>,
    after: &BTreeMap<String, V>,
) -> Vec<String> {
    let mut keys: Vec<String> = before
        .keys()
        .chain(after.keys())
        .filter(|key| before.get(*key) != after.get(*key))
        .cloned()
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

/// Shoots the write `ask` builds on the scene `prepare` left, and holds
/// every moved thing to the footprint the session accepted it under, which
/// it answers with.
async fn witness(
    prepare: impl FnOnce(&mut Scene),
    ask: impl FnOnce(&mut Scene) -> Write,
) -> Footprint {
    let mut scene = scene();
    prepare(&mut scene);
    let (sink, session) = opened(&scene.work).await;
    let before = seen(&mut scene.work);

    let write = ask(&mut scene);
    let accepted = session.submit(write).expect("the session is open");
    assert_eq!(
        write_answer(&sink, accepted.id).await,
        None,
        "the write went through"
    );
    write_settled(&sink, accepted.id).await;
    let after = seen(&mut scene.work);
    session.close_and_wait().await;

    assert!(
        !accepted.footprint.is_everything(),
        "a write whose footprint is everything witnesses nothing here"
    );
    held_to(&accepted.footprint, &moved(&before, &after));
    assert!(
        before.branches_out() == after.branches_out()
            || accepted
                .footprint
                .elsewhere(HeadThere::On(&before.head))
                .meets(&Reliance::going_to_worktree()),
        "another worktree's way to a branch moved outside the footprint {:?}: {:?} -> {:?}",
        accepted.footprint.words(),
        before.branches_out(),
        after.branches_out()
    );
    accepted.footprint
}

/// A reader of one thing in the scene, by what a failure names it — HEAD on
/// `main`, as the scene leaves it.
fn reader(what: &str) -> Reliance {
    let on = |scope| Reliance::nothing().on(scope);
    match what {
        "main's tip" => Reliance::nothing().branch("main", Some("main")),
        "side's tip" => Reliance::nothing().branch("side", Some("main")),
        "topic's upstream" => Reliance::nothing().branch_config("topic", Some("main")),
        "where HEAD stands" => Reliance::nothing().head("main"),
        "origin/main" => on(tracking("refs/remotes/origin/main")),
        "origin/topic" => on(tracking("refs/remotes/origin/topic")),
        "a published warning" => on(Scope::Published),
        "tag v1" => on(Scope::Tag("v1".into())),
        "tag v2" => on(Scope::Tag("v2".into())),
        "v1 on origin" => on(Scope::far_tag("origin", "v1")),
        "v2 on origin" => on(Scope::far_tag("origin", "v2")),
        "the stash" => on(Scope::Stash),
        "the tree" => on(Scope::Tree),
        other => panic!("the scene has no reader of {other}"),
    }
}

/// Holds `footprint` off every reader of `apart` ([`reader`]): the write
/// cannot move what they read, so their presses stay pressable under it.
/// The way to `main`'s worktree is pressed in another one, which reads the
/// footprint as from there.
fn left_alone(footprint: &Footprint, apart: &[&str]) {
    let held: Vec<&&str> = apart
        .iter()
        .filter(|what| match **what {
            "the way to main's worktree" => footprint
                .elsewhere(HeadThere::On("main"))
                .meets(&Reliance::going_to_worktree()),
            what => footprint.meets(&reader(what)),
        })
        .collect();
    assert!(
        held.is_empty(),
        "the footprint {:?} holds back what the write cannot move: {held:?}",
        footprint.words()
    );
}

fn held_to(footprint: &Footprint, moved: &[(String, Reliance)]) {
    assert!(!moved.is_empty(), "the write moved something");
    let missed: Vec<&String> = moved
        .iter()
        .filter(|(_, reliance)| !footprint.meets(reliance))
        .map(|(what, _)| what)
        .collect();
    assert!(
        missed.is_empty(),
        "moved outside the footprint {:?}: {missed:?}",
        footprint.words()
    );
}

fn dirty(scene: &mut Scene) {
    scene.work.write_file("a.txt", "changed\n");
}

fn staged(scene: &mut Scene) {
    dirty(scene);
    scene.work.git(&["add", "a.txt"]);
}

fn nothing(_: &mut Scene) {}

/// `side` given a file of its own and merged in with `--no-commit`: the
/// merge stands on `MERGE_HEAD`, its file staged, nothing conflicted.
fn merging(scene: &mut Scene) {
    scene.work.git(&["switch", "side"]);
    scene.work.commit_file("d.txt", "theirs\n", "theirs");
    scene.work.git(&["switch", "main"]);
    scene.work.git(&["merge", "--no-commit", "--no-ff", "side"]);
}

/// `git worktree add` beside the clone, for the tests that take one off.
fn beside(scene: &Scene, name: &str) -> String {
    scene
        .work
        .path
        .parent()
        .expect("the clone sits in its temp dir")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

/// `c.txt` made two ways — on `side` and on `main` — and `side` merged in:
/// the merge stops on it, conflicted.
fn conflicted(scene: &mut Scene) {
    scene.work.git(&["switch", "side"]);
    scene.work.commit_file("c.txt", "theirs\n", "theirs");
    scene.work.git(&["switch", "main"]);
    scene.work.commit_file("c.txt", "ours\n", "ours");
    assert!(
        !scene.work.git_ok(&["merge", "side"]),
        "the merge stops on c.txt"
    );
}

/// The witnesses, one shot per form of a write, and the writes none is
/// shot for, each with why. Out of the same list, `classified` is an
/// exhaustive match over [`Write`]: a new write — or a new form of one, as
/// its patterns name them — does not compile until it is shot here or says
/// why not, and each shot holds the write it builds to its own pattern.
/// A shot may name, behind `leaves`, the readers its footprint has to leave
/// be ([`left_alone`]).
macro_rules! witnessed {
    (
        shot {$(
            $(#[$doc:meta])*
            $test:ident: $pat:pat $(if $guard:expr)? => $prepare:expr, $ask:expr
                $(, leaves [$($apart:literal),* $(,)?])?;
        )*}
        unshot {$(
            $unshot:pat => $why:literal;
        )*}
    ) => {
        $(
            $(#[$doc])*
            #[tokio::test(flavor = "multi_thread")]
            async fn $test() {
                let ask = asking($ask);
                let footprint = witness($prepare, move |scene| {
                    let write = ask(scene);
                    assert_eq!(
                        classified(&write),
                        Ok(stringify!($test)),
                        "the write this shot builds is the form it is listed for"
                    );
                    write
                })
                .await;
                left_alone(&footprint, &[$($($apart),*)?]);
            }
        )*

        /// The shot a write is witnessed by, or why it has none.
        fn classified(write: &Write) -> Result<&'static str, &'static str> {
            match write {
                $($pat $(if $guard)? => Ok(stringify!($test)),)*
                $($unshot => Err($why),)*
            }
        }
    };
}

/// `ask` as the shots take it: any area's write, as a [`Write`].
fn asking<W: Into<Write>>(ask: impl FnOnce(&mut Scene) -> W) -> impl FnOnce(&mut Scene) -> Write {
    move |scene| ask(scene).into()
}

witnessed! {
    shot {
        stage: Write::Tree(TreeWrite::StagePaths { .. }) => dirty, |_| TreeWrite::StagePaths {
            paths: vec!["a.txt".into()],
        }, leaves [
            "where HEAD stands", "side's tip", "origin/main", "tag v2", "the stash",
        ];
        unstage: Write::Tree(TreeWrite::UnstagePaths { .. }) => staged, |_| TreeWrite::UnstagePaths {
            paths: vec!["a.txt".into()],
        };
        stage_all: Write::Tree(TreeWrite::StageAll { .. }) => dirty, |_| TreeWrite::StageAll {
            stop: StopSeen::default(),
        };
        /// Over a merge stopped with `--no-commit`: it takes the merge away
        /// with what is staged.
        unstage_all: Write::Tree(TreeWrite::UnstageAll { .. }) => merging, |_| TreeWrite::UnstageAll {
            stop: StopSeen::of("merge", 0, String::new()),
        };
        discard_chosen: Write::Tree(TreeWrite::DiscardChosen { .. }) => dirty, |_| {
            TreeWrite::DiscardChosen {
                choices: vec![("a.txt".into(), DiscardSide::Unstaged)],
            }
        };
        stage_conflicted: Write::Tree(TreeWrite::StageConflicted { .. }) => conflicted, |_| {
            TreeWrite::StageConflicted {
                stop: StopSeen::of("merge", 0, String::new()),
            }
        };
        take_side: Write::History(HistoryWrite::TakeSide { .. }) => conflicted, |_| {
            HistoryWrite::TakeSide {
                paths: vec!["c.txt".into()],
                side: Side::Theirs,
            }
        };
        /// A local branch behind its remote branch moved onto it and
        /// switched to.
        checkout_moving_branch: Write::Tree(TreeWrite::CheckoutMovingBranch { .. }) => |scene| {
            moved_over_there(&scene.bare, "topic", "b.txt", "theirs");
            scene.work.git(&["fetch", "origin"]);
        }, |_| TreeWrite::CheckoutMovingBranch {
            local: "topic".into(),
            start: "origin/topic".into(),
            leaving: None,
            agreed: None,
        };
        commit: Write::Tree(TreeWrite::Commit { .. }) => staged, |scene| TreeWrite::Commit {
            head: scene.work.head_seen(),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "more".into(),
            options: CommitOptions::default(),
        }, leaves [
            "side's tip", "topic's upstream", "origin/main", "a published warning", "tag v2",
            "the stash", "the way to main's worktree",
        ];
        reset: Write::Tree(TreeWrite::Reset { .. }) => |scene| {
            scene.work.commit_file("b.txt", "two\n", "two");
        }, |scene| TreeWrite::Reset {
            at: scene.tip("HEAD~1"),
            mode: ResetMode::Soft,
            head: scene.work.head_seen(),
        }, leaves ["the way to main's worktree"];
        pull: Write::Remote(RemoteWrite::Pull { .. }) => |scene| {
            moved_over_there(&scene.bare, "main", "b.txt", "theirs");
        }, |scene| RemoteWrite::Pull { head: scene.work.head_seen() }, leaves [
            "the way to main's worktree",
        ];
        /// Over a merge stopped with `--no-commit`: it takes the merge away
        /// as it puts the work down.
        stash_push: Write::Stash(StashWrite::Push { .. }) => merging, |_| StashWrite::Push {
            message: "saved".into(),
            options: PushOptions::default(),
            paths: Vec::new(),
            stop: StopSeen::of("merge", 0, String::new()),
        };
        stash_pop: Write::Stash(StashWrite::Pop { .. }) => nothing, |scene| StashWrite::Pop {
            oid: scene.tip("stash@{0}"),
        };
        stash_apply: Write::Stash(StashWrite::Apply { .. }) => nothing, |scene| StashWrite::Apply {
            oid: scene.tip("stash@{0}"),
        };
        stash_drop: Write::Stash(StashWrite::Drop { .. }) => nothing, |scene| StashWrite::Drop {
            oid: scene.tip("stash@{0}"),
        }, leaves ["the tree", "where HEAD stands", "side's tip", "origin/main", "tag v2"];
        stash_rename: Write::Stash(StashWrite::Rename { .. }) => nothing, |scene| StashWrite::Rename {
            oid: scene.tip("stash@{0}"),
            message: "renamed".into(),
        };
        fetch: Write::Remote(RemoteWrite::Fetch { .. }) => |scene| {
            moved_over_there(&scene.bare, "topic", "b.txt", "theirs");
        }, |_| RemoteWrite::Fetch { remote: None }, leaves [
            "the tree", "where HEAD stands", "side's tip", "topic's upstream", "the stash",
        ];
        add_remote: Write::Remote(RemoteWrite::AddRemote { .. }) => nothing, |scene| {
            RemoteWrite::AddRemote {
                name: "other".into(),
                url: scene.bare.file_url(),
            }
        };
        /// Another origin, whose tags read otherwise: `ls-remote` answers for
        /// the new URL from the write on.
        set_remote_url: Write::Remote(RemoteWrite::SetUrl { .. }) => nothing, |_| {
            let (elsewhere, _seed) = origin_and_clone();
            RemoteWrite::SetUrl {
                name: "origin".into(),
                url: elsewhere.file_url(),
            }
        };
        mark_origin: Write::Remote(RemoteWrite::MarkOrigin { .. }) => nothing, |_| {
            RemoteWrite::MarkOrigin {
                name: "origin".into(),
            }
        };
        /// The scene's one remote, marked origin first: its section, its
        /// refs, every upstream here and both marks go.
        remove_remote: Write::Remote(RemoteWrite::RemoveRemote { .. }) => |scene| {
            scene.work.git(&["config", "remote.pushDefault", "origin"]);
            scene.work.git(&["config", "checkout.defaultRemote", "origin"]);
        }, |_| RemoteWrite::RemoveRemote {
            name: "origin".into(),
        };
        create_branch: Write::Name(NameWrite::CreateBranch { switch_to: false, .. }) => nothing, |_| {
            NameWrite::CreateBranch {
                name: "fresh".into(),
                start_point: None,
                switch_to: false,
            }
        };
        create_branch_and_switch: Write::Name(NameWrite::CreateBranch { switch_to: true, .. })
            => nothing, |_| NameWrite::CreateBranch {
                name: "fresh".into(),
                start_point: None,
                switch_to: true,
            };
        delete_branch: Write::Name(NameWrite::DeleteBranch { force: false, .. }) => nothing, |scene| {
            NameWrite::DeleteBranch {
                at: scene.tip("side"),
                name: "side".into(),
                force: false,
            }
        }, leaves [
            "main's tip", "topic's upstream", "origin/main", "tag v2", "the stash", "the tree",
        ];
        delete_tracking_branch: Write::Name(NameWrite::DeleteBranch { force: true, .. }) => nothing, |scene| {
            NameWrite::DeleteBranch {
                at: scene.tip("copy"),
                name: "copy".into(),
                force: true,
            }
        };
        set_upstream: Write::Name(NameWrite::SetUpstream { .. }) => nothing, |_| {
            NameWrite::SetUpstream {
                branch: "side".into(),
                target: far("origin", "topic"),
            }
        };
        unset_upstream: Write::Name(NameWrite::UnsetUpstream { .. }) => nothing, |_| {
            NameWrite::UnsetUpstream {
                branch: "copy".into(),
            }
        };
        rename_branch: Write::Name(NameWrite::RenameBranch { .. }) => nothing, |_| {
            NameWrite::RenameBranch {
                from: "copy".into(),
                to: "renamed".into(),
                force: false,
            }
        };
        create_tag: Write::Name(NameWrite::CreateTag { .. }) => nothing, |_| NameWrite::CreateTag {
            name: "v3".into(),
            at: None,
        };
        rename_tag: Write::Name(NameWrite::RenameTag { .. }) => nothing, |_| NameWrite::RenameTag {
            from: "v2".into(),
            to: "v2b".into(),
        };
        delete_tag: Write::Name(NameWrite::DeleteTag { .. }) => nothing, |scene| NameWrite::DeleteTag {
            at: scene.tip("v2^{commit}"),
            name: "v2".into(),
        }, leaves [
            "tag v1", "v2 on origin", "main's tip", "origin/main", "the stash", "the tree",
        ];
        fast_forward: Write::Remote(RemoteWrite::FastForward { .. }) => |scene| {
            moved_over_there(&scene.bare, "topic", "b.txt", "theirs");
        }, |_| RemoteWrite::FastForward {
            branch: "topic".into(),
        };
        /// The first push of a branch, which tracks nothing and records its
        /// upstream as it goes.
        push_recording_its_upstream: Write::Remote(RemoteWrite::Push { spec })
            if spec.set_upstream => nothing, |_| RemoteWrite::Push {
            spec: PushSpec {
                target: far("origin", "side"),
                lands: far("origin", "side").tracking_ref(),
                local: "refs/heads/side".into(),
                set_upstream: true,
                force: PushForce::None,
            },
        };
        /// A branch HEAD is not on, which tracks a remote branch already.
        push_tracked: Write::Remote(RemoteWrite::Push { .. }) => |scene| {
            scene.work.git(&["switch", "topic"]);
            scene.work.commit_file("b.txt", "two\n", "two");
            scene.work.git(&["switch", "main"]);
        }, |_| RemoteWrite::Push {
            spec: PushSpec {
                target: far("origin", "topic"),
                lands: far("origin", "topic").tracking_ref(),
                local: "refs/heads/topic".into(),
                set_upstream: false,
                force: PushForce::None,
            },
        }, leaves [
            "origin/main", "main's tip", "side's tip", "tag v2", "v1 on origin", "the stash",
            "the tree",
        ];
        publish: Write::Remote(RemoteWrite::Publish { .. }) => nothing, |_| RemoteWrite::Publish {
            branch: "side".into(),
            target: far("origin", "side"),
            expect: None,
        };
        point_upstream_and_push: Write::Remote(RemoteWrite::PointUpstreamAndPush { .. }) => nothing, |_| {
            RemoteWrite::PointUpstreamAndPush {
                branch: "side".into(),
                target: far("origin", "side"),
            }
        };
        delete_remote_branch: Write::Remote(RemoteWrite::DeleteRemoteBranch { .. }) => nothing, |scene| {
            RemoteWrite::DeleteRemoteBranch {
                target: row("origin", "topic"),
                expect: scene.tip("origin/topic"),
            }
        }, leaves [
            "origin/main", "a published warning", "main's tip", "side's tip", "tag v2",
            "v1 on origin", "the stash", "the tree",
        ];
        delete_branch_everywhere: Write::Remote(RemoteWrite::DeleteBranchEverywhere { .. })
            => nothing, |scene| RemoteWrite::DeleteBranchEverywhere {
                branch: "topic".into(),
                target: row("origin", "topic"),
                force: true,
                expect: scene.tip("origin/topic"),
                at: scene.tip("topic"),
            };
        replace_remote_branch: Write::Remote(RemoteWrite::ReplaceRemoteBranch { .. }) => nothing, |scene| {
            RemoteWrite::ReplaceRemoteBranch {
                old: row("origin", "topic"),
                to: "moved".into(),
                expect: scene.tip("origin/topic"),
            }
        };
        push_tag: Write::FarTag(FarTagWrite::Push { .. }) => nothing, |_| FarTagWrite::Push {
            target: far_tag("origin", "v2"),
            expect: None,
        }, leaves [
            "tag v2", "v1 on origin", "origin/main", "main's tip", "the stash", "the tree",
        ];
        delete_remote_tag: Write::FarTag(FarTagWrite::Delete { .. }) => nothing, |scene| {
            FarTagWrite::Delete {
                target: far_tag("origin", "v1"),
                expect: scene.tip("v1"),
            }
        }, leaves [
            "tag v1", "v2 on origin", "origin/main", "origin/topic", "main's tip", "the stash",
            "the tree",
        ];
        /// The new name is a tag here already — the rename's second half.
        replace_remote_tag: Write::FarTag(FarTagWrite::Replace { .. }) => |scene| {
            scene.work.git(&["tag", "v1b", "v1"]);
        }, |scene| FarTagWrite::Replace {
            old: far_tag("origin", "v1"),
            to: "v1b".into(),
            expect: scene.tip("v1"),
        };
        delete_tag_everywhere: Write::FarTag(FarTagWrite::DeleteEverywhere { .. }) => nothing, |scene| {
            FarTagWrite::DeleteEverywhere {
                target: far_tag("origin", "v1"),
                expect: scene.tip("v1"),
                at: scene.tip("v1"),
            }
        };
        checkout_branch: Write::Tree(TreeWrite::Checkout {
            target: CheckoutTarget::Branch { .. },
        }) => nothing, |_| TreeWrite::Checkout {
            target: CheckoutTarget::Branch {
                name: "side".into(),
            },
        };
        /// Over a merge stopped with `--no-commit`: put down on the way,
        /// as the switch's question agreed (`git merge --abort`).
        checkout_leaving: Write::Tree(TreeWrite::CheckoutLeavingOperation { .. }) => merging,
            |_| TreeWrite::CheckoutLeavingOperation {
                target: CheckoutTarget::Branch {
                    name: "side".into(),
                },
                stop: StopSeen::of("merge", 0, String::new()),
            };
        /// A branch put on a start and switched to in one `switch -C` — how the
        /// branch HEAD stands on is moved (`checkout_moving_branch` lands any
        /// other by a plain switch).
        checkout_force_create: Write::Tree(TreeWrite::Checkout {
            target: CheckoutTarget::ForceCreate { .. },
        }) => nothing, |scene| TreeWrite::Checkout {
            target: CheckoutTarget::ForceCreate {
                local: "side".into(),
                start: scene.tip("main"),
            },
        };
        checkout_tracking: Write::Tree(TreeWrite::Checkout {
            target: CheckoutTarget::Create { .. },
        }) => nothing, |scene| TreeWrite::Checkout {
            target: CheckoutTarget::Create {
                local: "mine".into(),
                at: scene.tip("origin/topic"),
                reading: platitude_core::remote::TrackingRef::listed("origin/topic"),
            },
        };
        add_worktree: Write::Tree(TreeWrite::AddWorktree {
            on: WorktreeOn::NewBranch { .. },
            ..
        }) => nothing, |scene| TreeWrite::AddWorktree {
            path: beside(scene, "wt"),
            on: WorktreeOn::NewBranch {
                name: "wt".into(),
                start: "main".into(),
            },
            name: "wt".into(),
        };
        /// A branch already here, taken out there and held from here on.
        add_worktree_on_a_branch: Write::Tree(TreeWrite::AddWorktree {
            on: WorktreeOn::Branch(_),
            ..
        }) => nothing, |scene| TreeWrite::AddWorktree {
            path: beside(scene, "wt"),
            on: WorktreeOn::Branch("side".into()),
            name: "wt".into(),
        };
        /// A branch made for it, tracking a remote branch: the new branch's
        /// configuration names that upstream.
        add_worktree_tracking: Write::Tree(TreeWrite::AddWorktree {
            on: WorktreeOn::Tracking { .. },
            ..
        }) => nothing, |scene| TreeWrite::AddWorktree {
            path: beside(scene, "wt"),
            on: WorktreeOn::Tracking {
                local: "wt".into(),
                at: scene.tip("origin/topic"),
                reading: platitude_core::remote::TrackingRef::listed("origin/topic"),
            },
            name: "wt".into(),
        };
        remove_worktree: Write::Tree(TreeWrite::RemoveWorktree { .. }) => |scene| {
            let path = beside(scene, "wt");
            scene.work.git(&["worktree", "add", &path, "side"]);
        }, |scene| TreeWrite::RemoveWorktree {
            path: beside(scene, "wt"),
            name: "wt".into(),
        };
        /// Another worktree's change to a file brought here through a stash
        /// commit nothing names: the stash list stays as it was.
        apply_carried: Write::Elsewhere(ElsewhereWrite::ApplyCarried { .. }) => |scene| {
            let path = beside(scene, "wt");
            scene.work.git(&["worktree", "add", &path, "side"]);
            std::fs::write(std::path::Path::new(&path).join("a.txt"), "carried\n")
                .expect("a change in the other worktree");
        }, |scene| ElsewhereWrite::ApplyCarried {
            there: beside(scene, "wt"),
        };
    }
    unshot {
        Write::History(
            HistoryWrite::Merge { .. }
            | HistoryWrite::Rebase { .. }
            | HistoryWrite::RebaseInteractive { .. }
            | HistoryWrite::Squash { .. }
            | HistoryWrite::Drop { .. }
            | HistoryWrite::Reword { .. }
            | HistoryWrite::CherryPick { .. }
            | HistoryWrite::Revert { .. }
            | HistoryWrite::Resolve { .. },
        ) => "replays history: everything";
        Write::Elsewhere(ElsewhereWrite::RestoreDiscard { .. })
            => "a restore off the record: everything";
        Write::Tree(TreeWrite::MoveWorktree { .. })
            => "moves the worktree the session stands in: everything";
        Write::History(HistoryWrite::Mergetool { .. })
            => "runs the reader's merge tool: `Tree`, with no tool to run here";
        Write::History(HistoryWrite::SetMergeTool { .. })
            => "writes the global configuration, which `Seen` does not read: `ToolConfig`";
        Write::Tree(TreeWrite::DiscardPartial { .. } | TreeWrite::DiscardPartialOn { .. })
            => "a hunk's discard: `Tree`, as `discard_chosen`";
        Write::Tree(TreeWrite::ApplyPartial { .. } | TreeWrite::ApplyPartialOn { .. })
            => "a hunk's stage: `Tree`, as `stage_paths`";
    }
}

/// A rename of the branch HEAD stands on: the same form as
/// `rename_branch`, shot again for the worktree that has it out.
#[tokio::test(flavor = "multi_thread")]
async fn rename_head_branch() {
    witness(
        nothing,
        asking(|_| NameWrite::RenameBranch {
            from: "main".into(),
            to: "trunk".into(),
            force: false,
        }),
    )
    .await;
}

/// A remote branch's delete while HEAD's branch tracks it: the same form
/// as `delete_remote_branch`, shot again for HEAD's status.
#[tokio::test(flavor = "multi_thread")]
async fn delete_remote_branch_head_tracks() {
    witness(
        |scene| {
            scene.work.git(&["switch", "topic"]);
        },
        asking(|scene| RemoteWrite::DeleteRemoteBranch {
            target: row("origin", "topic"),
            expect: scene.tip("origin/topic"),
        }),
    )
    .await;
}

/// A pull only fast-forwards and a commit only moves HEAD: the operation a
/// worktree is read with while either runs there is none of the write's own,
/// and neither names it (`Footprint::names_operation`).
#[tokio::test(flavor = "multi_thread")]
async fn a_pull_and_a_commit_run_no_operation_of_their_own() {
    let pull = witness(
        |scene| {
            moved_over_there(&scene.bare, "main", "b.txt", "theirs");
        },
        asking(|scene| RemoteWrite::Pull {
            head: scene.work.head_seen(),
        }),
    )
    .await;
    let commit = witness(
        staged,
        asking(|scene| TreeWrite::Commit {
            head: scene.work.head_seen(),
            stop: StopSeen::default(),
            message: "more".into(),
            options: CommitOptions::default(),
        }),
    )
    .await;
    assert!(!pull.names_operation(), "{:?}", pull.words());
    assert!(!commit.names_operation(), "{:?}", commit.words());
}

/// The relation a write named by its arguments reaches a branch through,
/// queued: `copy2` takes `origin/topic` as its upstream in the write in
/// front, after the delete of that name was asked — its footprint fixed at
/// the ask, while `copy2` tracked nothing of it. The delete takes the
/// upstream off `copy2` as it runs, and the footprint still meets the
/// reader of `copy2`: through the anchor its upstream is, not through a
/// list of branches read at the ask.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_delete_queued_behind_the_upstream_it_takes_off_meets_that_branch() {
    let mut scene = scene();
    scene.work.git(&["branch", "copy2"]);
    let (sink, session) = opened(&scene.work).await;

    // The delete parked as it starts, so the state between the two writes
    // is the one measured.
    let release = sink.park_once("the delete's start", |e| {
        matches!(
            e,
            SessionEvent::WriteStarted {
                kind: OperationKind::Push,
                ..
            }
        )
    });
    let upstream = session
        .submit(NameWrite::SetUpstream {
            branch: "copy2".into(),
            target: far("origin", "topic"),
        })
        .expect("the session is open")
        .id;
    let shown = scene.tip("origin/topic");
    let accepted = session
        .submit(RemoteWrite::DeleteRemoteBranch {
            target: row("origin", "topic"),
            expect: shown,
        })
        .expect("the session is open");
    let (delete, footprint) = (accepted.id, accepted.footprint);

    write_settled(&sink, upstream).await;
    sink.wait_for("the delete parked at its start", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == delete))
            .then_some(())
    })
    .await;
    let between = seen(&mut scene.work);
    assert_eq!(
        between.upstreams.get("copy2").map(String::as_str),
        Some("refs/remotes/origin/topic"),
        "the write in front landed first"
    );
    release.send(()).expect("the delete is parked");

    assert_eq!(
        write_answer(&sink, delete).await,
        None,
        "the delete went through"
    );
    write_settled(&sink, delete).await;
    let after = seen(&mut scene.work);
    session.close_and_wait().await;

    assert!(
        !after.upstreams.contains_key("copy2"),
        "the delete took the upstream off the branch the write in front gave it"
    );
    let moved = moved(&between, &after);
    assert!(
        moved
            .iter()
            .any(|(what, _)| what.starts_with("config branch.copy2.")),
        "copy2's config moved: {:?}",
        moved.iter().map(|(what, _)| what).collect::<Vec<_>>()
    );
    held_to(&footprint, &moved);
}
