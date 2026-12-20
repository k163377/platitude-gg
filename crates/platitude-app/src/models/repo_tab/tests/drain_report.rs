//! What a report riding an answer leaves the properties QML reads
//! saying — the kind the page picks its two lines from, and the names
//! the first of them is written from (`drain::settle_write`).

use super::super::*;
use super::drain_inputs::{no_answer, reported, settle};
use platitude_core::OperationKind as K;
use platitude_core::{RemoteWhy, StopPress};

/// The report the last refusal brought (`refusals()`), as the page reads
/// it into the bar.
fn report(tab: &RepoTab) -> Reported {
    tab.refusals()
        .last()
        .and_then(|refusal| refusal.report.clone())
        .expect("a report")
}

/// Whether git turned down the last of this worktree's writes the notify
/// answered (`answerMeanings()`).
fn turned_down(tab: &RepoTab) -> bool {
    tab.answer_meanings()
        .last()
        .is_some_and(|meaning| !meaning.answer.landed)
}

/// The page words both lines itself (`ReportWords.writeReported`,
/// `ReportWords.writeReportedWhy`); the far side's words are the log's.
#[test]
fn a_refusal_the_far_side_made_arrives_as_something_to_report() {
    let mut tab = RepoTab::default();
    settle(
        &mut tab,
        K::Push,
        "`git push` exited with code 1: remote: error: Cannot delete a protected branch",
        Some(platitude_core::WriteReport::on_remote(
            ReportKind::RemoteDelete(RemoteWhy::Rule),
            "origin",
            "main",
        )),
    );
    assert!(turned_down(&tab), "nothing happened over there");
    assert_eq!(report(&tab).kind, "delete-rule");
    assert_eq!(report(&tab).remote, "origin");
    assert_eq!(report(&tab).name, "main");
    assert_eq!(report(&tab).fact, "");

    // And it goes with its answer: a report left standing would come
    // back up under the next write.
    tab.hear(vec![no_answer()]);
    assert!(tab.refusals().is_empty());
}

/// What was asked and what for, as two words: the heading turns on the
/// first, the line under it on the second. A `match`, so a reason added to
/// core stops the build here.
#[test]
fn a_far_side_refusal_is_named_by_what_was_asked_and_what_for() {
    let why_word = |why: RemoteWhy| match why {
        RemoteWhy::Rule => "rule",
        RemoteWhy::Rewrite => "rewrite",
        RemoteWhy::NoDeletes => "no-deletes",
        RemoteWhy::CheckedOut => "checked-out",
        RemoteWhy::Current => "current",
        RemoteWhy::TooLarge => "too-large",
        RemoteWhy::Shallow => "shallow",
        RemoteWhy::Locked => "locked",
        RemoteWhy::Other => "refused",
    };
    for why in [
        RemoteWhy::Rule,
        RemoteWhy::Rewrite,
        RemoteWhy::NoDeletes,
        RemoteWhy::CheckedOut,
        RemoteWhy::Current,
        RemoteWhy::TooLarge,
        RemoteWhy::Shallow,
        RemoteWhy::Locked,
        RemoteWhy::Other,
    ] {
        for (kind, asked) in [
            (ReportKind::RemoteUpdate(why), "update"),
            (ReportKind::RemoteDelete(why), "delete"),
        ] {
            let mut tab = RepoTab::default();
            settle(
                &mut tab,
                K::Push,
                "! [remote rejected]",
                Some(platitude_core::WriteReport::on_remote(
                    kind, "origin", "main",
                )),
            );
            assert_eq!(report(&tab).kind, format!("{asked}-{}", why_word(why)));
        }
    }
}

/// What was pressed and what became of the stop it was made on, or that one
/// was found standing, as two words — the operation the line names beside
/// them, and the branch a move's heading does. A `match`, so a press added to
/// core stops the build here.
#[test]
fn a_press_on_a_stop_is_named_by_what_it_was_and_what_became_of_the_stop() {
    use platitude_core::report;
    let asked = |press: StopPress| match press {
        StopPress::WayOut => ("", ""),
        StopPress::Leave => ("move-", "topic"),
        StopPress::Commit => ("commit-", ""),
        StopPress::Amend => ("amend-", ""),
        StopPress::Reword => ("reword-", ""),
        StopPress::Stage => ("stage-", ""),
        StopPress::Unstage => ("unstage-", ""),
        StopPress::Stash => ("stash-", ""),
        StopPress::Reset => ("reset-", ""),
        StopPress::Merge => ("merge-", ""),
        StopPress::CherryPick => ("cherry-pick-", ""),
        StopPress::Revert => ("revert-", ""),
        StopPress::Rebase => ("rebase-", ""),
        StopPress::Squash => ("squash-", ""),
        StopPress::Drop => ("drop-", ""),
        StopPress::Pull => ("pull-", ""),
    };
    let mut cases = Vec::new();
    for press in [
        StopPress::WayOut,
        StopPress::Leave,
        StopPress::Commit,
        StopPress::Amend,
        StopPress::Reword,
        StopPress::Stage,
        StopPress::Unstage,
        StopPress::Stash,
        StopPress::Reset,
        StopPress::Merge,
        StopPress::CherryPick,
        StopPress::Revert,
        StopPress::Rebase,
        StopPress::Squash,
        StopPress::Drop,
        StopPress::Pull,
    ] {
        let (asked, landing) = asked(press);
        cases.push((
            report::while_standing(press, landing, "rebase"),
            format!("{asked}standing"),
            landing,
        ));
        cases.push((
            report::stop_moved(press, landing, "rebase"),
            format!("{asked}stop-moved"),
            landing,
        ));
        cases.push((
            report::stop_ended(press, landing, "rebase"),
            format!("{asked}stop-ended"),
            landing,
        ));
    }
    for (refused, named, name) in cases {
        let mut tab = RepoTab::default();
        settle(
            &mut tab,
            K::Checkout,
            refused.to_string(),
            refused.report().cloned(),
        );
        let report = report(&tab);
        assert_eq!(
            (report.kind, report.name.as_str(), report.fact.as_str()),
            (named, name, "rebase")
        );
    }
}

#[test]
fn a_stale_push_and_a_refused_commit_name_themselves_too() {
    let mut tab = RepoTab::default();
    settle(
        &mut tab,
        K::Push,
        "! [rejected] (fetch first)",
        Some(platitude_core::WriteReport::on_remote(
            ReportKind::Outdated,
            "origin",
            "main",
        )),
    );
    assert_eq!(report(&tab).kind, "outdated");
    assert_eq!(report(&tab).remote, "origin");
    assert_eq!(report(&tab).name, "main");

    for (kind, named) in [
        (ReportKind::Commit, "commit"),
        (ReportKind::CommitHook, "commit-hook"),
        (ReportKind::CommitUnsigned, "commit-unsigned"),
        (ReportKind::CommitLocked, "commit-locked"),
    ] {
        settle(
            &mut tab,
            K::Commit,
            "`git commit` exited with code 1",
            Some(platitude_core::WriteReport::local(kind)),
        );
        assert_eq!(report(&tab).kind, named);
        assert_eq!(
            (
                report(&tab).remote.as_str(),
                report(&tab).name.as_str(),
                report(&tab).fact.as_str(),
            ),
            ("", "", ""),
            "{named}: nothing over a network, no ref, no words"
        );
    }
}

fn out(code: i32, stderr: &str) -> platitude_core::GitOutput {
    platitude_core::GitOutput {
        code,
        stderr: stderr.as_bytes().to_vec(),
        ..Default::default()
    }
}

/// git's words over an index another git holds.
const LOCK: &str = "Unable to create 'C:/t/.git/index.lock': File exists.";

/// Lands each report as a write's answer: the page picks both lines by
/// these names (`ReportWords.writeReported`, `ReportWords.writeReportedWhy`), and a
/// worktree's carries the one fact its line names.
fn reach_the_page(reports: Vec<(platitude_core::GitError, &str, &str)>) {
    for (refused, named, fact) in reports {
        let mut tab = RepoTab::default();
        settle(
            &mut tab,
            K::Stash,
            refused.to_string(),
            refused.report().cloned(),
        );
        assert_eq!(report(&tab).kind, named);
        assert_eq!(report(&tab).fact, fact, "{named}");
    }
}

/// What another git's index lock comes back as, from core's producers: the
/// lock's report for each verb that met it.
#[test]
fn a_lock_reaches_the_page_under_the_name_of_the_verb_that_met_it() {
    use platitude_core::report;
    let local = |kind| {
        report::reported(
            report::WriteReport::local(kind),
            "git".into(),
            &out(128, LOCK),
        )
    };
    reach_the_page(vec![
        (
            report::carried_refused("topic", "git stash apply".into(), &out(1, LOCK)),
            "carried-locked",
            "",
        ),
        (local(ReportKind::StageLocked), "stage-locked", ""),
        (local(ReportKind::UnstageLocked), "unstage-locked", ""),
        (local(ReportKind::DiscardLocked), "discard-locked", ""),
    ]);
}

/// The rest git's run brings back — a replay, a rename, a stash, a
/// worktree — from core's producers.
#[test]
fn the_refusals_only_gits_run_tells_reach_the_page_under_their_names() {
    use platitude_core::report;
    let rewrite = |kind| report::rewrite_refused(kind, "git rebase".into(), 1, String::new());
    let failed = platitude_core::GitError::Failed {
        command: "git stash store".into(),
        code: 1,
        stderr: "Unable to create 'C:/t/.git/refs/stash.lock': File exists.".into(),
    };
    let refused_with = |stderr: &str| platitude_core::GitError::Failed {
        command: "git stash drop".into(),
        code: 1,
        stderr: stderr.into(),
    };
    reach_the_page(vec![
        (rewrite(ReportKind::RewritePreRebase), "pre-rebase", ""),
        (rewrite(ReportKind::RewriteUnsigned), "rewrite-unsigned", ""),
        (
            rewrite(ReportKind::RewriteCommitHook),
            "rewrite-commit-hook",
            "",
        ),
        (rewrite(ReportKind::RewriteLocked), "rewrite-locked", ""),
        (
            rewrite(ReportKind::RewriteUntrackedInTheWay),
            "rewrite-untracked",
            "",
        ),
        (
            report::half_renamed("v1", refused_with("error: Could not drop stash entry")),
            "half-rename",
            "",
        ),
        (
            report::half_renamed("v1", refused_with(LOCK)),
            "half-rename",
            "",
        ),
        (report::stash_not_renamed(failed), "stash-rename-locked", ""),
        (report::stash_gone("9f4a21c0"), "stash-gone", ""),
        (
            report::stash_half_applied(platitude_core::GitError::Failed {
                command: "git checkout-index --all".into(),
                code: 1,
                stderr: "u.txt already exists, no checkout".into(),
            }),
            "stash-half",
            "",
        ),
        (
            report::worktree_not_removed("wt", "git".into(), &out(128, ""), true),
            "worktree-locked",
            "",
        ),
        (
            report::worktree_not_added("wt", "git".into(), &out(128, ""), Some("topic")),
            "worktree-branch-left",
            "topic",
        ),
        (
            report::worktree_hook_failed("wt", "git".into(), &out(2, "")),
            "worktree-hook",
            "",
        ),
    ]);
}

/// The kind is all the page writes both lines from
/// (`ReportWords.rewriteRefusedWhy`). Read off core's producers
/// (`platitude_core::report`), not a second hand-written list — two
/// tables stay green while they drift apart.
#[test]
fn every_withheld_rewrite_reaches_the_page_under_its_own_name() {
    use platitude_core::report;
    // Four refused through a fold, one through a drop; the id only
    // reaches the log's sentence.
    let refused = [
        (K::Squash, report::rewrite_across_merge(), "across-merge"),
        (
            K::Squash,
            report::rewrite_off_branch("9f4a21c0"),
            "off-branch",
        ),
        (
            K::Squash,
            report::fold_first_commit("9f4a21c0"),
            "fold-first",
        ),
        (
            K::Squash,
            report::rewrite_unfetched_base(),
            "unfetched-base",
        ),
        (K::Drop, report::drop_all_commits(), "drop-all"),
    ];
    for (kind, withheld, named) in refused {
        let mut tab = RepoTab::default();
        settle(
            &mut tab,
            kind,
            withheld.to_string(),
            withheld.report().cloned(),
        );
        assert!(turned_down(&tab), "{named}: nothing was rewritten");
        assert_eq!(report(&tab).kind, named);
        assert_eq!(
            (
                report(&tab).remote.as_str(),
                report(&tab).name.as_str(),
                report(&tab).fact.as_str(),
            ),
            ("", "", ""),
            "{named}: nothing over a network, no ref, and nobody else's words to quote"
        );
    }
}

/// One `ReportWords.rewriteRefusedWhy` answers both doors, so a spelling that
/// drifts on either side leaves that door's bar without its second line.
/// A `match` over the refusals, so a fourth added to core stops the build
/// here.
#[test]
fn the_plan_door_names_the_same_refused_history_the_same_way() {
    use platitude_core::rebase_plan::PlanRefusal;

    for refusal in [
        PlanRefusal::AcrossMerge,
        PlanRefusal::OffBranch,
        PlanRefusal::UnfetchedBase,
    ] {
        // The row menu's answer for the same history, from core's
        // producer.
        let withheld = match refusal {
            PlanRefusal::AcrossMerge => platitude_core::report::rewrite_across_merge(),
            PlanRefusal::OffBranch => platitude_core::report::rewrite_off_branch("9f4a21c0"),
            PlanRefusal::UnfetchedBase => platitude_core::report::rewrite_unfetched_base(),
        };
        let mut tab = RepoTab::default();
        settle(
            &mut tab,
            K::Squash,
            withheld.to_string(),
            withheld.report().cloned(),
        );
        assert_eq!(
            crate::models::rebase_plan::refusal_kind(refusal),
            report(&tab).kind,
            "the two doors have to hand the page one name for one history"
        );
    }
}

/// A worktree a menu asked for answers to its own press, over the
/// fetch beside it, with its report and the folder it was to be made in:
/// the page stands the tab there on a landing and reports a refusal
/// without the log (`RepoPage.absorbWorktreeAnswer`).
#[test]
fn the_worktree_a_menu_asked_for_is_answered_by_name_with_its_report() {
    let mut tab = RepoTab::default();
    tab.answers.asked(
        Some(7),
        crate::ops::Asked::WorktreeAdd {
            path: "C:/work/repo.worktrees/hotfix-patch".into(),
        },
    );
    let refused = platitude_core::WriteReport::about(ReportKind::WorktreeNotAdded, "hotfix-patch");
    tab.hear(vec![reported(
        7,
        K::Worktree,
        "git worktree add exited with code 255",
        Some(refused),
    )]);
    let added = (*tab.worktree_answer()).clone().expect("its own answer");
    let answer = &added.answer;
    assert!(!answer.landed);
    assert_eq!(
        answer.report.as_ref().expect("a report").kind,
        "worktree-not-added"
    );
    assert_eq!(
        answer.report.as_ref().expect("a report").name,
        "hotfix-patch"
    );
    assert_eq!(
        added.path, "C:/work/repo.worktrees/hotfix-patch",
        "the folder the press was for"
    );
    assert_eq!(tab.refusals().len(), 1, "told once");

    tab.hear(vec![no_answer()]);
    assert_eq!(*tab.worktree_answer(), None, "told once");
}

/// A worktree's folder renamed from a name box answers to its own press,
/// with its report — the bar says it, the box keeps the name — and the
/// folders the press named, and to nobody else's.
#[test]
fn a_renamed_worktree_is_answered_by_name() {
    let mut tab = RepoTab::default();
    tab.answers.asked(
        Some(9),
        crate::ops::Asked::WorktreeMove {
            from: "c:/work/loose".into(),
            to: "c:/work/renamed".into(),
            standing: true,
            at: crate::ops::NameBox::Graph,
        },
    );
    let refused = platitude_core::WriteReport::about(ReportKind::WorktreeNotRenamed, "loose");
    tab.hear(vec![reported(
        9,
        K::Worktree,
        "git worktree move exited with code 128",
        Some(refused),
    )]);
    assert!(tab.rename_answers().is_empty(), "no ref's rename");
    let moves = tab.worktree_move_answers();
    let [moved] = &*moves else {
        panic!("one answer to a name box: {moves:?}");
    };
    assert!(moved.graph && moved.told, "told to its own box");
    assert_eq!(
        moved.follow.as_deref(),
        Some("c:/work/loose"),
        "refused, the tab stands in the folder it stood in"
    );
    let answer = &moved.answer;
    assert!(!answer.landed);
    assert_eq!(
        answer.report.as_ref().expect("a report").kind,
        "worktree-not-renamed"
    );
    assert_eq!(answer.report.as_ref().expect("a report").name, "loose");
    assert_eq!(
        *tab.worktree_answer(),
        None,
        "not the made worktree's answer"
    );
    assert_eq!(tab.refusals().len(), 1, "told once");
}

/// The press writes down whether this tab stands in the worktree it renames
/// — however the tab and git spell the folder — and that tab stands again on
/// the answer (`RepoPage.absorbWorktreeMove`).
#[test]
fn a_rename_press_says_whether_the_tab_stands_in_that_worktree() {
    let tab = RepoTab {
        repo_path: "C:\\Work\\Loose".into(),
        ..RepoTab::default()
    };
    assert!(tab.stands_in("c:/work/loose"), "the tab's own worktree");
    assert!(!tab.stands_in("c:/work/loose-twin"), "another worktree");
}

/// An identity read that failed is an answer too: the commit button stops
/// waiting on a running command and says the name and email could not be
/// read — until a read lands (`TabMsg::AuthorUnread`). The only net for
/// it: no preset can make the read fail.
#[test]
fn an_identity_that_could_not_be_read_is_an_answer() {
    let mut tab = RepoTab::default();
    assert!(!tab.identity_read, "nothing read yet");

    tab.hear(vec![TabMsg::AuthorUnread]);
    assert!(tab.identity_read, "the button waits no longer");
    assert!(tab.identity_unread);

    let ada = Some(platitude_core::identity::Identity {
        name: Some("Ada".into()),
        email: Some("ada@example.com".into()),
    });
    tab.hear(vec![TabMsg::Author {
        recorded: platitude_core::identity::Recorded {
            author: ada.clone(),
            committer: ada,
        },
        merge_ff: platitude_core::identity::MergeFf::default(),
        sign_commits: false,
        signing_format: String::new(),
    }]);
    assert!(tab.identity_read && tab.identity_ready());
    assert!(!tab.identity_unread, "the read that landed answers instead");
}

/// A write the tab left running in the worktree it stood in, turned down
/// after the tab stood elsewhere (`TabMsg::LeftAnswered`), no press here
/// waiting on it: the page reads it as a refusal nobody pressed for, in its
/// turn among the refusals — never acted on for its kind here — and nothing
/// of the writes out here moves for it.
#[test]
fn a_refusal_of_a_worktree_left_is_told_as_nobodys() {
    let mut tab = RepoTab::default();
    tab.put_out(4, None);
    let busy = tab.busy_count;
    let hook = platitude_core::WriteReport::on_remote(ReportKind::PrePush, "origin", "main");
    tab.hear(vec![
        TabMsg::LeftAnswered {
            own_words: String::new(),
            id: 31,
            kind: K::Push,
            error: "lint: 1 problem found, nothing pushed".into(),
            report: Some(hook),
        },
        TabMsg::WriteState {
            own_words: String::new(),
            id: 4,
            kind: K::Checkout,
            running: false,
            error: String::new(),
            report: None,
            head_seq: 1,
            reads_from: 0,
        },
    ]);
    let refusals = tab.refusals();
    let [refusal] = &*refusals else {
        panic!("one refusal nobody here pressed for: {refusals:?}");
    };
    let report = refusal.report.as_ref().expect("the bar's report");
    assert_eq!(
        (report.kind.as_str(), report.name.as_str()),
        ("pre-push", "main")
    );
    assert!(
        !turned_down(&tab) && tab.answer_meanings().len() == 1,
        "acted on for its kind: this worktree's landing alone"
    );
    assert_eq!(tab.write_seq, 2, "two answers the page reads");
    assert!(tab.push_answers().is_empty(), "no press here is answered");

    let mut tab = RepoTab::default();
    tab.put_out(4, None);
    tab.hear(vec![TabMsg::LeftAnswered {
        own_words: String::new(),
        id: 32,
        kind: K::Push,
        error: "lint: 1 problem found, nothing pushed".into(),
        report: None,
    }]);
    assert_eq!(tab.busy_count, busy, "no write of this session's ended");
    assert_eq!(tab.outs.borrow().open_ids(), [4], "nor did one settle");
    let refusals = tab.refusals();
    let [refusal] = &*refusals else {
        panic!("one refusal: {refusals:?}");
    };
    assert_eq!(refusal.error, "lint: 1 problem found, nothing pushed");
    tab.hear(vec![TabMsg::LeftAnswered {
        own_words: String::new(),
        id: 33,
        kind: K::Fetch,
        error: String::new(),
        report: None,
    }]);
    assert_eq!(
        tab.write_seq, 1,
        "a landing nobody here waits on says nothing"
    );

    // With no report, what kept the remote out of reach is named beside
    // git's words.
    tab.hear(vec![TabMsg::LeftAnswered {
        own_words: String::new(),
        id: 34,
        kind: K::Push,
        error: "fatal: could not read Username for 'https://github.com': terminal prompts disabled"
            .into(),
        report: None,
    }]);
    let refusals = tab.refusals();
    let [refusal] = &*refusals else {
        panic!("one refusal: {refusals:?}");
    };
    assert!(refusal.report.is_none());
    assert_eq!(refusal.unreached, "credentials-missing");
}

/// A branch's push pressed here and answered after the tab stood elsewhere
/// (`TabMsg::LeftAnswered`) is its press's answer still: the branch's mark
/// is set by the refusal and put down by a later landing
/// (`PublishFlow.pushFails`, `pushAnswers`), and the refusal is told once,
/// once among the refusals, as its press's.
#[test]
fn a_branchs_push_answered_after_the_tab_left_is_its_press_answer() {
    let mut tab = RepoTab::default();
    for id in [41, 42] {
        tab.answers.asked(
            Some(id),
            crate::ops::Asked::Push {
                branch: "topic".into(),
            },
        );
    }
    tab.forget_the_worktree();
    tab.hear(vec![TabMsg::LeftAnswered {
        own_words: String::new(),
        id: 41,
        kind: K::Push,
        error: "unreachable".into(),
        report: None,
    }]);
    let pushed = |tab: &RepoTab| -> Vec<(String, bool)> {
        tab.push_answers()
            .iter()
            .map(|push| (push.branch.clone(), push.answer.landed))
            .collect()
    };
    assert_eq!(pushed(&tab), [("topic".to_string(), false)]);
    assert_eq!(tab.refusals().len(), 1, "told once");
    assert!(
        tab.answer_meanings().is_empty(),
        "a left worktree's answer means nothing for this screen"
    );
    tab.hear(vec![TabMsg::LeftAnswered {
        own_words: String::new(),
        id: 42,
        kind: K::Push,
        error: String::new(),
        report: None,
    }]);
    assert_eq!(
        pushed(&tab),
        [("topic".to_string(), true)],
        "landed: the mark goes"
    );
}

/// Which of this notify's answers put `RepoPage.moveLanding` down
/// (`AnswerMeaning::move_refused`), in the order they came.
fn moves_refused(tab: &RepoTab) -> Vec<bool> {
    tab.answer_meanings()
        .iter()
        .map(|meaning| meaning.move_refused)
        .collect()
}

/// A refused move puts the landing down whatever else the notify carried,
/// and wherever it came among them.
#[test]
fn a_refused_move_is_said_whatever_lands_beside_it() {
    let answer = |id, kind, error: &str| TabMsg::WriteState {
        own_words: String::new(),
        id,
        kind,
        running: false,
        error: error.into(),
        report: None,
        head_seq: 1,
        reads_from: 0,
    };
    let refused = || answer(51, K::Checkout, "fatal: a branch named 'x' already exists");
    let fetched = || answer(52, K::Fetch, "");
    for (order, said) in [
        (vec![refused(), fetched()], [true, false]),
        (vec![fetched(), refused()], [false, true]),
    ] {
        let mut tab = RepoTab::default();
        tab.hear(order);
        assert_eq!(moves_refused(&tab), said);
        tab.hear(vec![answer(53, K::Fetch, "")]);
        assert_eq!(moves_refused(&tab), [false], "put down with the notify");
    }
}

/// Only a move here that git turned down: a landed one, another write's
/// refusal and a left worktree's refused move send nothing away.
#[test]
fn only_a_refused_move_here_puts_the_landing_down() {
    let answer = |kind, error: &str| TabMsg::WriteState {
        own_words: String::new(),
        id: 61,
        kind,
        running: false,
        error: error.into(),
        report: None,
        head_seq: 1,
        reads_from: 0,
    };
    let left = || TabMsg::LeftAnswered {
        own_words: String::new(),
        id: 62,
        kind: K::Checkout,
        error: "fatal: invalid reference".into(),
        report: None,
    };
    for (what, msg) in [
        ("landed", answer(K::Checkout, "")),
        ("another write's", answer(K::Push, "! [rejected]")),
        ("a left worktree's", left()),
    ] {
        let mut tab = RepoTab::default();
        tab.hear(vec![msg]);
        assert!(!moves_refused(&tab).contains(&true), "{what}");
    }
}

/// A merge's landing with the row's ref elsewhere rides one notify, as a
/// stash's told landing does: the page reads it on the rise
/// (`RepoPage.tellRowMoved`), and the next notify takes it down.
#[test]
fn a_moved_row_rises_once_with_the_notify_that_carries_it() {
    let mut tab = RepoTab::default();
    tab.hear(vec![TabMsg::RowRefMoved(crate::encode::RowMoved {
        rebase: false,
        space: "branch".to_string(),
        name: "release".to_string(),
        row: "01234567".to_string(),
    })]);
    assert_eq!(tab.told_seq, 1);
    assert_eq!(
        tab.rows_moved
            .iter()
            .map(|moved| moved.name.as_str())
            .collect::<Vec<_>>(),
        ["release"]
    );
    tab.hear(vec![]);
    assert_eq!(tab.told_seq, 1, "nothing told");
    assert!(tab.rows_moved.is_empty());
}

/// A stash's landing told rides one notify: its seq rises with it, and not
/// with a notify after that carries nothing to tell — the page reads the
/// told notices on the rise alone (`RepoPage.absorbTold`).
#[test]
fn a_told_notice_rises_once_with_the_notify_that_carries_it() {
    let mut tab = RepoTab::default();
    tab.hear(vec![stash_told(7, "a.txt")]);
    assert_eq!(tab.told_seq, 1);
    assert_eq!(tab.stash_told.len(), 1);
    assert_eq!(
        tab.stash_told[0].id, 7,
        "the write whose rows the report sends the reader to"
    );
    tab.hear(vec![]);
    assert_eq!(tab.told_seq, 1, "nothing told");
    assert!(tab.stash_told.is_empty());
}

/// A pop's landing with `file` in conflict (`TabMsg::StashTold`).
fn stash_told(id: u64, file: &str) -> TabMsg {
    TabMsg::StashTold {
        id,
        report: platitude_core::report::stash_kept(&[file.to_string()]),
    }
}

/// Two of a kind told in one notify are both there for the page, in the
/// order they came: each is a notice of its own (`NoticeStack`), and one
/// place for the kind would lose the first.
#[test]
fn two_of_a_kind_told_in_one_notify_are_both_kept() {
    let moved = |name: &str| {
        TabMsg::RowRefMoved(crate::encode::RowMoved {
            name: name.to_string(),
            ..Default::default()
        })
    };
    let untracked = |local: &str| {
        TabMsg::NotTracking(crate::encode::NotTracked {
            local: local.to_string(),
            ..Default::default()
        })
    };
    let over = |local: &str| TabMsg::MoveRanOver {
        local: local.to_string(),
        count: 1,
    };
    let mut tab = RepoTab::default();
    tab.hear(vec![
        stash_told(1, "a"),
        moved("a"),
        untracked("a"),
        over("a"),
        failed_read("a", false),
        stash_told(2, "b"),
        moved("b"),
        untracked("b"),
        over("b"),
        failed_read("b", false),
    ]);
    assert_eq!(tab.told_seq, 1, "one notify");
    let stashes: Vec<_> = tab
        .stash_told
        .iter()
        .map(|told| told.report.files.clone())
        .collect();
    assert_eq!(stashes, [["a"], ["b"]]);
    let names = |list: Vec<&String>| list.into_iter().cloned().collect::<Vec<_>>();
    assert_eq!(
        names(tab.rows_moved.iter().map(|m| &m.name).collect()),
        ["a", "b"]
    );
    assert_eq!(
        names(tab.not_tracked.iter().map(|t| &t.local).collect()),
        ["a", "b"]
    );
    assert_eq!(
        names(tab.moves_over.iter().map(|m| &m.local).collect()),
        ["a", "b"]
    );
    assert_eq!(
        names(tab.reads_failed.iter().map(|r| &r.op).collect()),
        ["a", "b"]
    );
}

/// A read that failed (`TabMsg::ReadFailed`).
fn failed_read(op: &str, quiet: bool) -> TabMsg {
    TabMsg::ReadFailed {
        op: op.to_string(),
        own_words: String::new(),
        command: format!("git {op}"),
        quiet,
    }
}

/// A failed read nobody is to be told of — one told already, going on —
/// raises nothing for the page to read.
#[test]
fn a_quiet_failure_is_not_told() {
    let mut tab = RepoTab::default();
    tab.hear(vec![failed_read("status", true)]);
    assert_eq!(tab.told_seq, 0);
    assert!(tab.reads_failed.is_empty());
}
