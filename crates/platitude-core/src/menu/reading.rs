//! The one way a row's decision reads the facts of a ref's or a graph row's
//! menu ([`Reading`]): each fact comes with what it is read off, so what the
//! row relies on is what its decision read ([`super::decide`]) — the side a
//! write out is matched against (`footprint`), never a second table that
//! could say otherwise.
//!
//! **What a fact is read off is named by the anchors of its relations**, as
//! they stand now: a branch's upstream by its remote-tracking ref, so a write
//! deleting that remote branch — which names only the ref — meets it
//! ([`crate::footprint`]). Where HEAD stands is [`Scope::Head`]'s, the branch
//! the tab moves by its name too; an operation stopped on it is
//! [`Scope::Operation`]'s; what that branch is set to is its
//! [`Scope::BranchConfig`]'s, with [`Scope::Head`] for which branch that is;
//! the unmerged paths and what
//! `--hard` takes are [`Scope::Tree`]'s. A row also reads what its press acts
//! on, whatever greys it: those reads say what the press takes
//! ([`Reading::own`], [`Reading::local`], [`Reading::upstream`]) — named, not
//! read, where the press takes the ref only as the row shows it
//! ([`Reading::shown`]).

use super::class::{Tie, UpstreamRead};
use super::line::{Facts, History, Placing, Warn, pull_runs};
use crate::footprint::{Reliance, Scope};
use crate::offers::{MovedBranch, PullRuns, RefKind, TagDeleteHeld};
use crate::remote::{Owning, PushStanding, TrackingRef};

/// The facts of one ref's or graph row's menu, read for one row: every read
/// adds what it is read off to the row's reliance, and what the press takes
/// beyond its words is said beside ([`Reading::warn`]).
pub(super) struct Reading<'f, 'a> {
    facts: &'f Facts<'a>,
    relies: Reliance,
    warn: Option<Warn>,
}

/// The remote-tracking ref a remote branch the listing names `short`
/// (`origin/main`) is read from.
fn tracking(short: &str) -> Scope {
    Scope::Tracking(TrackingRef::listed(short))
}

impl<'f, 'a> Reading<'f, 'a> {
    pub(super) fn new(facts: &'f Facts<'a>) -> Self {
        Self {
            facts,
            relies: Reliance::nothing(),
            warn: None,
        }
    }

    /// What the reads were off, and what the row warns of.
    pub(super) fn done(self) -> (Reliance, Option<Warn>) {
        (self.relies, self.warn)
    }

    /// The row's press takes `warn` beyond its words.
    pub(super) fn warn(&mut self, warn: Warn) {
        self.warn = Some(warn);
    }

    fn on(&mut self, more: Reliance) {
        let relies = std::mem::take(&mut self.relies);
        self.relies = relies.and(more);
    }

    fn scope(&mut self, scope: Scope) {
        self.on(Reliance::nothing().on(scope));
    }

    /// The branch HEAD is on, by name; `None` while it is on none.
    fn head_branch(&self) -> Option<&'a str> {
        match self.facts.state.tree.moved() {
            Some(MovedBranch::Head(name)) => Some(name),
            _ => None,
        }
    }

    /// A branch read whole: where it stands and what it is set to.
    fn whole(&self, name: &str) -> Reliance {
        let head = self.head_branch();
        Reliance::nothing()
            .branch(name, head)
            .branch_config(name, head)
    }

    /// Where HEAD is, and the branch the tab moves by its name — HEAD's, or
    /// the one a stopped rebase or bisect keeps (`TreeStanding::moved`).
    fn read_head(&mut self) {
        let moves = self.facts.state.tree.moved().map_or("", MovedBranch::name);
        self.on(Reliance::nothing().head(moves));
    }

    // ---- what the press acts on ------------------------------------------

    /// The ref the row names: a branch whole, a remote branch's tracking ref,
    /// a tag, the stash list, a worktree with the branch it has out.
    pub(super) fn own(&mut self) {
        let shape = &self.facts.shape;
        let own = match shape.kind {
            Some(RefKind::Branch) => self.whole(shape.name),
            Some(RefKind::Remote) => Reliance::nothing().on(tracking(shape.name)),
            Some(RefKind::Tag) => Reliance::nothing().on(Scope::Tag(shape.name.to_string())),
            Some(RefKind::Stash) => Reliance::nothing().on(self
                .facts
                .state
                .commit
                .map_or(Scope::Stash, Scope::StashEntry)),
            Some(RefKind::Worktree) => self.whole(shape.local).on(Scope::Worktrees),
            None => Reliance::nothing(),
        };
        self.on(own);
    }

    /// [`Self::own`] for a press that takes the ref only where it stands on
    /// the commit the row shows, refused where it has left it — a tag's
    /// delete (`NameWrite::DeleteTag`): named, not read
    /// ([`Reliance::holding`]). A kind no such press is of is read as
    /// [`Self::own`] reads it.
    pub(super) fn shown(&mut self) {
        let shape = &self.facts.shape;
        if shape.kind != Some(RefKind::Tag) {
            return self.own();
        }
        self.on(Reliance::nothing().holding(Scope::Tag(shape.name.to_string())));
    }

    /// The local branch the row lands on, whole.
    pub(super) fn local(&mut self) {
        let local = self.whole(self.facts.shape.local);
        self.on(local);
    }

    /// The upstream the row's branch is measured against, by its anchor: a
    /// remote branch's tracking ref, a branch here — the one named, whether
    /// or not it stands (`Shape::upstream_name`). One that stands with no
    /// name handed reads every remote-tracking ref and every branch — the
    /// safe side; none standing and none named reads nothing.
    pub(super) fn upstream(&mut self) {
        let shape = &self.facts.shape;
        let read = match (shape.upstream_name, shape.upstream) {
            (Some(name), _) => UpstreamRead::Named(name),
            (None, Some(_)) => UpstreamRead::Unnamed,
            (None, None) => return,
        };
        self.on(read.relies(self.head_branch()));
    }

    /// What the branch HEAD is on is set to: the upstream the tab's
    /// comparison reads ([`crate::offers::TreeStanding::diverged`]).
    pub(super) fn head_config(&mut self) {
        let moves = self.facts.state.tree.moved().map_or("", MovedBranch::name);
        self.on(Reliance::nothing().head_config(moves));
    }

    /// The worktrees: where a row leads, which branch each holds, where a new
    /// one goes.
    pub(super) fn worktrees(&mut self) {
        self.scope(Scope::Worktrees);
    }

    /// The remotes' configuration: where a push or a fetch goes.
    pub(super) fn remotes(&mut self) {
        self.scope(Scope::Remotes);
    }

    /// The index and the files: the unmerged paths a move asks about, what
    /// `--hard` takes, what an applied stash meets.
    pub(super) fn paths(&mut self) {
        self.scope(Scope::Tree);
    }

    /// Whether the commits a rewrite leaves are on a remote already: its
    /// `already pushed` warning.
    pub(super) fn published(&mut self) {
        self.scope(Scope::Published);
    }

    /// What holds a tip: a branch — one another worktree has out counting as
    /// a keeper —, a remote-tracking ref, a tag, a stash
    /// (`reachable::reached_without`).
    fn holders(&mut self) {
        for scope in [
            Scope::Branches,
            Scope::Worktrees,
            Scope::AllTracking,
            Scope::Tags,
            Scope::Stash,
        ] {
            self.scope(scope);
        }
    }

    /// What a row of a ref's class never has relies on, read off nothing of
    /// the ref's: its own kind's reliance ([`super::decide`]'s `untied`).
    pub(super) fn beside(&mut self, relies: Reliance) {
        self.on(relies);
    }

    // ---- facts ------------------------------------------------------------

    /// The ref the row names, by kind: what is there, which the class read.
    pub(super) fn kind(&self) -> Option<RefKind> {
        self.facts.shape.kind
    }

    /// How the row's name stands against the branch the tab moves.
    pub(super) fn tie(&mut self) -> Tie {
        self.read_head();
        self.facts.shape.tie()
    }

    /// An operation stands: the badge says so, or HEAD's reading names a
    /// branch a stopped rebase or bisect keeps. The two land apart, HEAD's
    /// first, so the rows that move the kept branch grey off the same reading
    /// that makes them, whichever lands first.
    pub(super) fn standing(&mut self) -> bool {
        self.read_head();
        self.scope(Scope::Operation);
        self.facts.state.tree.op_standing()
            || matches!(self.facts.shape.moved, Some(MovedBranch::Kept { .. }))
    }

    /// HEAD is on a branch with no commits yet.
    pub(super) fn head_unborn(&mut self) -> bool {
        self.read_head();
        self.facts.state.tree.head_unborn()
    }

    /// The row stands on HEAD's commit.
    pub(super) fn on_head(&mut self) -> bool {
        self.read_head();
        let tree = self.facts.state.tree;
        self.facts
            .state
            .commit
            .is_some_and(|commit| tree.is_head(&commit.to_hex()))
    }

    /// How the branch HEAD is on has the row's commit.
    pub(super) fn history(&mut self) -> Option<History> {
        self.read_head();
        self.facts.state.history
    }

    /// The tab's branch and its upstream have both moved: read off where
    /// HEAD stands, what its branch is set to and where that upstream
    /// stands (`TreeStanding::upstream`, a branch here by its tip).
    pub(super) fn diverged(&mut self) -> bool {
        self.read_head();
        self.head_config();
        let tree = self.facts.state.tree;
        if !tree.upstream.is_empty() {
            let name = if tree.upstream_here {
                super::UpstreamName::Here(&tree.upstream)
            } else {
                super::UpstreamName::Remote(&tree.upstream)
            };
            let head = self.head_branch();
            self.on(UpstreamRead::Named(name).relies(head));
        }
        tree.diverged
    }

    /// Where the `pull` row runs: off which branch the tab moves.
    pub(super) fn pull_runs(&mut self) -> PullRuns {
        self.read_head();
        pull_runs(&self.facts.shape)
    }

    /// The row's branch has no commits yet: no ref to start on, bring in,
    /// send or measure.
    pub(super) fn unborn(&mut self) -> bool {
        self.own();
        self.facts.state.commit.is_none()
    }

    /// Another worktree has the row's branch out.
    pub(super) fn held(&mut self) -> bool {
        self.worktrees();
        self.facts.state.held
    }

    /// A remote row's local namesake is there, or out in another worktree.
    pub(super) fn namesake_there(&mut self) -> bool {
        self.local();
        self.worktrees();
        self.facts.state.namesake_there()
    }

    /// Where a new worktree goes.
    pub(super) fn placing(&mut self) -> Placing {
        self.worktrees();
        self.facts.state.placing
    }

    /// The worktree the row names is locked.
    pub(super) fn locked(&mut self) -> bool {
        self.worktrees();
        self.facts.state.locked
    }

    /// The worktree the row names is the one the tab shows.
    pub(super) fn shown_here(&mut self) -> bool {
        self.worktrees();
        self.facts
            .shape
            .worktree
            .is_some_and(|worktree| worktree.here)
    }

    /// Whose the reading the row reaches over there is — a remote row's
    /// own, a local branch's upstream: read off the remotes' fetch refspecs
    /// (`remote::Owners::owning`), which a write to the remotes'
    /// configuration may change.
    pub(super) fn owning(&mut self) -> Owning {
        self.remotes();
        self.facts.state.owning
    }

    /// The remote branch the row's branch reads stands on another commit.
    pub(super) fn drifted(&mut self) -> bool {
        self.upstream();
        self.facts.state.drifted
    }

    /// How many commits the row's branch has that its upstream lacks.
    pub(super) fn ahead(&mut self) -> u32 {
        self.own();
        self.upstream();
        self.facts.state.ahead
    }

    /// The repository has a remote to name an upstream on.
    pub(super) fn has_remote(&mut self) -> bool {
        self.remotes();
        self.facts.state.has_remote
    }

    /// What a push of the row's branch can do: off the branch, where it goes
    /// — the remote branch it lands on, every one where none is known — and
    /// the remotes.
    pub(super) fn push(&mut self) -> PushStanding {
        self.own();
        let to = self.facts.state.push_to;
        if to.is_empty() {
            self.scope(Scope::AllTracking);
        } else {
            self.scope(tracking(to));
        }
        self.remotes();
        self.facts.state.push
    }

    /// Who carries the tag over there, and where its rows reach.
    fn far_tag(&mut self) {
        self.scope(Scope::far_tag_anywhere(self.facts.shape.name));
        self.remotes();
    }

    /// A tag's rows over there have a remote to go to.
    pub(super) fn tag_remote(&mut self) -> bool {
        self.far_tag();
        self.facts.state.tag_remote
    }

    /// Why a tag's deletes over there are held back.
    pub(super) fn tag_held(&mut self) -> TagDeleteHeld {
        self.far_tag();
        self.facts.state.tag_held
    }

    /// Something besides the branch HEAD is on reaches its tip — a remote
    /// branch's or a tag's delete may leave the branch its only holder.
    pub(super) fn tip_held_elsewhere(&mut self) -> bool {
        self.holders();
        self.facts.state.tip_held_elsewhere
    }

    /// Tracked files hold changes `--hard` takes besides the commits.
    pub(super) fn uncommitted(&mut self) -> bool {
        self.paths();
        self.facts.state.uncommitted
    }
}
