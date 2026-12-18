//! Everything QML sees of the plan: the header fields, the verbs and
//! reorders the rows take, and the run. What its feed hands it is
//! `drain`'s.

use super::*;
use crate::encode::{MenuAnswer, One};

#[qobject(Base = QListModel, ConvertToCamelCase, NoQmlElement)]
impl RebasePlanModel {
    qproperty!("active", Member = active, Notify = changed);
    qproperty!("loading", Member = loading, Notify = changed);
    qproperty!("fromOid", Member = from_oid, Notify = changed);
    qproperty!("ontoOid", Member = onto_oid, Notify = changed);
    qproperty!("root", Member = root, Notify = changed);
    qproperty!("ontoSubject", Member = onto_subject, Notify = changed);
    qproperty!("ontoAuthor", Member = onto_author, Notify = changed);
    qproperty!("ontoEmail", Member = onto_email, Notify = changed);
    qproperty!("ontoAvatar", Member = onto_avatar, Notify = changed);
    qproperty!("ontoAvatarUrl", Member = onto_avatar_url, Notify = changed);
    qproperty!("ontoRef", Member = onto_ref, Notify = changed);
    qproperty!("expectHead", Read = expect_head_text, Notify = changed);
    qproperty!("pushedCount", Member = pushed_count, Notify = changed);
    qproperty!("dirty", Member = dirty, Notify = changed);
    qproperty!("locked", Member = locked, Notify = changed);
    qproperty!("dropCount", Member = drops, Notify = changed);
    qproperty!("stepCount", Member = step_count, Notify = changed);
    qproperty!("makesCommits", Member = makes_commits, Notify = changed);
    qproperty!("selectedRow", Member = selected_row, Notify = changed);
    qproperty!("selectedAction", Member = selected_action, Notify = changed);
    qproperty!("selectedOid", Member = selected_oid, Notify = changed);
    qproperty!(
        "selectedMsgSubject",
        Member = selected_msg_subject,
        Notify = changed
    );
    qproperty!(
        "selectedMsgBody",
        Member = selected_msg_body,
        Notify = changed
    );

    #[qsignal]
    pub(super) fn changed(&mut self);

    fn expect_head_text(&self) -> String {
        crate::encode::oid_text(self.expect_head)
    }

    /// The plan could not be opened, before anything was touched:
    /// `across-merge` (the range holds one), `off-branch` (the click was
    /// on another branch's row) or `unfetched-base` (the range bottoms
    /// out on a commit this clone never fetched). The spellings are the
    /// row menu's (`ReportKind` → `drain`), so one `Words.rewriteRefusedWhy`
    /// writes the second line for both doors
    /// (rules-refs/app-ui.md「Rust に文言を置かない」); only the heading
    /// (`Words.planRefused` / `Words.writeReported`) and the line's colour
    /// differ. Four layers of nets: the shapes on real git
    /// (`integrate_integration/plan.rs`), the screen's names and "the plan
    /// does not open" (`rebase_plan::tests::drain`), both doors calling it by
    /// one name (`repo_tab::tests::drain_report`), the headings and the line
    /// (`tst_reportdress.qml`). Headless: only `plan-off-branch row:0`.
    #[qsignal]
    pub(super) fn refused_plan(&mut self, kind: String);

    /// The branch tip moved under the open plan, so it was put away;
    /// nothing ran (§答えの要らない報せ).
    #[qsignal]
    fn stale_plan(&mut self);

    /// An operation (anything the badge names) started under the open
    /// plan, so it was put away; nothing ran. Not `stalePlan`: the tip has
    /// not moved, and saying it did sends a reader looking for a rewrite.
    #[qsignal]
    fn standing_op(&mut self);

    #[qslot]
    fn attach(&mut self, tab_id: i32) {
        self.tab_id = tab_id;
        let consumer = crate::hub::Wake::drain(self, Self::drain);
        self.feed = crate::hub::attach_feed(tab_id, |f| &f.plan, consumer);
    }

    /// Asks for the rows an interactive rebase from `oid_hex` would
    /// offer; the answer arrives through the feed and raises `active`,
    /// or `refusedPlan` where the range cannot be replayed.
    ///
    /// The same commit asked again while its answer is out is left to that
    /// answer ([`Self::already_asking`]) — the read walks the whole range.
    /// Another commit replaces the ask (core cancels the read behind it).
    #[qslot]
    fn open(&mut self, oid_hex: String) {
        let Some(from) = crate::encode::oid_arg(&oid_hex) else {
            return;
        };
        let from = from.to_hex();
        // An accepted answer stands on the plan on screen (`answer.rs`).
        if self.locked || self.already_asking(&from) {
            return;
        }
        self.loading = true;
        self.asked_from = from.clone();
        self.changed();
        crate::hub::with_session(self.tab_id, |s| s.ask_rebase_plan(from.clone()));
    }

    /// Puts the plan away. Nothing ran, and nothing asks — the plan is a
    /// draft (デザイン規約 §可否・警告の出し場所). Over an accepted answer too:
    /// the callers that reach it then are the ones whose plan is gone (the
    /// tab leaving its worktree), and the answer goes with it. A reader's
    /// own discard of a composed plan is a held press, which an answer
    /// standing refuses ([`Self::accept_discard`]).
    #[qslot]
    fn cancel_plan(&mut self) {
        self.close();
    }

    /// Asks again how many of the plan's rows a remote already has, for
    /// refs that moved under the open plan; the answer lands on
    /// `pushedCount`, matched by range.
    ///
    /// Call it on `NavSectionModel.refsMoved`, not the tick — the read is
    /// a `rev-list`, and on the tick it would poll at the status rate.
    #[qslot]
    fn refresh_pushed(&mut self) {
        if !self.active || self.publish_range.is_empty() {
            return;
        }
        let range = self.publish_range.clone();
        crate::hub::with_session(self.tab_id, |s| s.check_plan_published(range.clone()));
    }

    /// The verb menu on row `row` (`RebasePlanPane`), asked as it opens and
    /// frozen while it stands (デザイン規約 §メニュー): [`Self::step_answer`].
    #[qslot]
    fn step_menu(&mut self, row: i32) -> One<MenuAnswer> {
        One::new(self.step_answer(row))
    }

    /// Sets row `row`'s verb; a fold with nowhere to land is refused (for
    /// callers that skip the menu's greying). Leaving `reword` drops the typed
    /// draft: kept invisibly, it would resurface on the next reword.
    #[qslot]
    fn set_action(&mut self, row: i32, action: String) {
        let Ok(index) = usize::try_from(row) else {
            return;
        };
        if self.locked {
            return;
        }
        if !ACTIONS.contains(&action.as_str()) {
            return;
        }
        if folds(&action) && !self.fold_lands(index) {
            return;
        }
        let Some(step) = self.steps.get_mut(index) else {
            return;
        };
        if step.action == action {
            return;
        }
        step.action = action;
        if step.action != "reword" {
            step.msg_subject = String::new();
            step.msg_body = String::new();
        }
        step.shown = Self::shown_of(step);
        // A drop can strand a fold above it.
        let mut touched = self.demote_orphan_folds();
        touched.push(index);
        touched.sort_unstable();
        self.notify_runs(touched.into_iter().map(|i| i..=i));
        self.settle();
        self.changed();
    }

    /// Stores row `row`'s reword as the right pane's two boxes type it;
    /// the row's shown subject follows ([`RebasePlanModel::shown_of`]).
    #[qslot]
    fn set_message(&mut self, row: i32, subject: String, body: String) {
        let Ok(index) = usize::try_from(row) else {
            return;
        };
        if self.locked {
            return;
        }
        let Some(step) = self.steps.get_mut(index) else {
            return;
        };
        if step.msg_subject == subject && step.msg_body == body {
            return;
        }
        step.msg_subject = subject;
        step.msg_body = body;
        step.shown = Self::shown_of(step);
        self.notify_runs(std::iter::once(index..=index));
        self.settle();
        self.changed();
    }

    /// The row a commit sits on right now, or -1 where the plan does not
    /// hold it — how `RepoPage.jumpToRef` tells a parent hash inside the
    /// plan from one past the base.
    ///
    /// A linear walk: no index survives a reorder ([`Self::move_step`]).
    #[qslot]
    fn row_of(&mut self, oid_hex: String) -> i32 {
        self.steps
            .iter()
            .position(|step| step.oid_hex == oid_hex)
            .and_then(|row| i32::try_from(row).ok())
            .unwrap_or(-1)
    }

    /// Names the row the page's selection sits on (-1 = none), so the
    /// selection's verb is readable without a role query.
    #[qslot]
    fn select_row(&mut self, row: i32) {
        if self.selected_row == row {
            return;
        }
        self.selected_row = row;
        self.settle();
        self.changed();
    }

    /// Moves row `from` to sit at `to` (display indices), the selection
    /// following its row. A fold the move stranded goes back to `pick`
    /// now, or at the release when between [`Self::begin_move`] and
    /// [`Self::end_move`].
    #[qslot]
    fn move_step(&mut self, from: i32, to: i32) {
        if self.locked || !self.reorder(from, to) {
            return;
        }
        self.settle();
        self.changed();
    }

    /// A reorder by hand has begun. From here to [`Self::end_move`] the
    /// rows move without the fold rule walking them.
    #[qslot]
    fn begin_move(&mut self) {
        if self.locked {
            return;
        }
        self.dragging = true;
    }

    /// The hand let go (or the grab was taken from it): the fold rule is
    /// held once, over where the row landed.
    ///
    /// Not per move: the drag reports every row it crosses, so a `squash`
    /// carried past the oldest row and back would come out `pick` under the
    /// hand, and with the order restored the plan would fall back to not
    /// `dirty` and close the run button. The rule is about where a fold
    /// lands: one reordered down to the oldest row has nothing under it to
    /// fold into and goes back to `pick`. Outside a drag (`set_action`, a
    /// `move_step` out of the bracket) it holds at once.
    #[qslot]
    fn end_move(&mut self) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        if !self.hold_fold_rule() {
            return;
        }
        self.settle();
        self.changed();
    }

    /// Runs the plan as one queued write pinned to the tip it was composed
    /// against (`HistoryWrite::RebaseInteractive`), and puts the draft
    /// away at once — the badge, the WIP landing and the exit card take
    /// over (デザイン規約 §進行中の操作から出る).
    #[qslot]
    fn run_plan(&mut self) {
        // A drag whose release never came (its delegate taken away) leaves
        // the fold rule unheld, and git stops broken on an orphan fold
        // (`cannot 'squash' without a previous commit`).
        self.end_move();
        if self.locked || !self.active || !self.dirty {
            return;
        }
        // A plan with no tip to pin runs nothing, and stays as it was.
        let Some(expect) = self.expect_head else {
            tracing::warn!("turned away: the plan has no tip to pin");
            return;
        };
        // Turned away at its gate, or no session: the plan stays as it was
        // composed, to run again.
        if !self.queue_run(self.onto_oid.clone(), self.todo_steps(), expect, self.root) {
            return;
        }
        self.close();
    }

    /// A held run's last press: the todo is taken as it stands and the plan
    /// locked behind it ([`Self::accept`]); it runs as taken once the press's
    /// floor has passed ([`Self::give_accepted`]). The ticket, 0 where
    /// nothing was taken.
    #[qslot]
    fn accept_run(&mut self) -> i32 {
        // As `run_plan`: a drag whose release never came leaves the fold
        // rule unheld.
        self.end_move();
        let ticket = self.accept(true);
        if ticket != 0 {
            self.changed();
        }
        ticket
    }

    /// A held `Discard`'s last press, taken the same way.
    #[qslot]
    fn accept_discard(&mut self) -> i32 {
        let ticket = self.accept(false);
        if ticket != 0 {
            self.changed();
        }
        ticket
    }

    /// Gives the answer taken under `ticket`, once. Nothing where the plan
    /// was put away since — the tip moved, an operation stood, the tab left
    /// its worktree: the answer went with it.
    #[qslot]
    fn give_accepted(&mut self, ticket: i32) {
        match self.take_accepted(ticket) {
            Some(answer::Answer::Run {
                upstream,
                steps,
                expect,
                root,
            }) => {
                // Turned away: the plan stays, its lock let go with the
                // answer (`take_accepted`).
                if !self.queue_run(upstream, steps, expect, root) {
                    self.changed();
                    return;
                }
                self.close();
            }
            Some(answer::Answer::Discard) => self.close(),
            None => {}
        }
    }

    /// Where the worktree stands as the status now reads it
    /// (`WorktreeModel.standing`), handed on whole by the page on every
    /// report while a plan stands: the operation standing first, then the
    /// tip — either moving puts the plan away.
    #[qslot]
    fn note_standing(&mut self, tree: crate::encode::Standing) {
        self.note_op(tree.op_standing());
        self.note_head(&tree.head_oid);
    }

    /// The branch tip as the status now reads it, fed in by the page on
    /// every report. A tip other than `expect_head` puts the plan away
    /// (core checks again at run time), told on the notice bar
    /// (`The branch tip moved`): a draft over a history that moved does
    /// more harm chased than composed again.
    ///
    /// Two strikes: a status read that began before a tip move can land
    /// after the open carrying the older oid. Reads are single-flight, so
    /// only one such stale report can land — a second disagreement is fresh.
    fn note_head(&mut self, oid_hex: &str) {
        let reported = crate::encode::oid_arg(oid_hex);
        if !self.active || reported.is_none() {
            return;
        }
        if reported == self.expect_head {
            self.head_suspect = false;
            return;
        }
        if !self.head_suspect {
            self.head_suspect = true;
            return;
        }
        self.close();
        self.stale_plan();
    }

    /// Whether the status now reads an operation standing
    /// (`TreeStanding::op_standing`); one under an open plan puts it
    /// away. `note_head` alone misses it — a merge stopped on a conflict
    /// leaves HEAD where it was — and core refusing the run does not take
    /// the button away.
    ///
    /// One strike: a report naming an operation was taken while one stood,
    /// so there is no stale reading to wait out.
    ///
    /// Doubles core's own refusal (`HistoryWrite::RebaseInteractive`) on
    /// purpose: the screen's part is to offer only a button that can be
    /// pressed, so the plan falls closed while an operation stands.
    fn note_op(&mut self, op_standing: bool) {
        if !self.active || !op_standing {
            return;
        }
        self.close();
        self.standing_op();
    }
}
