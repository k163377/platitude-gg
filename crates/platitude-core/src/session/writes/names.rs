//! What a write does to a name here: creating, renaming and taking away
//! branches and tags, and the upstream a branch follows.

use super::super::leaving::LeavingRef;
use super::*;
use crate::discards;
use crate::hiding::{BRANCHES, TAGS};

/// A write to a branch's or a tag's name here.
pub enum NameWrite {
    /// Creates a branch, optionally switching to it.
    CreateBranch {
        name: String,
        start_point: Option<String>,
        switch_to: bool,
    },
    /// Deletes a branch here. Forced, the commits only it held leave the
    /// graph at once (`session::leaving`); a plain delete takes none with
    /// it — git refuses one whose tip is not merged into its upstream or
    /// HEAD, and the graph draws both. The branch as it stood, upstream and
    /// all, goes on the discard record (`discards::record`).
    ///
    /// `at` is the commit the row showed the branch on, which the delete
    /// holds to (`held::holds_to`): `git branch` deletes a name wherever it
    /// stands, so a branch moved since the press — a pull queued ahead, a
    /// push from another clone into it, a terminal — would go with commits
    /// the press never showed.
    DeleteBranch { name: String, force: bool, at: Oid },
    /// Points a local branch at the remote branch it is measured against.
    ///
    /// `target` arrives as a pair, as the question was answered — a pair
    /// cannot be read two ways where `origin/x` can
    /// ([`branch::set_upstream`]). Queued: the counts beside the branch,
    /// the delete's reference point and a push's target all come off this
    /// setting, and the refresh behind the write redraws them.
    SetUpstream {
        branch: String,
        target: remote::RemoteBranch,
    },
    /// Leaves a local branch measured against nothing
    /// ([`branch::unset_upstream`]). Asked only of a branch the listing
    /// shows with an upstream, whose keys `branch --set-upstream-to` and
    /// this app write to the repository's own file. Queued and redrawn as
    /// [`Self::SetUpstream`] is.
    UnsetUpstream { branch: String },
    /// Renames a branch; git renames it in whichever worktree has it out,
    /// HEAD's own included. Not held to the commit the row showed: the name
    /// is what was pressed, and whatever it holds by then goes under the new
    /// one.
    RenameBranch {
        from: String,
        to: String,
        force: bool,
    },
    /// Puts a tag on `at`, HEAD where none. Lightweight and unforced: an
    /// existing name is git's to refuse (see [`crate::tag::create`]).
    CreateTag { name: String, at: Option<Oid> },
    /// Renames a tag: a new name on the same object, then the old name
    /// dropped (git has no rename of its own — see [`crate::tag`]). Not held
    /// to the commit the row showed, as a branch's is not
    /// ([`Self::RenameBranch`]); a tag moved from outside between the two
    /// commands loses where it moved to.
    RenameTag { from: String, to: String },
    /// Deletes a tag. What it marked may have nothing else reaching it, so
    /// the UI asks first — and those commits leave the graph at once
    /// (`session::leaving`). The object it named goes on the discard record
    /// (`discards::record`). `at` is the commit the row showed the tag on,
    /// held to as a branch's delete holds ([`Self::DeleteBranch`]).
    DeleteTag { name: String, at: Oid },
}

impl NameWrite {
    pub(super) fn plan(self, s: &Arc<RepoSession>) -> Planned {
        match self {
            Self::CreateBranch {
                name,
                start_point,
                switch_to,
            } => create_branch(name, start_point, switch_to),
            Self::DeleteBranch { name, force, at } => delete_branch(s, name, force, at),
            Self::SetUpstream { branch, target } => Planned::new(
                OperationKind::Branch,
                AfterWrite::Config,
                Footprint::of([Scope::BranchConfig(branch.clone())]),
                task(move |exec, repo, cancel| async move {
                    branch::set_upstream(&exec, &repo.workdir, &branch, &target, &cancel).await
                }),
            ),
            Self::UnsetUpstream { branch } => Planned::new(
                OperationKind::Branch,
                AfterWrite::Config,
                Footprint::of([Scope::BranchConfig(branch.clone())]),
                task(move |exec, repo, cancel| async move {
                    branch::unset_upstream(&exec, &repo.workdir, &branch, &cancel).await
                }),
            ),
            Self::RenameBranch { from, to, force } => {
                let s = Arc::clone(s);
                Planned::new(
                    OperationKind::Branch,
                    AfterWrite::Graph,
                    // Both names, where each stands and what each is set to, the
                    // worktree that has it out, and HEAD's own. No file or index:
                    // a rename moves names alone.
                    Footprint::of([
                        Scope::BranchTip(from.clone()),
                        Scope::BranchConfig(from.clone()),
                        Scope::BranchTip(to.clone()),
                        Scope::BranchConfig(to.clone()),
                        Scope::Worktrees,
                        Scope::Head,
                    ]),
                    task(move |exec, repo, cancel| async move {
                        let renamed = async {
                            branch::rename(&exec, &repo.workdir, &from, &to, force, &cancel)
                                .await?;
                            s.took_branch(&from);
                            Ok(format!("{BRANCHES}{to}"))
                        };
                        let from = format!("{BRANCHES}{from}");
                        s.rules.renaming(from, renamed).await
                    }),
                )
            }
            Self::CreateTag { name, at } => Planned::new(
                OperationKind::Tag,
                AfterWrite::Graph,
                Footprint::of([Scope::Tag(name.clone())]),
                task(move |exec, repo, cancel| async move {
                    let commit = at.map(|at| at.to_hex()).unwrap_or_default();
                    tag::create(&exec, &repo.workdir, &name, &commit, &cancel).await
                }),
            ),
            Self::RenameTag { from, to } => {
                let s = Arc::clone(s);
                Planned::new(
                    OperationKind::Tag,
                    AfterWrite::Graph,
                    Footprint::of([Scope::Tag(from.clone()), Scope::Tag(to.clone())]),
                    task(move |exec, repo, cancel| async move {
                        let renamed = async {
                            tag::rename(&exec, &repo.workdir, &from, &to, repo.ref_store, &cancel)
                                .await?;
                            Ok(format!("{TAGS}{to}"))
                        };
                        s.rules.renaming(format!("{TAGS}{from}"), renamed).await
                    }),
                )
            }
            Self::DeleteTag { name, at } => delete_tag(s, name, at),
        }
    }
}

fn create_branch(name: String, start_point: Option<String>, switch_to: bool) -> Planned {
    // Where it stands, and what it is set to where git records the start
    // point's upstream for it (`branch.autoSetupMerge`).
    let made = Footprint::of([
        Scope::BranchTip(name.clone()),
        Scope::BranchConfig(name.clone()),
    ]);
    // Made and switched to, it is HEAD's from here: the tree moves, and HEAD
    // stands on another branch, set to another upstream.
    let footprint = if switch_to {
        made.with(Scope::Tree)
            .with(Scope::Head)
            .with(Scope::BranchOut)
    } else {
        made
    };
    Planned::new(
        OperationKind::Branch,
        AfterWrite::Graph,
        footprint,
        task(move |exec, repo, cancel| async move {
            branch::create(
                &exec,
                &repo.workdir,
                &name,
                start_point.as_deref(),
                switch_to,
                &cancel,
            )
            .await
        }),
    )
}

fn delete_branch(s: &Arc<RepoSession>, name: String, force: bool, at: Oid) -> Planned {
    let leaving = force
        .then(|| s.resolve_leaving(&[LeavingRef::Branch(&name)]))
        .flatten();
    let footprint = Footprint::of([
        Scope::BranchTip(name.clone()),
        Scope::BranchConfig(name.clone()),
    ]);
    let removes = vec![Removed::Branch(name.clone())];
    let s = Arc::clone(s);
    Planned::new(
        OperationKind::Branch,
        AfterWrite::Name { status: false },
        footprint,
        task(move |exec, repo, cancel| async move {
            let before = discards::branch_before(&exec, &repo.workdir, &name, &cancel).await?;
            held::holds_to(&exec, &repo, &format!("refs/heads/{name}"), at, &cancel).await?;
            if s.measures_head(Some(&name), None) {
                s.owe_status();
            }
            branch::delete(&exec, &repo.workdir, &name, force, &cancel).await?;
            s.took_branch(&name);
            s.own_config_rewrite();
            if let Some(before) = before {
                let written = discards::record_branch_delete(
                    &exec,
                    &repo.workdir,
                    &repo.git_dir,
                    &before,
                    None,
                    &cancel,
                )
                .await;
                s.recorded(written);
            }
            Ok(())
        }),
    )
    .taking(removes, leaving)
}

fn delete_tag(s: &Arc<RepoSession>, name: String, at: Oid) -> Planned {
    let leaving = s.resolve_leaving(&[LeavingRef::Tag(&name)]);
    let footprint = Footprint::of([Scope::Tag(name.clone())]);
    let removes = vec![Removed::Tag(name.clone())];
    let s = Arc::clone(s);
    Planned::new(
        OperationKind::Tag,
        AfterWrite::Name { status: false },
        footprint,
        task(move |exec, repo, cancel| async move {
            let here = format!("{TAGS}{name}");
            let before = discards::tag_before(&exec, &repo.workdir, &name, &here, &cancel).await?;
            held::holds_to(&exec, &repo, &here, at, &cancel).await?;
            tag::delete(&exec, &repo.workdir, &name, &cancel).await?;
            if let Some(before) = before {
                let written = discards::record_tag_delete(
                    &exec,
                    &repo.workdir,
                    &repo.git_dir,
                    Some(&before),
                    None,
                    &cancel,
                )
                .await;
                s.recorded(written);
            }
            Ok(())
        }),
    )
    .taking(removes, leaving)
}
