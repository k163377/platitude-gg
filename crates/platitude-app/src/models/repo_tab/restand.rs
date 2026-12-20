//! What a tab lets go of when it is stood in another worktree of
//! the repository it is showing (`RepoTab::restand`).

use super::*;

impl RepoTab {
    /// Back to before the worktree being left was read.
    ///
    /// What stays is what the repository answered, which a linked worktree
    /// answers the same: who this tab is and what it is called, remotes,
    /// merge tools and a commit's signature. Not the identity's read: a
    /// worktree's own `config.worktree`, an `includeIf "gitdir:"` or
    /// `"onbranch:"` can answer it otherwise there. Who git records and
    /// whether it can are unread again until the next session's read lands,
    /// and stay so where it fails — nothing greys, a commit waits, the faces
    /// are no one's, and HEAD's author is told from no one
    /// (`compare_head_author`). The signing and merge settings off that read
    /// stay until it replaces them: they only label — the signed mark, a
    /// merge's row —, and what greys by them waits on the people
    /// (`committer_missing`).
    /// Everything else goes, and a field added to this model
    /// belongs here — it is the worktree's, or an answer the
    /// retired sink never delivers (`Hub::let_go_of_session`; of a write it
    /// ran on, a refusal comes, and a landing something kept here waits on —
    /// `TabMsg::LeftAnswered`). The hub's ledgers of the session's writes go
    /// apart, after this (`hub::Tab::session_gone`); what the tab reads off
    /// them is read again here (`settling`, `busy_count`), and the copies
    /// taken of them for bindings go.
    /// `write_seq`, `move_ask_seq`, `told_seq`, `fetch_landed_seq`, `paced_seq` and the discard
    /// log's seqs stay too: the staying page reads them as rises
    /// (`RepoPage.seenWriteSeq`); so do `restore_how`, read at
    /// `restore_seq`'s rise, `amend_watched`, said again to the next
    /// session, and the `settled` ids the log's receipts are asked after.
    ///
    /// Written out, not `*self = Self::default()`: dropping the value
    /// deletes its QObject, and the next slot call aborts ("No proxy").
    pub(super) fn forget_the_worktree(&mut self) {
        self.error = String::new();
        self.error_kind = String::new();
        self.error_path = String::new();
        self.busy_op = String::new();
        self.replaying = false;
        self.merge_tools_loading = false;
        self.remote_branch_asked = Optional::none();
        self.remote_branch_revision = 0;
        self.remote_branch_state = String::new();
        self.remote_branch_tip = String::new();
        self.remote_branch_theirs = 0;
        self.branch_delete_asked = String::new();
        self.branch_delete_merged = String::new();
        self.branch_delete_landed = String::new();
        self.branch_delete_refused = String::new();
        // What a delete took away stays gone until the next session can say
        // what it left (`ops::StandIn::session_gone`): the staying page
        // would draw it back from the listing it holds.
        self.read_stand_in();
        // The ask goes and the answer stays: a read still out answers
        // nowhere, and the page asks again (`RepoPage.standSettled`).
        self.signature_wanted = String::new();
        self.pending_paths = Vec::new();
        self.discard_count = 0;
        self.discard_only = String::new();
        self.head_subject = String::new();
        self.head_body = String::new();
        self.forget_head_author();
        self.author = Person::default();
        self.committer = Person::default();
        self.recordable = platitude_core::identity::Recordable::UNKNOWN;
        self.identity_read = false;
        self.identity_unread = false;
        self.head_message_seq = 0;
        self.amend_empties = false;
        self.last_write_stopped = false;
        self.last_write_aside = false;
        self.last_write_failed_behind = false;
        self.last_write_rewrote.clear();
        self.write_watch = WriteWatch::default();
        self.write_answers = Vec::new();
        self.spent_draft = None;
        self.not_tracked = Vec::new();
        self.rows_moved = Vec::new();
        self.stash_told = Vec::new();
        self.moves_over = Vec::new();
        self.reads_failed = Vec::new();
        self.answers.stand_elsewhere();
        self.diff_reread = crate::ops::DiffReread::default();
        self.tree_seen = 0;
        self.tree_emptied = false;
        self.move_ask_local = String::new();
        self.move_ask_start = String::new();
        self.move_ask_lost = 0;
        self.move_ask_follow = false;
        self.move_ask_tip = String::new();
        self.move_ask_onto = String::new();
        self.paced_worktrees = Vec::new();
        self.auto_fetch_seq = 0;
        self.fetch_failures = 0;
        self.auto_fetch_suspended = false;
        // The retired sink never delivers the settles still owed: the rings
        // stop, and the count goes to the stand alone (below). The writes
        // stay out, the hub's: they run on to git's answer, read as the
        // worktree stood in sees them, and settle nothing here
        // (`ops::Outs::close_all_elsewhere`).
        self.unshown.clear();
        // Nor the answers the stage presses wait for: they went with the
        // session (`ops::StageAhead::session_gone`). The lists draw the next
        // session's status as it lands; nothing here has them draw again.
        self.staging_all_out = false;
        self.staging_moving = Vec::new();
        self.staging_unseen = false;
        self.staging_rows_unseen = false;
        self.ahead_unseen = false;
        self.diff_writes_out = false;
        // Last, the one thing this leaves standing: one command in flight
        // until the new session says where it is (`RepoTab::standing`). The
        // hub's record of the stand begins as the worktree's model forgets
        // in turn (`hub::tree_forgotten`), in this same call of the page's.
        self.commit_waits = true;
        self.standing = true;
        self.read_unshown();
    }

    /// Behind the `restand` slot: forgets the worktree being left, then tells
    /// QML what moved.
    pub(super) fn restand_told(&mut self) {
        self.telling_own_notifies(|tab| {
            tab.forget_the_worktree();
            tab.changed();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worktree left takes its answers with it: the page arriving
    /// acts on none of them.
    #[test]
    fn standing_elsewhere_leaves_no_answer_to_act_on() {
        let mut tab = RepoTab {
            write_answers: vec![WriteAnswer {
                own_words: String::new(),
                id: 1,
                kind: platitude_core::OperationKind::Push,
                landed: false,
                stopped: false,
                at_tip: false,
                failed_behind: false,
                rewrote: Vec::new(),
                error: "! [rejected]".into(),
                head_seq: 0,
                kept: false,
                report: Some(Reported {
                    kind: "update-rule".into(),
                    remote: "origin".into(),
                    name: "main".into(),
                    fact: "main".into(),
                    files: Vec::new(),
                }),
                press: None,
                left: false,
            }],
            ..RepoTab::default()
        };
        assert_eq!(tab.answer_meanings().len(), 1);
        assert_eq!(tab.refusals().len(), 1);
        tab.forget_the_worktree();
        assert_eq!(tab.answer_meanings().len(), 0);
        assert_eq!(tab.refusals().len(), 0, "nor a refusal to tell");
    }

    /// The card's last plain delete goes with the worktree: whichever name
    /// it left its row read by, landed or refused, is empty in the one
    /// stood in.
    #[test]
    fn standing_elsewhere_names_no_plain_delete() {
        for error in ["", "error: the branch 'feature' is not fully merged"] {
            let mut tab = RepoTab::default();
            tab.arm_branch_delete("feature", Some(7));
            tab.settle_write(
                7,
                platitude_core::OperationKind::Branch,
                (error.into(), String::new()),
                None,
                1,
                0,
            );
            let named = |tab: &RepoTab| {
                [
                    tab.branch_delete_landed.clone(),
                    tab.branch_delete_refused.clone(),
                ]
            };
            assert!(named(&tab).contains(&"feature".to_string()), "{error}");
            tab.forget_the_worktree();
            assert_eq!(named(&tab), ["", ""], "{error}");
        }
    }

    /// Whether git can record a commit goes with the worktree: the one
    /// stood in may answer otherwise (`config.worktree`, `includeIf`), so
    /// until its read lands nothing is said missing, and a commit waits.
    #[test]
    fn standing_elsewhere_unreads_whether_a_commit_can_be_recorded() {
        let mut tab = RepoTab {
            recordable: platitude_core::identity::Recordable::default(),
            identity_read: true,
            ..RepoTab::default()
        };
        assert!(tab.identity_missing() && tab.committer_missing());
        tab.forget_the_worktree();
        assert!(!tab.identity_read, "a commit waits for the next read");
        assert!(!tab.identity_missing() && !tab.committer_missing());
        assert!(tab.identity_ready());
    }

    /// A run's watch is the worktree's too: standing elsewhere puts it to
    /// sleep, holding nothing — the write it held went with that session.
    #[test]
    fn standing_elsewhere_puts_the_watch_to_sleep() {
        let mut tab = RepoTab::default();
        assert!(tab.write_watch.arm("probe").is_none());
        tab.write_watch.asked(Some(7));
        tab.forget_the_worktree();
        assert_eq!(tab.write_watch.stage(), "asleep");
        assert_eq!(tab.write_watch.id(), 0);
    }

    /// A breach is about the write that session held, so it goes with it
    /// (`write_watch`): the watch is the worktree's, and the one stood in
    /// arms from nothing — the run itself ended on the breach
    /// (`WriteContract.broke`).
    #[test]
    fn standing_elsewhere_takes_a_breach_with_it() {
        let mut tab = RepoTab::default();
        assert!(tab.write_watch.arm("press").is_none());
        tab.write_watch.asked(Some(7));
        tab.write_watch.input_went();
        assert!(tab.write_watch.arm("second").is_some(), "the breach");
        assert_eq!(tab.write_watch.run_stage(), "broken");

        tab.forget_the_worktree();
        assert_ne!(tab.write_watch.run_stage(), "broken");
        assert_eq!(tab.write_watch.wanted(), "");
        assert!(tab.write_watch.arm("press").is_none(), "armed again");
    }
}
