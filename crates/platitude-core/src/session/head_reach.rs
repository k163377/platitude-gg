//! How a read's report of HEAD reaches the one record, and the two
//! questions asked of that record: whether the branch HEAD is on is the
//! only thing holding its tip, and whether a remote already has the
//! commit it is on.

use super::*;

/// What the reachability question keeps between asks.
#[derive(Default)]
pub(super) struct HeadReach {
    /// One answer at a time — the walk is the only part of a refresh that
    /// scales with the history — and an ask while one is out owed to it
    /// (a follow ask, `session::asks`): the last hold is always answered.
    gate: Coalesce,
    /// Whether a rewrite takes the branches on the tip along (the person's
    /// `rebase.updateRefs`) — read by the reach that first needs it
    /// ([`RepoSession::reached_elsewhere`]), dropped by
    /// [`RepoSession::reread_update_refs`].
    update_refs: Derived<bool>,
}

impl RepoSession {
    /// Takes what a read saw of HEAD into the record (`Standing`) and
    /// reports where it moved — or, after a write, that it stayed.
    /// `looked` is the read's pre-spawn stamp: a read that looked before a
    /// write ended is refused, whichever order the two landed in.
    pub(super) fn observe_head(&self, looked: u64, head: &HeadState) {
        let head = &self.with_kept(head);
        let offer = self.standing.offer_head(looked, head);
        self.report_head(offer, head);
    }

    /// `head` with the branch an operation keeps to this worktree while
    /// HEAD is on none ([`HeadState::with_kept_at`]), read in by both doors
    /// into the record so the two reads compare alike.
    ///
    /// Read after the process that read HEAD, not at `looked`: a replay
    /// ending between the two (git puts HEAD back on the branch, then takes
    /// `rebase-merge` away) leaves a detached HEAD holding none, under the
    /// write — the read behind the write reports HEAD back on its branch.
    fn with_kept(&self, head: &HeadState) -> HeadState {
        match self.git_dir() {
            Some(git_dir) => head.clone().with_kept_at(&git_dir),
            None => head.clone(),
        }
    }

    /// Tells the consumer where HEAD is, and puts the chips' HEAD marks
    /// where it moved to ([`Self::remark_chips`]) — whichever read moved it.
    fn report_head(&self, offer: HeadOffer, head: &HeadState) {
        if let HeadOffer::Settled { seq } | HeadOffer::Moved { seq } = offer {
            self.sink.event(SessionEvent::HeadObserved {
                head: head.clone(),
                seq,
            });
        }
        if let HeadOffer::Moved { .. } = offer {
            self.remark_chips();
        }
    }

    /// Records what the refs read saw of the branch tip, including the
    /// half of the reachability question the listing answers alone:
    /// what else sits exactly on the tip.
    ///
    /// That half is how tags count without being walked (their cost scales
    /// with the tag count — ci/baseline/head-reach-windows-x64.md). A tag
    /// strictly ahead of the tip is missed, which costs a hold mark on a
    /// row that could have been a click. So is a branch another worktree
    /// has out, until a worktree listing has named it
    /// (`worktree_holders`) — the opening's can land after its refs read —
    /// and a ref move asks again.
    pub(super) fn record_head_from_refs(&self, looked: u64, refs: &[RefEntry], head: &HeadState) {
        // Offered first: a listing a later read has moved past says
        // nothing about the tip, and a hold from it would walk the reach
        // from where HEAD no longer is. One the later read only overtook
        // (`HeadOffer::Overtaken` — the status read's HEAD often lands
        // first) still does: left without a hold, the reach answers as for
        // an unborn branch.
        let head = &self.with_kept(head);
        let offer = self.standing.offer_head(looked, head);
        if offer == HeadOffer::Stale {
            return;
        }
        let holders = self.worktree_holders();
        let hold = head.oid.map(|tip| HeadHold {
            tip,
            branch: head.branch.clone().unwrap_or_default(),
            on_tip: reachable::OnTip::of(refs, head, |name| holders.branches.contains_key(name)),
        });
        self.standing.set_hold(hold);
        // After the hold: both are in place before anything this read
        // wakes can look.
        self.report_head(offer, head);
    }

    /// Where the last read left HEAD, saving a caller two processes.
    /// `None`: no read has landed yet.
    pub(super) fn known_head_tip(&self) -> Option<Option<Oid>> {
        self.standing.head_tip()
    }

    /// Answers whether the branch HEAD is on is the only thing holding its
    /// tip, and sends the answer if it moved.
    ///
    /// Off the write queue and the poll's budget, started where the graph
    /// is rebuilt: it describes the same picture (whether a rewrite leaves
    /// the old commits drawn).
    pub(super) fn settle_head_reach(self: &Arc<Self>) {
        let Some(turn) = self.head_reach.gate.ask() else {
            tracing::trace!("head reach owed to the one under way");
            return;
        };
        let s = Arc::clone(self);
        self.runtime
            .spawn(async move { s.reach_on_turn(turn).await });
    }

    /// Answers on `turn`, and once more for each ask owed meanwhile. Each
    /// answer reads the hold standing as it starts, so an answer about a
    /// tip HEAD has left is followed by one about where it is now.
    async fn reach_on_turn(self: Arc<Self>, mut turn: Turn) {
        loop {
            self.head_reach.gate.take_owed();
            let failed = match self.reach_now().await {
                Ok(Some(reached)) => {
                    self.publish_head_reach(reached);
                    false
                }
                Ok(None) => false,
                // A failed walk answers with the mark: it is the safe answer.
                Err(e) => {
                    if !e.is_cancelled() {
                        tracing::warn!(error = %e, "could not tell whether the branch tip is held");
                    }
                    self.publish_head_reach(false);
                    !e.is_cancelled()
                }
            };
            match self.head_reach.gate.end(turn) {
                Some(next) => turn = next,
                None => {
                    // Owed to the next refs read (`publish_refs`), not run
                    // again at once: a git that fails keeps failing.
                    if failed {
                        self.head_reach.gate.owe();
                    }
                    return;
                }
            }
        }
    }

    /// Whether a reach is owed: an ask no run has taken yet — a failed
    /// answer's among them — which the next refs read asks again even where
    /// no ref moved.
    pub(super) fn head_reach_owed(&self) -> bool {
        self.head_reach.gate.owed()
    }

    /// The answer for the hold standing now; `None` where no repository is
    /// open.
    async fn reach_now(&self) -> Result<Option<bool>, GitError> {
        let Some(workdir) = self.workdir() else {
            return Ok(None);
        };
        let Some(hold) = self.standing.hold() else {
            // No tip (an unborn branch): nothing to lose, nothing to ask.
            return Ok(Some(false));
        };
        if hold.on_tip.kept {
            return Ok(Some(true));
        }
        let cancel = self.root_cancel.clone();
        self.reached_elsewhere(&workdir, &hold, &cancel)
            .await
            .map(Some)
    }

    /// Reads `rebase.updateRefs` again — where the person may have changed
    /// it: the settings screen closing — and asks the reach again where the
    /// setting decides it (a branch on the tip, nothing kept beside it). A
    /// walk under way may have read the setting before it was dropped; the
    /// ask is owed to it and answered again after it.
    pub fn reread_update_refs(self: &Arc<Self>) {
        self.head_reach.update_refs.forget();
        if self
            .standing
            .hold()
            .is_some_and(|hold| !hold.on_tip.kept && !hold.on_tip.branches.is_empty())
        {
            self.settle_head_reach();
        }
    }

    /// The rest of the question, past the listing: whether anything the
    /// rewrite leaves reaches the tip.
    ///
    /// A branch on the tip asks for the person's `rebase.updateRefs` first
    /// — without it the branch stays and holds the tip, with it the branch
    /// moves and is left out of the walk with HEAD's own. Read the first
    /// time a branch on the tip asks, and not watched: the setting rarely
    /// moves (user decision — ask before changing). It is read again where
    /// the person may have changed it ([`Self::reread_update_refs`]),
    /// and afresh by the next session — only the tab in front has one, so
    /// a tab brought back to the front or reopened does.
    async fn reached_elsewhere(
        &self,
        workdir: &Path,
        hold: &HeadHold,
        cancel: &CancellationToken,
    ) -> Result<bool, GitError> {
        let mut moving = vec![hold.branch.clone()];
        if !hold.on_tip.branches.is_empty() {
            let along = self
                .head_reach
                .update_refs
                .get_or_try_init(|| {
                    reachable::rewrites_take_branches_along(&self.exec_background, workdir, cancel)
                })
                .await?;
            if !along {
                return Ok(true);
            }
            moving.extend(hold.on_tip.branches.iter().cloned());
        }
        reachable::reached_without(
            &self.exec_background,
            workdir,
            &hold.tip.to_hex(),
            &moving,
            cancel,
        )
        .await
    }

    fn publish_head_reach(&self, reached_elsewhere: bool) {
        if self.standing.offer_reach(reached_elsewhere) {
            self.sink
                .event(SessionEvent::HeadReachChecked { reached_elsewhere });
        }
    }

    /// Takes what a graph pass read off HEAD's row — whether a remote
    /// already has that commit — into the record, and sends it if it
    /// moved. `head` is the commit the pass walked from (`None` when
    /// unborn); `walked` is the mark on its row (exact —
    /// `session::published`), or `None` where it has none to go by: the
    /// window stopped short of HEAD — a detached one more than a window's
    /// worth of commits back —, or what the hidden branches reach could not
    /// be read (`session::undrawn`). Only then is git asked, one read at a
    /// time (`latest.head_published`).
    pub(super) fn settle_head_published(self: &Arc<Self>, head: Option<Oid>, walked: Option<bool>) {
        // Once the record has moved past the HEAD this pass walked from,
        // the walk the move started answers instead.
        if let Some(standing) = self.standing.head_tip()
            && standing != head
        {
            return;
        }
        let Some(oid) = head.filter(|_| walked.is_none()) else {
            // What git was asked for a pass before this one it may have looked
            // at before the refs moved, and would answer after it.
            self.standing.forget_published_ask();
            drop(self.latest.head_published.begin(&self.root_cancel));
            self.publish_head_published(HeadPublished {
                oid: head,
                published: walked.unwrap_or_default(),
            });
            return;
        };
        // Once per commit per refs listing, until a walk says it: only a
        // push or fetch, which moves the listing, can change the answer.
        let refs = (*relock(&self.refs_key)).unwrap_or_default();
        if !self.standing.claim_published_ask(oid, refs) {
            return;
        }
        // Before the spawn: the ask order decides which read stands, and
        // spawn order does not follow it (`session::latest`).
        let cancel = self.latest.head_published.begin(&self.root_cancel);
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            let Some(workdir) = s.workdir() else {
                return;
            };
            let range = publish::only(&oid.to_hex());
            match publish::state_of(&s.exec_background, &workdir, &range, &cancel).await {
                // A later pass has said it since, or asked anew.
                _ if cancel.is_cancelled() => {}
                Ok(state) => s.publish_head_published(HeadPublished {
                    oid: Some(oid),
                    published: state.rewrites_published(),
                }),
                Err(e) => tracing::warn!(error = %e, "could not tell whether a remote has HEAD"),
            }
        });
    }

    fn publish_head_published(&self, answer: HeadPublished) {
        if self.standing.offer_published(answer) {
            self.sink.event(SessionEvent::HeadPublished {
                oid: answer.oid,
                published: answer.published,
            });
        }
    }
}
