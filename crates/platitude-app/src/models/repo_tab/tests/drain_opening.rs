//! What an opening's answer leaves of the worktree it was about: refused, it
//! is kept for its WORKTREES row to say so (`hub::refusals`), and opened after
//! all it is let go.

use super::super::*;

/// The tab of `repo`, standing in its linked worktree `repo/topic`, and the
/// tab's model with it. The hub is the test's own, on its thread.
fn standing_in_topic() -> RepoTab {
    crate::hub::testkit::installed_tab();
    let tab_id = Hub::with(|hub| hub.reserve_tab("repo/topic".into(), "repo".into())).flatten();
    RepoTab {
        tab_id: tab_id.expect("a tab"),
        ..RepoTab::default()
    }
}

fn refused(worktree_why: &'static str) -> TabMsg {
    TabMsg::OpenFailed {
        kind: "other",
        path: "repo/topic".into(),
        message: String::new(),
        worktree_why,
    }
}

#[test]
fn a_worktree_the_tab_falls_back_from_is_kept_as_refused_until_it_opens() {
    let mut tab = standing_in_topic();
    let why = |tab: &RepoTab| crate::hub::refusals_of(tab.tab_id).why("repo/topic");

    tab.hear(vec![refused("timed-out")]);
    assert_eq!(why(&tab), Some("timed-out"));
    assert_ne!(tab.state, "error", "stood back, not shown");

    tab.hear(vec![TabMsg::Opened {
        title: "topic".into(),
        path: "repo/topic".into(),
        refs_as_files: true,
    }]);
    assert_eq!(why(&tab), None);
}
