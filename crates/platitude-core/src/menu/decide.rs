//! Whether a row can be pressed and what it relies on, decided together
//! ([`decide`]): for a ref's or a graph row's menu, one arm per row reads the
//! facts through [`Reading`], and the reliance is what the arm read — a fact
//! that greys a row is a fact the row waits on, and none is waited on by a
//! table of its own. The other menus' rows read facts of their own, each
//! decided beside what it relies on.
//!
//! **Every row is named in an exhaustive match**, and a row on facts it was
//! not described for relies on everything ([`Reliance::everything`]): a new
//! row is classified where it is added, and none passes by a guess.

use super::class::{Below, Tie};
use super::line::{Can, History, On, Placing, Shallow, Warn, Why, stash_why};
use super::reading::Reading;
use super::row::Row;
use crate::footprint::{Reliance, Scope};
use crate::identity::Needs;
use crate::offers::{PullRuns, RefKind, TagDeleteHeld};
use crate::remote::PushStanding;

/// One row's decision: whether it can be pressed off its own facts, what
/// those facts — and what its press acts on — were read off, and what the
/// press takes beyond its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub can: Can,
    pub relies: Reliance,
    pub warn: Option<Warn>,
}

/// The first reason that holds, or [`Can::Yes`].
fn first<const N: usize>(reasons: [(bool, Why); N]) -> Can {
    reasons
        .into_iter()
        .find_map(|(holds, why)| holds.then_some(Can::No(why)))
        .unwrap_or(Can::Yes)
}

/// The first reason given, or [`Can::Yes`] — [`first`] for reasons a fact
/// names itself ([`Placing`]).
fn first_given<const N: usize>(reasons: [Option<Why>; N]) -> Can {
    reasons
        .into_iter()
        .flatten()
        .next()
        .map_or(Can::Yes, Can::No)
}

/// `row` of the menu opened on `on`: whether it can be pressed off its own
/// facts, and what it relies on. A write the menu stands under is not among
/// them: that is [`super::lines`]'.
pub fn decide(row: Row, on: &On<'_>) -> Decision {
    match on {
        On::Ref(facts) => {
            let mut reading = Reading::new(facts);
            let can = ref_row(row, &mut reading);
            let (relies, warn) = reading.done();
            Decision { can, relies, warn }
        }
        // Another worktree's row opens that worktree, or brings its changes
        // into this tree's. A conflict on either side greys the latter (user
        // decision — ask before changing) — here first, so with both the
        // reason says here. That worktree's count is its row's, as old as its
        // last read (`session::pace`); the write reads the tree afresh when
        // its turn comes (`ElsewhereWrite::ApplyCarried`).
        On::Carried {
            conflicts_here,
            conflicts_there,
        } => match row {
            Row::ApplyChanges => Decision {
                can: first([
                    (*conflicts_here, Why::ConflictsHere),
                    (*conflicts_there, Why::ConflictsThere),
                ]),
                relies: untied(row),
                warn: None,
            },
            Row::Reach => Decision {
                can: Can::Yes,
                relies: Reliance::nothing().on(Scope::Worktrees),
                warn: None,
            },
            row => free(row),
        },
        // The files' rows other than `stash` stand on nothing but the files.
        On::Files {
            stash, lfs_stuck, ..
        } => match row {
            Row::StashFiles => Decision {
                can: stash_why(*stash).map_or(Can::Yes, Can::No),
                relies: untied(row),
                warn: None,
            },
            Row::Discard => Decision {
                can: first([(*lfs_stuck, Why::LfsStuck)]),
                relies: untied(row),
                warn: None,
            },
            row => free(row),
        },
        // A plan's rows only edit the todo, which the plan's own button runs
        // whatever the repository stands in. `drop` below every step leaves a
        // fold nowhere to land: git stops on such a todo (`RebasePlanModel`'s
        // `fold_lands`, the line its demotion of a stranded fold holds too).
        On::Step(below) => match row {
            Row::StepSquash | Row::StepFixup => Decision {
                can: first([(*below == Below::Dropped, Why::NothingToFoldInto)]),
                relies: untied(row),
                warn: None,
            },
            row => free(row),
        },
        On::Remote { marked } => match row {
            Row::MarkOrigin => Decision {
                can: first([(*marked, Why::AlreadyOrigin)]),
                relies: untied(row),
                warn: None,
            },
            row => free(row),
        },
    }
}

/// What `row` of the menu opened on `on` relies on ([`decide`]), for the
/// tests that read the reliance alone.
#[cfg(test)]
pub(crate) fn reliance(row: Row, on: &On<'_>) -> Reliance {
    decide(row, on).relies
}

/// A row nothing of its menu's facts greys.
fn free(row: Row) -> Decision {
    Decision {
        can: Can::Yes,
        relies: untied(row),
        warn: None,
    }
}

/// What the rows that read no ref's facts rely on: the files', a plan
/// step's, a remote's, another worktree's changes.
fn untied(row: Row) -> Reliance {
    let none = Reliance::nothing();
    match row {
        Row::ApplyChanges | Row::KeepOurs | Row::TakeTheirs | Row::Discard => none.on(Scope::Tree),
        Row::MergeTool => none.on(Scope::Tree).on(Scope::ToolConfig),
        // The tree it takes; the list it adds to is not read (`doors::Door::Stash`).
        Row::StashFiles => none.on(Scope::Tree),
        // A plan's rows edit the todo, which nothing but its own button runs.
        Row::StepPick
        | Row::StepReword
        | Row::StepEdit
        | Row::StepSquash
        | Row::StepFixup
        | Row::StepDrop => none,
        // What the graph draws is no state of the repository's.
        Row::HideBranch | Row::HideWorktree | Row::HideTag | Row::HideStash | Row::HideRemote => {
            none
        }
        Row::RemoteUrl | Row::MarkOrigin => none.on(Scope::Remotes),
        // The press takes the rows of the remote's branches
        // (`RemoteWrite::RemoveRemote`), which a fetch or a push may add to.
        Row::RemoveRemote => none.on(Scope::Remotes).on(Scope::AllTracking),
        // A ref's rows on no ref's facts: every row a ref's class has is
        // read by `ref_row`; this side is only reached for a class that has
        // none of them, which says nothing of what it reads.
        Row::BranchHere
        | Row::TagHere
        | Row::WorktreeHere
        | Row::Reach
        | Row::CherryPick
        | Row::Revert
        | Row::Squash
        | Row::Drop
        | Row::RebaseInteractive
        | Row::ResetSoft
        | Row::ResetMixed
        | Row::ResetHard
        | Row::Merge
        | Row::Rebase
        | Row::Pull
        | Row::Push
        | Row::DeleteBranch
        | Row::DeleteBoth
        | Row::DeleteRemoteBranch
        | Row::UnsetUpstream
        | Row::SetUpstream
        | Row::WorktreeAdd
        | Row::RemoveWorktree
        | Row::ApplyStash
        | Row::PopStash
        | Row::DropStash
        | Row::DeleteTag
        | Row::PushTag
        | Row::DeleteRemoteTag
        | Row::DeleteTagBoth => Reliance::everything(),
    }
}

/// `row` of a ref's or a graph row's class, read through `r`.
fn ref_row(row: Row, r: &mut Reading<'_, '_>) -> Can {
    match row {
        // A move, or the stopped operation that greys them; the commit is
        // where the ref the row names stands.
        Row::BranchHere | Row::TagHere => first([
            (r.unborn(), Why::NoCommitsYet),
            (r.standing(), Why::StoppedOperation),
        ]),
        // Nothing in this worktree is touched: mid-operation too.
        Row::WorktreeHere => first_given([
            r.unborn().then_some(Why::NoCommitsYet),
            r.placing().none_why(),
        ]),
        // A row leading to another worktree opens it and writes nothing
        // here: where it leads is all it reads, as that worktree's own row
        // (`On::Carried`) and the double click's door
        // (`doors::Door::OpenHolder`) do. One that moves this tree reads its
        // ref, the branch it lands on and what stands in its way, which
        // presses through to a question: whether it asks first is the
        // operation's and the unmerged paths' (`Subject::switch_asks`). A
        // remote row's moves whoever owns its reading: the press makes the
        // branch at the commit the row shows, and the remotes decide only
        // whether it tracks the reading after
        // (`branch::CheckoutTarget::Create`).
        Row::Reach => {
            if !r.leads_elsewhere() {
                r.own();
                r.local();
                r.standing();
                r.paths();
            }
            Can::Yes
        }
        Row::DropStash => {
            r.own();
            Can::Yes
        }
        // The tag only where it stands on the commit the row shows.
        Row::DeleteTag => {
            r.shown();
            Can::Yes
        }
        Row::UnsetUpstream => {
            r.own();
            r.upstream();
            Can::Yes
        }
        // An unmerged index greys them, whatever operation stands over it
        // (`State::conflicts`): the status says it before any press. The
        // rest of what stands in a stash's way — local changes it would
        // overwrite — is said on the bar once pressed, as for the details
        // pane's band (`StashActionsBand`), with nothing written: git turns
        // it down with the entry's new files apart. Unstaged work on a file
        // it writes is taken in around it, and a file where one of its new
        // files goes is left as it is (`session::stash_landing`).
        Row::ApplyStash | Row::PopStash => {
            r.own();
            first([(r.conflicts(), Why::ConflictsHere)])
        }
        Row::CherryPick
        | Row::Revert
        | Row::Squash
        | Row::Drop
        | Row::RebaseInteractive
        | Row::Merge
        | Row::Rebase
        | Row::ResetSoft
        | Row::ResetMixed
        | Row::ResetHard => history(row, r),
        Row::Pull => pull(r),
        Row::Push => push(r),
        Row::DeleteBranch | Row::DeleteRemoteBranch | Row::DeleteBoth => delete_branch(row, r),
        // What it is set to now and what it could be set to (`counterpart`,
        // `unsettable`).
        Row::SetUpstream => {
            r.upstream();
            first([
                (r.unborn(), Why::NoCommitsYet),
                (!r.has_remote(), Why::NoRemote),
            ])
        }
        Row::WorktreeAdd => worktree_add(r),
        // The lock first: the one reason the reader has to go and undo.
        Row::RemoveWorktree => first([
            (r.locked(), Why::Locked),
            (r.shown_here(), Why::ShownHere),
            (r.worktree_changed(), Why::WorktreeChanged),
        ]),
        Row::PushTag => {
            r.own();
            first([(!r.tag_remote(), Why::NoRemote)])
        }
        Row::DeleteRemoteTag | Row::DeleteTagBoth => {
            r.own();
            let held = r.tag_held();
            first([
                (held == TagDeleteHeld::Drifted, Why::TagDrifted),
                (held == TagDeleteHeld::Unnamed, Why::TagUnnamed),
                (!r.tag_remote(), Why::NoRemote),
            ])
        }
        // No class of a ref or a graph row has these: `Class::of` makes no
        // carried row's, files', step's or remote's class — or what the
        // graph draws, which none of them says anything about.
        Row::ApplyChanges
        | Row::KeepOurs
        | Row::TakeTheirs
        | Row::MergeTool
        | Row::StashFiles
        | Row::Discard
        | Row::StepPick
        | Row::StepReword
        | Row::StepEdit
        | Row::StepSquash
        | Row::StepFixup
        | Row::StepDrop
        | Row::RemoteUrl
        | Row::MarkOrigin
        | Row::RemoveRemote
        | Row::HideBranch
        | Row::HideWorktree
        | Row::HideTag
        | Row::HideStash
        | Row::HideRemote => {
            r.beside(untied(row));
            Can::Yes
        }
    }
}

/// The rows that write on HEAD or move the branch the tab moves: greyed
/// while an operation stands, where HEAD's branch has no commits to undo,
/// rebase or rewrite yet, on a commit a rewrite cannot reach, and where the
/// press would do nothing on a commit HEAD's branch has already — HEAD's
/// own, which nothing is brought in from or moved to, or one behind it,
/// which a merge brings nothing in from and a rebase moves nothing onto down
/// a straight line. The commit is the row's: a graph row's own, a ref's
/// where it stands — what the rows that read where the ref is
/// (`merge`, `rebase`) say by its absence ([`Reading::unborn`]).
fn history(row: Row, r: &mut Reading<'_, '_>) -> Can {
    match row {
        // It only adds a commit, on any HEAD — an unborn one takes it as its
        // first. One behind HEAD is not said: what git makes of it is in the
        // lines since (`Why::InHistory`). A merge commit takes a mainline
        // no row asks for, and the commit made keeps the picked one's
        // author, so it takes a committer.
        Row::CherryPick => first([
            (r.standing(), Why::StoppedOperation),
            (r.unmerged(), Why::ConflictsHere),
            (r.on_head(), Why::SameCommit),
            (r.merge_commit(), Why::MergeCommit),
            (r.no_identity(Needs::Committer), Why::NoIdentity),
        ]),
        // Into an unborn branch it takes the branch to the commit. The
        // merge commit it makes is the identity's own — also where it could
        // fast-forward and `merge.ff` / the branch's `mergeOptions` say not
        // to (`Reading::merge_commits`).
        Row::Merge => first([
            (r.unborn(), Why::NoCommitsYet),
            (r.standing(), Why::StoppedOperation),
            (r.unmerged(), Why::ConflictsHere),
            (r.on_head(), Why::SameCommit),
            (r.history().is_some_and(History::holds), Why::InHistory),
            (
                r.no_identity_unless_forward(Needs::Both, r.merge_commits()),
                Why::NoIdentity,
            ),
        ]),
        // What it replays keeps its authors: it takes a committer.
        Row::Rebase => {
            r.published();
            first([
                (r.unborn(), Why::NoCommitsYet),
                (r.standing(), Why::StoppedOperation),
                (r.unmerged(), Why::ConflictsHere),
                (r.head_unborn(), Why::HeadUnborn),
                (r.on_head(), Why::SameCommit),
                (r.history() == Some(History::Straight), Why::InHistory),
                (
                    r.no_identity_unless_forward(Needs::Committer, false),
                    Why::NoIdentity,
                ),
            ])
        }
        // What `--hard` takes besides the commits is the tree's (`uncommitted
        // too`). Changes to a file needing Git LFS where git cannot run it,
        // which its copy cannot take, turn it down (`State::lfs_stuck`).
        Row::ResetSoft | Row::ResetMixed | Row::ResetHard => {
            if row == Row::ResetHard && r.uncommitted() {
                r.warn(Warn::Uncommitted);
            }
            first([
                (r.standing(), Why::StoppedOperation),
                // `--soft` alone: git refuses it over unmerged paths, where
                // `--mixed` and `--hard` take the index back.
                (row == Row::ResetSoft && r.unmerged(), Why::ConflictsHere),
                (r.on_head(), Why::AlreadyThere),
                (row == Row::ResetHard && r.lfs_stuck(), Why::LfsStuck),
            ])
        }
        // They rewrite what HEAD's branch has, HEAD's commit included — an
        // unborn branch has nothing, and a commit off its history is not
        // theirs to rewrite, nor one past a merge, nor one whose range
        // reaches under a shallow clone's edge (core turns the range down
        // before anything runs; the plan's door turns `rebase -i` down
        // there too). A drop's press is held while nothing else holds the
        // tip: only then is anything lost (`Warn::OnlyHolder`).
        // A squash folds into the commit under it, which a first commit has
        // none of, and takes that commit into its range — a merge there is
        // turned down as one past it, said as a fold into a merge; a drop of
        // the branch's only commit leaves it nothing.
        // What they replay keeps its authors and takes a committer — a drop
        // of the tip lays nothing again —, and a range from the first commit
        // runs `--root`, whose empty root commit is the identity's own, so
        // it takes both (`identity::Needs`). `rebase -i` only opens the
        // plan, whose run says what it takes.
        Row::Squash | Row::Drop | Row::RebaseInteractive => {
            r.published();
            if row == Row::Drop && !r.tip_held_elsewhere() {
                r.warn(Warn::OnlyHolder);
            }
            let on_head = r.on_head();
            let from_root = if row == Row::Squash {
                r.parent_root()
            } else {
                r.first_commit()
            };
            let needs = if from_root {
                Needs::Both
            } else {
                Needs::Committer
            };
            // A drop and the plan start at the row, a squash at the commit
            // under it: where that one is the clone's edge, nothing under it
            // can be named.
            let bottom_unfetched = if row == Row::Squash {
                Shallow::OnEdge
            } else {
                Shallow::Edge
            };
            first([
                (r.standing(), Why::StoppedOperation),
                (r.unmerged(), Why::ConflictsHere),
                (r.head_unborn(), Why::HeadUnborn),
                (r.history() == Some(History::Off), Why::OffBranch),
                (r.history() == Some(History::PastMerge), Why::PastMerge),
                (r.shallow() == bottom_unfetched, Why::UnfetchedBase),
                // The merge itself: its range holds it, which core turns down as one past it.
                (r.merge_commit(), Why::MergeCommit),
                (row == Row::Squash && r.parent_merge(), Why::IntoMerge),
                (row == Row::Squash && r.first_commit(), Why::FirstCommit),
                (
                    row == Row::Drop && on_head && r.first_commit(),
                    Why::OnlyCommit,
                ),
                (
                    (row == Row::Squash || (row == Row::Drop && !on_head)) && r.no_identity(needs),
                    Why::NoIdentity,
                ),
            ])
        }
        // Revert, the rest `ref_row` hands here: it undoes any commit on top
        // of HEAD — an unborn branch has nothing to undo it on, a merge
        // commit takes a mainline no row asks for, and the commit made is
        // the identity's own.
        _ => first([
            (r.standing(), Why::StoppedOperation),
            (r.unmerged(), Why::ConflictsHere),
            (r.head_unborn(), Why::HeadUnborn),
            (r.merge_commit(), Why::MergeCommit),
            (r.no_identity(Needs::Both), Why::NoIdentity),
        ]),
    }
}

/// The `pull` row: what it fetches and moves — the row's branch and its
/// upstream over the remote, which another worktree may hold, and where it
/// runs here what HEAD's branch is set to (`git pull` brings that in); on a
/// remote row aside, the reading and the branch its line names — and
/// what greys it: what stands in this tree where it runs here, and where it
/// runs aside what holds that branch first. Nothing is pulled while an
/// operation stands (user decision — ask before changing). Every judgement
/// is by counts alone, as of the last fetch: a far side that moved since
/// leaves the row live, git refuses the press, and the log comes up. An
/// upstream no row of the listing answers to has no row at all
/// ([`super::UpstreamShape::Gone`]): where git has no ref by its name
/// either, there is nothing to pull from as of the last fetch — git answers
/// `no such ref was fetched` (measured on 2.55) —, and a fetch that finds
/// the branch made again reads it back.
fn pull(r: &mut Reading<'_, '_>) -> Can {
    r.own();
    r.upstream();
    r.remotes();
    r.worktrees();
    match r.pull_runs() {
        // Over a diverged tree the operation is what is said. `git pull`
        // brings in what HEAD's branch is set to: that setting is read here
        // alone — a pull aside fast-forwards the row's own branch.
        PullRuns::Here => {
            r.head_config();
            first([
                (r.standing(), Why::StoppedOperation),
                (r.unmerged(), Why::ConflictsHere),
                (r.diverged(), Why::Diverged),
            ])
        }
        // The holder first: nothing done here lifts it — the pull is done in
        // its tab. The operation is finished here, and own commits are taken
        // in from the branch itself, which cannot be switched to from here.
        PullRuns::Aside => first([
            (r.pulled_held(), Why::CheckedOutElsewhere),
            (r.standing(), Why::StoppedOperation),
            (r.pulled_ahead() > 0, Why::OwnCommits),
        ]),
    }
}

/// The `push` row. A branch with no commit has no ref, so no listing names
/// it and its answer stays closed until the first commit: that is the
/// reason. Closed answers no press: a plain one would send with nothing asked
/// where the branch goes (`asks` is `Publish`'s alone). The listing catching
/// up with the tree answers it.
fn push(r: &mut Reading<'_, '_>) -> Can {
    let unborn = r.unborn();
    let push = r.push();
    if unborn {
        return Can::No(Why::NoCommitsYet);
    }
    match push {
        PushStanding::Closed => Can::No(Why::Unread),
        PushStanding::Unborn => Can::No(Why::NoCommitsYet),
        PushStanding::StaysHere => Can::No(Why::StaysHere),
        PushStanding::Clean => Can::No(Why::NothingToSend),
        PushStanding::Publish
        | PushStanding::Elsewhere
        | PushStanding::Ready
        | PushStanding::Behind
        | PushStanding::Diverged => Can::Yes,
    }
}

/// The reason a stopped rebase or bisect keeping the row's branch gives
/// first on the rows that take the branch itself (its deletes, `worktree
/// add`): nothing else holds a branch an operation here keeps — HEAD is on
/// none, and git keeps a branch to one worktree. The rows that move it say
/// the operation, as they do for HEAD's branch (`Why::StoppedOperation`).
fn kept(tie: Tie) -> Option<Can> {
    match tie {
        Tie::Kept(by) => Some(Can::No(Why::KeptBy(by))),
        Tie::Head | Tie::Apart { .. } => None,
    }
}

/// The rows that take a branch's name away — the local branch, the remote
/// branch it reads, or both. Each reads the branch and its upstream, which a
/// delete untracks or is refused against.
fn delete_branch(row: Row, r: &mut Reading<'_, '_>) -> Can {
    r.own();
    r.upstream();
    match row {
        // The reading goes on its own: what holds the local branch back
        // holds nothing over there, and a remote row's own delete reaches it
        // whatever stands here — where one remote owns it, from a branch.
        // The remote's URL is where the leased delete goes.
        Row::DeleteRemoteBranch => {
            r.remotes();
            let local = r.kind() == Some(RefKind::Branch);
            let drifted = local && r.drifted();
            first_given([
                drifted.then_some(Why::ReadingDrifted),
                Why::branch_there(r.owning()),
            ])
        }
        // The local half's reasons first, since `DeleteBoth` runs it first;
        // the remote half's are the delete over there's.
        _ => {
            let both = row == Row::DeleteBoth;
            if both {
                r.remotes();
            }
            let tie = r.tie();
            let held = r.held();
            let drifted = both && r.drifted();
            let owning = both.then(|| r.owning());
            kept(tie).unwrap_or(first_given([
                (tie == Tie::Head).then_some(Why::OnThisBranch),
                held.then_some(Why::CheckedOutElsewhere),
                drifted.then_some(Why::ReadingDrifted),
                owning.and_then(Why::branch_there),
            ]))
        }
    }
}

/// `worktree add`: the row's branch taken out where a new worktree goes — a
/// remote row's through a local branch of its name, made at the commit the
/// row shows whoever owns the reading, which its own row takes out where it
/// is there.
fn worktree_add(r: &mut Reading<'_, '_>) -> Can {
    r.own();
    r.local();
    let tie = r.tie();
    let remote = r.kind() == Some(RefKind::Remote);
    let namesake = r.namesake_there();
    let held = r.held();
    let placing = r.placing();
    kept(tie).unwrap_or(first_given([
        (tie == Tie::Head).then_some(Why::OnThisBranch),
        (remote && namesake).then_some(Why::LocalBranchThere),
        (!remote && held).then_some(Why::CheckedOutElsewhere),
        placing.none_why(),
        (placing == Placing::Beside { taken: true }).then_some(Why::PlaceTaken),
    ]))
}
