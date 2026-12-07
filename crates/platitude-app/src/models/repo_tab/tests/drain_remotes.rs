//! What the remotes out of the feed leave the properties QML reads
//! saying — where pushes go and which remote wears the origin mark
//! (`TabMsg::Remotes` in `drain::absorb`).

use super::super::*;

fn remotes(names: &[&str], push_default: &str, checkout_default: &str) -> TabMsg {
    TabMsg::Remotes {
        names: names.iter().map(|name| name.to_string()).collect(),
        urls: names.iter().map(|_| String::new()).collect(),
        owners: platitude_core::remote::Owners::default(),
        push_default: push_default.into(),
        push_default_local: true,
        checkout_default: checkout_default.into(),
    }
}

/// A rename in a terminal moves only the push's key: the badge follows
/// it, and the origin mark waits for both.
#[test]
fn only_a_remote_both_keys_name_is_marked_as_origin() {
    let mut tab = RepoTab::default();
    tab.hear(vec![remotes(&["fork", "origin"], "fork", "fork")]);
    assert_eq!(tab.marked_origin, "fork");

    tab.hear(vec![remotes(&["home", "origin"], "home", "fork")]);
    assert_eq!(tab.push_default, "home", "the badge follows the push's key");
    assert_eq!(tab.marked_origin, "", "the mark is half set");

    tab.hear(vec![remotes(&["origin"], "", "")]);
    assert_eq!(tab.marked_origin, "");
}

#[test]
fn keys_naming_a_missing_remote_mark_nothing() {
    let mut tab = RepoTab::default();
    tab.hear(vec![remotes(&["origin"], "gone", "gone")]);
    assert_eq!(tab.push_default, "");
    assert_eq!(tab.marked_origin, "");
}
