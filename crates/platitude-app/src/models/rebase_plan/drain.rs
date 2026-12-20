//! What the plan does with what its feed hands it, and the two moves
//! that reset the rows — a plain `impl` beside the one-file `#[qobject]`
//! (structure.md §分割).

use super::*;

/// The name the page reads a refused preview under — all it has to write
/// both lines from, since git was never asked. The spellings are the row
/// menu's (`repo_tab::drain`), so one `ReportWords.rewriteRefusedWhy` answers
/// both doors.
pub(in crate::models) fn refusal_kind(
    refusal: platitude_core::rebase_plan::PlanRefusal,
) -> &'static str {
    use platitude_core::rebase_plan::PlanRefusal as Refusal;
    match refusal {
        Refusal::AcrossMerge => "across-merge",
        Refusal::OffBranch => "off-branch",
        Refusal::UnfetchedBase => "unfetched-base",
    }
}

impl RebasePlanModel {
    pub(super) fn drain(&mut self) {
        let Some(feed) = self.feed.clone() else {
            return;
        };
        for msg in feed.drain() {
            self.take(msg);
        }
    }

    pub(super) fn take(&mut self, msg: PlanMsg) {
        match msg {
            PlanMsg::Loaded { preview } => {
                if !self.loading || preview.from != self.asked_from {
                    return;
                }
                let avatars = crate::hub::AvatarUrls::current();
                let count = preview.rows.len();
                self.reset_rows(
                    preview
                        .rows
                        .into_iter()
                        .rev()
                        .map(|row| PlanStepItem {
                            avatar: crate::encode::avatar_code(&row.author_name),
                            avatar_url: avatars.url_of(&row.author_email),
                            shown: row.subject.clone(),
                            oid_hex: row.oid,
                            author: row.author_name,
                            author_email: row.author_email,
                            subject: row.subject,
                            action: "pick".to_string(),
                            msg_subject: String::new(),
                            msg_body: String::new(),
                        })
                        .collect(),
                );
                self.initial = self.steps.iter().map(|s| s.oid_hex.clone()).collect();
                self.from_oid = preview.from;
                self.onto_oid = preview.upstream.clone();
                self.root = preview.root;
                self.expect_head = self
                    .steps
                    .first()
                    .and_then(|s| crate::encode::oid_arg(&s.oid_hex));
                self.pushed_count = crate::encode::shown_count(preview.published);
                let onto = preview.onto.unwrap_or_default();
                self.onto_subject = onto.subject;
                self.onto_avatar = crate::encode::avatar_code(&onto.author_name);
                self.onto_avatar_url = avatars.url_of(&onto.author_email);
                self.onto_ref = preview.onto_ref;
                self.loading = false;
                // A click cannot bring an empty range (its row is in it),
                // but an answer is an answer. One answer for both lines
                // below: no open plan without a selection, no selection
                // without a plan.
                let has_rows = count > 0;
                // Selected here, not in the page's `planActive` handler:
                // every property notifies on the one `changed()`, and
                // selecting there re-fires `active`'s notify inside its own
                // binding — a loop Qt refuses to re-evaluate.
                self.selected_row = if has_rows { 0 } else { -1 };
                self.head_suspect = false;
                self.active = has_rows;
                self.settle();
                self.changed();
                self.ask_refs();
            }
            PlanMsg::Refused { from, refusal } => {
                let Some(kind) = self.refused(&from, refusal) else {
                    return;
                };
                self.changed();
                self.refused_plan(kind.to_string());
            }
            // The error is already on the shared surface; this only puts
            // `loading` down.
            PlanMsg::Failed { from } => {
                if !self.loading || from != self.asked_from {
                    return;
                }
                self.loading = false;
                self.asked_from = String::new();
                self.changed();
            }
            PlanMsg::RefsChecked {
                upstream,
                published,
                onto_ref,
            } => {
                if self.refs_checked(&upstream, published, onto_ref) {
                    self.changed();
                }
            }
        }
    }

    /// Behind `refreshRefs`.
    pub(super) fn refs_moved(&mut self) {
        self.refs_owed = true;
        self.ask_refs();
    }

    fn ask_refs(&mut self) {
        if let Some(upstream) = self.refs_to_ask() {
            crate::hub::with_session(self.tab_id, |s| s.check_plan_refs(upstream));
        }
    }

    /// The base of the plan standing, given out once for what moved the
    /// refs; none while no plan stands. While a read is under way the move
    /// stays owed: the plan it brings has a base of its own.
    pub(super) fn refs_to_ask(&mut self) -> Option<String> {
        if !self.active || !self.refs_owed {
            return None;
        }
        self.refs_owed = self.loading;
        Some(self.onto_oid.clone())
    }

    /// What the refs say about the plan, re-asked after they moved
    /// (`refreshRefs`); matched by the base, so an answer for a replaced
    /// plan drops. Whether anything on screen moved.
    pub(super) fn refs_checked(
        &mut self,
        upstream: &str,
        published: i32,
        onto_ref: String,
    ) -> bool {
        if !self.active || upstream != self.onto_oid {
            return false;
        }
        if published == self.pushed_count && onto_ref == self.onto_ref {
            return false;
        }
        self.pushed_count = published;
        self.onto_ref = onto_ref;
        true
    }

    /// A refused preview: puts `loading` down and names the refusal for
    /// the page, or `None` for a click the screen has left behind
    /// (`asked_from`). All the model's side is here, testable without a
    /// QObject; the arm above only emits the signals.
    pub(super) fn refused(
        &mut self,
        from: &str,
        refusal: platitude_core::rebase_plan::PlanRefusal,
    ) -> Option<&'static str> {
        if !self.loading || from != self.asked_from {
            return None;
        }
        self.loading = false;
        Some(refusal_kind(refusal))
    }

    /// Replaces every row under one model reset (`QListModelBase::reset`
    /// installs what `reset_unnotified` finds staged). The dragged
    /// delegate goes too and no release will come, so the drag ends here
    /// (`end_move`).
    fn reset_rows(&mut self, rows: Vec<PlanStepItem>) {
        self.dragging = false;
        self.pending_rows = Some(rows);
        self.reset();
    }

    pub(super) fn close(&mut self) {
        if !self.active && !self.loading && self.steps.is_empty() {
            return;
        }
        self.forget();
        self.reset_rows(Vec::new());
        self.settle();
        self.changed();
    }

    /// Everything a plan put away stops holding except its rows, which go
    /// under a model reset ([`Self::reset_rows`]) — the answer a press took
    /// included: no ticket gives it once the plan is gone (`answer.rs`).
    pub(super) fn forget(&mut self) {
        self.drop_accepted();
        self.active = false;
        self.loading = false;
        self.asked_from = String::new();
        self.selected_row = -1;
        self.head_suspect = false;
        self.pushed_count = 0;
        self.initial = Vec::new();
    }
}
