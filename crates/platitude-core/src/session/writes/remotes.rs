//! The writes that reach a remote or its configuration: fetch, the pulls,
//! the pushes, a remote's branches, and the remotes' settings. What the
//! pushes share — the record of what a forced one replaced, the catch-up
//! fetch behind a refusal — is `session::ops_remote`'s.

use std::time::Duration;

use super::super::build::{Integrate, Landed, integrate_carrying};
use super::super::discard_record::{record_token, remote_tip};
use super::super::leaving::LeavingRef;
use super::super::page_reads::PageRead;
use super::stop::none_stands;
use super::*;
use crate::discards;
use crate::report::StopPress;

/// A write that reaches a remote, or what this repository says of one.
pub enum RemoteWrite {
    /// `git fetch --prune`; `None` fetches every remote.
    ///
    /// Refreshed as refs-only ([`AfterWrite::Refs`]): a fetch writes
    /// `refs/remotes/*` and `FETCH_HEAD`, nothing nearer the working tree.
    /// So it is no status poll — a tree made dirty outside this window
    /// lands on the following tick.
    Fetch { remote: Option<String> },
    /// `git pull --ff-only --no-rebase`: the branch the worktree is on,
    /// brought up to its upstream ([`remote::pull`]).
    ///
    /// Refreshed as a history move ([`AfterWrite::Graph`]): the fast-forward
    /// lands on this branch, its index and working tree. Uncommitted work git
    /// would write over is carried across (`build::integrate_carrying`), as a
    /// merge's is. A fast-forward drops no commit, so nothing goes on the
    /// discard record.
    ///
    /// **The branch `head` saw is the one pulled, wherever HEAD is by the
    /// write's turn** (user decision — ask before changing): on it, `git
    /// pull`; off it, the fetch that names the branch
    /// ([`remote::fast_forward`]) — one git command either way, which one
    /// read off HEAD right before it runs ([`pull_pressed`]). The press
    /// asked for that branch to be brought up to date, not for whatever is
    /// checked out by then. Pressed on no branch there is none to name, and
    /// it is refused where HEAD left ([`HeadSeen`]).
    ///
    /// Offered with no operation standing, so one that stands in this worktree
    /// by its turn refuses it where HEAD is on the branch (`stop::none_stands`):
    /// the fast-forward takes the message of a settled revert with it, which
    /// then has none to go on with.
    Pull { head: HeadSeen },
    /// The pull of a branch this worktree is not on
    /// ([`remote::fast_forward`]).
    ///
    /// Refreshed as refs-only ([`AfterWrite::Refs`]), as a fetch is: it
    /// writes the branch, the remote-tracking ref and `FETCH_HEAD`, nothing
    /// nearer this worktree. A fast-forward drops no commit, so nothing goes
    /// on the discard record.
    FastForward { branch: String },
    /// `git push` for one branch, as `spec` names it — the toolbar's push of
    /// HEAD's branch and a branch row's, decided as pressed off the keys the
    /// screen drew the push from ([`remote::push_spec`]): the branch by its
    /// name, so a push queued behind another sends what was pressed, to
    /// where the press saw it go. What it may change is named off the same
    /// value.
    ///
    /// Not held to the commit the row showed: the branch goes as it stands
    /// by the write's turn, which loses no commit here, and what it may
    /// write over on the far side is [`remote::PushForce`]'s to hold.
    Push { spec: remote::PushSpec },
    /// The first push of `branch`, to the target the user just named.
    ///
    /// Apart from [`Self::Push`] because no key here says where this goes;
    /// the answer becomes the upstream, so it is asked once per branch.
    Publish {
        branch: String,
        target: remote::RemoteBranch,
        expect: Option<Oid>,
    },
    /// `git remote add <name> <url>`.
    ///
    /// Nothing is contacted, so a URL that goes nowhere succeeds and stays
    /// until a push finds out; [`Self::SetUrl`] is the way back.
    AddRemote { name: String, url: String },
    /// Marks a remote as this repository's origin, or clears the mark
    /// (empty name) — both keys either way (`remote.pushDefault` and
    /// `checkout.defaultRemote`, [`remote::OriginMarks`]).
    ///
    /// **Clearing reaches the repository's own config only**: a global
    /// value stays, and git has no local spelling for "not set" (an empty
    /// local value means "no destination"). Against a global mark, move it
    /// to another remote.
    ///
    /// Queued for the refresh behind it: the sidebar reads the mark off the
    /// refs snapshot.
    MarkOrigin { name: String },
    /// `git remote set-url <name> <url>` — correcting a URL typed wrong.
    SetUrl { name: String, url: String },
    /// `git remote remove <name>` and the origin mark git leaves naming it
    /// ([`remote::remove`]): nothing over there is touched.
    ///
    /// The remote's rows leave the sidebar at the press, and the commits
    /// only they held the graph, as a remote branch's delete does
    /// (デザイン規約 §消す操作は先に画面から消す): the rows it owns in the
    /// screen's last listing (`RepoSession::remote_rows_of`). Its own row
    /// in REMOTES is made of those, so it goes with them — but for a remote
    /// with none listed, whose row stands alone (the sidebar's
    /// `with_branchless_remotes`) and goes with the listing behind the
    /// write: nothing is taken at the press. What it took of this
    /// repository's own goes on the discard record — the remote's settings
    /// and what named it read first, the note written once git removed it
    /// (`discards::removed_remote`).
    RemoveRemote { name: String },
    /// `git push <remote> --delete <branch>`, leased to `expect`, the commit
    /// the screen showed it on ([`remote::delete_remote_branch`]). A remote
    /// that moved since is caught up with, as a push is
    /// (`RepoSession::catch_up_after`). The commits only the remote branch
    /// held leave the graph at once (`session::leaving`). Once recorded, the
    /// upstream comes off what tracked it (`RepoSession::untrack_deleted`).
    DeleteRemoteBranch {
        target: remote::TrackedBranch,
        expect: Oid,
    },
    /// Deletes a branch here and on its remote as one write, the remote half
    /// leased to `expect` as in [`Self::DeleteRemoteBranch`].
    ///
    /// The local half goes first because it can refuse, stopping the pair
    /// with nothing touched (core.md「複合操作は 1 手目が失敗したら止める」) —
    /// and it has to: `push --delete` takes the remote-tracking ref with it,
    /// and a plain `branch --delete` merged only into that upstream is then
    /// refused as not merged, leaving the remote gone and the branch here
    /// (minimum version and the development machine). A refused lease stops
    /// the pair half-way instead, with the branch gone here and its commit
    /// reachable from the remote-tracking ref — the catch-up fetch moves that
    /// ref on to where the remote went, and where it was force pushed the
    /// reflog still holds it — and the write answers with the refused half.
    /// No `push --dry-run` goes ahead of the local half to avoid that stop
    /// (user decision — ask before changing).
    ///
    /// A kind of its own ([`OperationKind::DeleteBranchEverywhere`]): it
    /// answers as a branch write, but the far end paces its second half.
    ///
    /// Plain or forced, both names leave the graph at once, and the commits
    /// only they held with them (`session::leaving`): what a plain delete was
    /// merged into may be the remote branch going too. Stopped half-way, the
    /// graph takes it as a refusal and puts everything back; the walk behind
    /// takes away again the commits only the branch here held — the known
    /// gap the sidebar's `StandIn` has too.
    ///
    /// `at` is the commit the row showed the branch here on, which the local
    /// half holds to before either half runs (`NameWrite::DeleteBranch`).
    DeleteBranchEverywhere {
        branch: String,
        target: remote::TrackedBranch,
        force: bool,
        expect: Oid,
        at: Oid,
    },
    /// Points a branch at a remote branch and then sends it there — the
    /// answer to a rename here that takes nothing away over there
    /// (デザイン規約 §手元の改名の後のリモート).
    ///
    /// **The setting goes down first** (user decision — ask before
    /// changing). `push --set-upstream` records the pair only once the push
    /// landed, so a refused push would leave the branch measured against the
    /// name it was renamed away from; written first, the toolbar's `push` is
    /// the retry ([`branch::set_upstream`] writes the pair straight for a
    /// name not yet fetched). A refusal for knowing the remote only as it
    /// was is caught up with as any push's is.
    PointUpstreamAndPush {
        branch: String,
        target: remote::RemoteBranch,
    },
    /// Replaces `old` with a branch named `to` on the same remote, which git
    /// does as a push and a delete (see [`remote::replace_remote_branch`]),
    /// the delete leased to `expect`, and caught up with as a push is. The
    /// UI asks first: the old name is destroyed.
    ReplaceRemoteBranch {
        old: remote::TrackedBranch,
        to: String,
        expect: Oid,
    },
}

/// What a fetch of every remote may change — the asked one's and the
/// unasked ones' (`session::auto_fetch`): `git fetch --prune` moves every
/// remote-tracking ref it reads, brings the tags it follows, and the tag
/// listings are read again behind it.
pub(in crate::session) fn fetch_footprint() -> Footprint {
    Footprint::of([Scope::AllTracking, Scope::Tags, Scope::all_far_tags()])
}

/// What a push of `branch` may change: the remote-tracking ref it lands on
/// (`lands`, as the press named it — `remote::PushSpec::lands`),
/// whether commits are on a remote ([`Scope::Published`]), and what the
/// branch is set to where the push records its upstream
/// ([`Scope::BranchConfig`], by the name the press sends): the push moves
/// no local branch.
fn push_footprint(branch: &str, lands: remote::TrackingRef, records_upstream: bool) -> Footprint {
    let footprint = Footprint::of([Scope::Tracking(lands), Scope::Published]);
    if records_upstream {
        footprint.with(Scope::BranchConfig(branch.to_string()))
    } else {
        footprint
    }
}

/// The remote `name`'s settings, and so what its tags read as: a URL set
/// elsewhere answers `ls-remote` for another repository, and a remote added
/// has been heard to carry nothing yet.
fn remote_footprint(name: &str) -> Footprint {
    Footprint::of([Scope::Remotes, Scope::far_tags_on(name)])
}

impl RemoteWrite {
    pub(super) fn plan(self, s: &Arc<RepoSession>) -> Planned {
        let timeout = s.network_timeout();
        let s = Arc::clone(s);
        match self {
            Self::Fetch { remote } => Planned::new(
                OperationKind::Fetch,
                AfterWrite::Refs,
                fetch_footprint(),
                task(move |exec, repo, cancel| async move {
                    let only = remote.as_deref();
                    remote::fetch(&exec, &repo.workdir, only, timeout, &cancel).await?;
                    s.owe_page(PageRead::FarTags { remote });
                    Ok(())
                }),
            ),
            Self::Pull { head } => pull(s, timeout, head),
            Self::FastForward { branch } => Planned::new(
                OperationKind::FastForward,
                AfterWrite::Refs,
                Footprint::of([
                    Scope::BranchTip(branch.clone()),
                    Scope::AllTracking,
                    Scope::Tags,
                ]),
                task(move |exec, repo, cancel| async move {
                    remote::fast_forward(&exec, &repo.workdir, &branch, timeout, &cancel).await
                }),
            ),
            Self::Push { spec } => push(s, timeout, spec),
            Self::Publish {
                branch,
                target,
                expect,
            } => publish(s, timeout, branch, target, expect),
            Self::AddRemote { name, url } => Planned::new(
                OperationKind::Remote,
                AfterWrite::Config,
                remote_footprint(&name),
                task(move |exec, repo, cancel| async move {
                    remote::add(&exec, &repo.workdir, &name, &url, &cancel).await
                }),
            ),
            // Where a push goes, which says nothing of any remote's tags.
            Self::MarkOrigin { name } => Planned::new(
                OperationKind::Remote,
                AfterWrite::Config,
                Footprint::of([Scope::Remotes]),
                task(move |exec, repo, cancel| async move {
                    if name.is_empty() {
                        remote::clear_origin(&exec, &repo.workdir, &cancel).await
                    } else {
                        remote::mark_origin(&exec, &repo.workdir, &name, &cancel).await
                    }
                }),
            ),
            // What the remote was heard to carry was the old URL's: gone with
            // it, read again by the next fetch (`forget_remote_tags`).
            Self::SetUrl { name, url } => Planned::new(
                OperationKind::Remote,
                AfterWrite::Config,
                remote_footprint(&name),
                task(move |exec, repo, cancel| async move {
                    remote::set_url(&exec, &repo.workdir, &name, &url, &cancel).await?;
                    s.forget_remote_tags(&name);
                    Ok(())
                }),
            ),
            Self::RemoveRemote { name } => remove_remote(s, name),
            Self::DeleteRemoteBranch { target, expect } => {
                delete_remote_branch(s, timeout, target, expect)
            }
            Self::DeleteBranchEverywhere {
                branch,
                target,
                force,
                expect,
                at,
            } => delete_branch_everywhere(s, timeout, branch, target, force, (expect, at)),
            Self::PointUpstreamAndPush { branch, target } => {
                point_upstream_and_push(s, timeout, branch, target)
            }
            Self::ReplaceRemoteBranch { old, to, expect } => {
                replace_remote_branch(s, timeout, old, to, expect)
            }
        }
    }
}

// `git pull` with no arguments fetches the whole remote and follows its
// tags, then moves HEAD's branch, carrying the work through the stash where
// it has to. The branch pressed on is named beside HEAD: the write moves it
// where HEAD has left it by its turn (`RemoteWrite::Pull`). The operation is
// named too: the merge or the rebase stands there while the pull runs
// (`Footprint::names_operation`).
fn pull(s: Arc<RepoSession>, timeout: Duration, seen: HeadSeen) -> Planned {
    let pressed = seen
        .branch()
        .map(|branch| Scope::BranchTip(branch.to_string()));
    let scopes = [
        Scope::Tree,
        Scope::Head,
        Scope::Operation,
        Scope::Stash,
        Scope::AllTracking,
        Scope::Tags,
    ];
    Planned::new(
        OperationKind::Pull,
        AfterWrite::Graph,
        Footprint::of(scopes.into_iter().chain(pressed)),
        task(move |exec, repo, cancel| async move {
            let what = Integrate::Pull {
                seen: &seen,
                timeout,
            };
            let Landed { landing, rest } = integrate_carrying(&exec, &repo, &what, &cancel).await?;
            s.note_landing(landing);
            s.answer_landed(rest)
        }),
    )
}

/// Pulls the branch `seen` was on, once (`build::Integrate::Pull` — a
/// carried pull runs twice): where HEAD is, and what stands there, read right
/// before git.
pub(in crate::session) async fn pull_pressed(
    exec: &GitExecutor,
    repo: &RepoInfo,
    seen: &HeadSeen,
    timeout: Duration,
    cancel: &CancellationToken,
) -> Result<integrate::Landing, GitError> {
    use super::head::{Asked, Found, branch_found};
    match branch_found(exec, repo, seen, Asked::Pull, cancel).await? {
        Found::Here => {
            none_stands(exec, repo, StopPress::Pull, cancel).await?;
            remote::pull(exec, &repo.workdir, timeout, cancel).await?;
            Ok(integrate::Landing::Done)
        }
        Found::Aside(branch) => {
            remote::fast_forward(exec, &repo.workdir, branch, timeout, cancel).await?;
            Ok(integrate::Landing::Aside)
        }
    }
}

fn push(s: Arc<RepoSession>, timeout: Duration, spec: remote::PushSpec) -> Planned {
    let local = spec
        .local
        .strip_prefix("refs/heads/")
        .unwrap_or(&spec.local);
    let footprint = push_footprint(local, spec.lands.clone(), spec.set_upstream);
    let records = spec.set_upstream;
    let planned = Planned::new(
        OperationKind::Push,
        AfterWrite::Graph,
        footprint,
        task(move |exec, repo, cancel| async move {
            s.push_recorded(&exec, &repo, &spec, timeout, &cancel).await
        }),
    );
    if records {
        planned.writing_here()
    } else {
        planned
    }
}

// The answer becomes the upstream (`remote::publish_spec`).
fn publish(
    s: Arc<RepoSession>,
    timeout: Duration,
    branch: String,
    target: remote::RemoteBranch,
    expect: Option<Oid>,
) -> Planned {
    Planned::new(
        OperationKind::Push,
        AfterWrite::Graph,
        push_footprint(&branch, target.tracking_ref(), true),
        task(move |exec, repo, cancel| async move {
            let spec = remote::publish_spec(&branch, &target, expect);
            s.push_recorded(&exec, &repo, &spec, timeout, &cancel).await
        }),
    )
    .writing_here()
}

// What it may change: the remote's settings and the push marks naming it,
// its tags as heard, and its remote-tracking refs — every one, not the
// rows the screen listed, since a fetch made outside may have brought more.
// Those refs are the anchor of every branch tracking one, which git
// untracks as it removes the remote.
fn remove_remote(s: Arc<RepoSession>, name: String) -> Planned {
    let rows = s.remote_rows_of(&name);
    let names: Vec<LeavingRef<'_>> = rows.iter().map(|row| LeavingRef::Remote(row)).collect();
    let leaving = s.resolve_leaving(&names);
    let removes = rows.into_iter().map(Removed::RemoteBranch).collect();
    Planned::new(
        OperationKind::Remote,
        AfterWrite::Config,
        remote_footprint(&name).with(Scope::AllTracking),
        task(move |exec, repo, cancel| async move {
            let before = discards::remote_before(&exec, &repo.workdir, &name, &cancel).await?;
            // Noted once the remove has answered whole: where git took the
            // remote but turned down taking off its checkout mark (the
            // remove's second step), the write stops there, and the remote
            // goes unnoted — after a failure, only reads.
            remote::remove(&exec, &repo.workdir, &name, &cancel).await?;
            s.forget_remote_tags(&name);
            let written = discards::record_remote_remove(
                &exec,
                &repo.workdir,
                &repo.git_dir,
                &before,
                &cancel,
            )
            .await;
            s.recorded(written);
            Ok(())
        }),
    )
    .taking(removes, leaving)
}

fn delete_remote_branch(
    s: Arc<RepoSession>,
    timeout: Duration,
    target: remote::TrackedBranch,
    expect: Oid,
) -> Planned {
    let leaving = s.resolve_leaving(&[LeavingRef::Remote(target.short())]);
    // The remote-tracking ref, which is also the anchor of every branch
    // tracking it: the delete untracks them as it runs.
    let footprint = Footprint::of([Scope::Tracking(target.tracking_ref())]);
    let removes = vec![Removed::RemoteBranch(target.short().to_string())];
    Planned::new(
        OperationKind::Push,
        AfterWrite::Name { status: false },
        footprint,
        task(move |exec, repo, cancel| async move {
            if s.measures_head(None, Some(&target)) {
                s.owe_status();
            }
            let far = target.far();
            let before = remote_tip(&exec, &repo.workdir, far, Some(expect), &cancel).await?;
            let result =
                remote::delete_remote_branch(&exec, &repo.workdir, far, expect, timeout, &cancel)
                    .await;
            s.catch_up_after(&result, far.remote.clone());
            result?;
            if let Some(before) = before {
                let keep = record_token();
                let written = discards::record_remote_delete(
                    &exec,
                    &repo.workdir,
                    &repo.git_dir,
                    &before,
                    &keep,
                )
                .await;
                s.recorded(written);
            }
            s.untrack_deleted(&exec, &repo, far, &cancel).await;
            Ok(())
        }),
    )
    .taking(removes, leaving)
    .writing_here()
}

fn delete_branch_everywhere(
    s: Arc<RepoSession>,
    timeout: Duration,
    branch: String,
    target: remote::TrackedBranch,
    force: bool,
    (expect, at): (Oid, Oid),
) -> Planned {
    let leaving = s.resolve_leaving(&[
        LeavingRef::Branch(&branch),
        LeavingRef::Remote(target.short()),
    ]);
    let footprint = Footprint::of([
        Scope::BranchTip(branch.clone()),
        Scope::BranchConfig(branch.clone()),
        Scope::Tracking(target.tracking_ref()),
    ]);
    let removes = vec![
        Removed::Branch(branch.clone()),
        Removed::RemoteBranch(target.short().to_string()),
    ];
    Planned::new(
        OperationKind::DeleteBranchEverywhere,
        AfterWrite::Name { status: false },
        footprint,
        task(move |exec, repo, cancel| async move {
            let far = target.far();
            let here = discards::branch_before(&exec, &repo.workdir, &branch, &cancel).await?;
            let there = remote_tip(&exec, &repo.workdir, far, Some(expect), &cancel).await?;
            let own = format!("refs/heads/{branch}");
            super::held::holds_to(&exec, &repo, &own, at, &cancel).await?;
            if s.measures_head(Some(&branch), Some(&target)) {
                s.owe_status();
            }
            branch::delete(&exec, &repo.workdir, &branch, force, &cancel).await?;
            s.took_branch(&branch);
            s.own_config_rewrite();
            let result =
                remote::delete_remote_branch(&exec, &repo.workdir, far, expect, timeout, &cancel)
                    .await;
            s.catch_up_after(&result, far.remote.clone());
            // The branch here went whatever the remote said.
            if let Some(here) = here {
                let there = there.filter(|_| result.is_ok());
                let keep = record_token();
                let written = discards::record_branch_delete(
                    &exec,
                    &repo.workdir,
                    &repo.git_dir,
                    &here,
                    there.as_ref(),
                    &keep,
                )
                .await;
                s.recorded(written);
            }
            result?;
            // Other branches here may have tracked it too.
            s.untrack_deleted(&exec, &repo, far, &cancel).await;
            Ok(())
        }),
    )
    .taking(removes, leaving)
}

// The upstream is written first, by `branch::set_upstream`.
fn point_upstream_and_push(
    s: Arc<RepoSession>,
    timeout: Duration,
    branch: String,
    target: remote::RemoteBranch,
) -> Planned {
    Planned::new(
        OperationKind::Push,
        AfterWrite::Graph,
        push_footprint(&branch, target.tracking_ref(), true),
        task(move |exec, repo, cancel| async move {
            branch::set_upstream(&exec, &repo.workdir, &branch, &target, &cancel).await?;
            let spec = remote::PushSpec {
                lands: target.tracking_ref(),
                target,
                local: format!("refs/heads/{branch}"),
                set_upstream: false,
                force: remote::PushForce::None,
            };
            let result = remote::push(&exec, &repo.workdir, &spec, timeout, &cancel).await;
            s.catch_up_after(&result, spec.target.remote);
            result
        }),
    )
    .writing_here()
}

fn replace_remote_branch(
    s: Arc<RepoSession>,
    timeout: Duration,
    old: remote::TrackedBranch,
    to: String,
    expect: Oid,
) -> Planned {
    // The old name's ref and the branches tracking it, which go over to the
    // new name, and the new name's ref, named as every push names where it
    // lands (`push_footprint`).
    let footprint = Footprint::of([
        Scope::Tracking(old.tracking_ref()),
        Scope::Tracking(old.beside(&to).tracking_ref()),
        Scope::Published,
    ]);
    Planned::new(
        OperationKind::Push,
        AfterWrite::Graph,
        footprint,
        task(move |exec, repo, cancel| async move {
            let before = remote_tip(&exec, &repo.workdir, old.far(), Some(expect), &cancel).await?;
            let result = remote::replace_remote_branch(
                &exec,
                &repo.workdir,
                &old,
                &to,
                expect,
                timeout,
                &cancel,
            )
            .await;
            s.catch_up_after(&result, old.far().remote.clone());
            result?;
            if let Some(before) = before {
                let keep = record_token();
                let written = discards::record_remote_delete(
                    &exec,
                    &repo.workdir,
                    &repo.git_dir,
                    &before,
                    &keep,
                )
                .await;
                s.recorded(written);
            }
            Ok(())
        }),
    )
    .writing_here()
}
