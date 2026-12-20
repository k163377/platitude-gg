//! Whom an amend's commit button names: HEAD's author against the people
//! git would record (`state::compare_head_author`) — offered to take over
//! where the author git records is another, and stacked as a second face
//! only where the committer it records is another person as `.mailmap`
//! spells both.

use super::super::*;
use platitude_core::identity::{Identity, MergeFf, Recordable, Recorded};

fn person(name: &str, email: &str) -> Option<Identity> {
    Some(Identity {
        name: Some(name.into()),
        email: Some(email.into()),
    })
}

/// The identity's read: git records `author` and `committer`.
fn read(author: Option<Identity>, committer: Option<Identity>) -> TabMsg {
    TabMsg::Author {
        recorded: Recorded { author, committer },
        merge_ff: MergeFf::default(),
        sign_commits: false,
        signing_format: String::new(),
    }
}

/// The identity's read where one person is both, as git records them.
fn recorded(name: &str, email: &str) -> TabMsg {
    read(person(name, email), person(name, email))
}

/// The identity where one person is both, as recorded, then as `.mailmap`
/// spells them — two reads.
fn identity(name: &str, email: &str, shown_name: &str, shown_email: &str) -> Vec<TabMsg> {
    vec![
        recorded(name, email),
        TabMsg::AuthorShown {
            shown: Recorded {
                author: person(shown_name, shown_email),
                committer: person(shown_name, shown_email),
            },
        },
    ]
}

fn head(name: &str, email: &str, shown_name: &str, shown_email: &str) -> Vec<TabMsg> {
    vec![TabMsg::HeadAuthor {
        author: platitude_core::commit::HeadAuthor {
            oid: None,
            name: name.into(),
            email: email.into(),
            shown_name: shown_name.into(),
            shown_email: shown_email.into(),
        },
    }]
}

/// Someone else's commit: offered, and two faces.
#[test]
fn another_persons_head_is_offered_and_wears_both_faces() {
    let mut tab = RepoTab::default();
    tab.hear(identity(
        "Demo User",
        "demo@example.com",
        "Demo User",
        "demo@example.com",
    ));
    tab.hear(head(
        "Yuki Tanaka",
        "yuki@example.com",
        "Yuki Tanaka",
        "yuki@example.com",
    ));
    assert!(tab.head_author_differs);
    assert!(tab.head_author_another);
}

/// The identity's own old address, which `.mailmap` folds into the one
/// recorded: git records the old one, so taking it over is offered, under
/// one face.
#[test]
fn an_old_address_mailmap_folds_into_the_identitys_is_one_face() {
    let mut tab = RepoTab::default();
    tab.hear(identity(
        "Demo User",
        "demo@example.com",
        "Demo User",
        "demo@example.com",
    ));
    tab.hear(head(
        "Demo User",
        "demo@old.example.com",
        "Demo User",
        "demo@example.com",
    ));
    assert!(tab.head_author_differs);
    assert!(!tab.head_author_another);
}

/// The identity recorded under the old address `.mailmap` maps away: its
/// own commit is one face, told apart by the spelling the graph shows.
#[test]
fn an_identity_under_an_address_mailmap_maps_away_is_one_face_with_its_commit() {
    let mut tab = RepoTab::default();
    tab.hear(identity(
        "Demo User",
        "demo@old.example.com",
        "Demo User",
        "demo@example.com",
    ));
    tab.hear(head(
        "Demo User",
        "demo@new.example.com",
        "Demo User",
        "demo@example.com",
    ));
    assert!(tab.head_author_differs, "recorded under another address");
    assert!(!tab.head_author_another);
}

/// The commit a save rewrites need not be HEAD's: its own author is told
/// from the committer, whoever HEAD is by — none before the identity is
/// read, nor in another worktree whose own read has not landed.
#[test]
fn a_rewritten_commits_author_is_told_from_the_committer_whoever_heads_is() {
    let mut tab = RepoTab::default();
    tab.hear(yukis_head());
    assert!(
        !tab.author_is_another("bot@example.com".into()),
        "no one read"
    );
    tab.hear(identity(
        "Demo User",
        "demo@old.example.com",
        "Demo User",
        "demo@example.com",
    ));
    assert!(tab.head_author_another);
    assert!(
        !tab.author_is_another("demo@example.com".into()),
        "one's own"
    );
    assert!(tab.author_is_another("bot@example.com".into()));
    tab.forget_the_worktree();
    assert!(!tab.author_is_another("bot@example.com".into()));
}

/// Nothing offered and no second face before the identity HEAD's author
/// would be told from is read.
#[test]
fn nothing_is_told_apart_before_the_identity_is_read() {
    let mut tab = RepoTab::default();
    tab.hear(head(
        "Yuki Tanaka",
        "yuki@example.com",
        "Yuki Tanaka",
        "yuki@example.com",
    ));
    assert!(!tab.head_author_differs, "no author to take it over as");
    assert!(!tab.head_author_another);
    tab.hear(identity(
        "Demo User",
        "demo@example.com",
        "Demo User",
        "demo@example.com",
    ));
    assert!(tab.head_author_differs, "the read that landed asks again");
    assert!(tab.head_author_another);
}

/// A tab that read `Demo User` as both people, then stood in another
/// worktree — whose own `config.worktree` or `includeIf` may record someone
/// else.
fn stood_elsewhere() -> RepoTab {
    let mut tab = RepoTab::default();
    tab.hear(identity(
        "Demo User",
        "demo@example.com",
        "Demo User",
        "demo@example.com",
    ));
    tab.forget_the_worktree();
    tab
}

/// HEAD's author there is the worktree's own, `Yuki Tanaka`.
fn yukis_head() -> Vec<TabMsg> {
    head(
        "Yuki Tanaka",
        "yuki@example.com",
        "Yuki Tanaka",
        "yuki@example.com",
    )
}

/// Neither of the people the worktree left records is held: no face of
/// theirs, and nothing to tell HEAD's author from.
fn holds_no_one_left(tab: &RepoTab) {
    assert_eq!(tab.author.recorded(), ("", ""));
    assert_eq!(tab.committer.recorded(), ("", ""));
    let left = crate::encode::avatar_code("Demo User");
    assert_ne!(tab.author.avatar, left, "the commit button's face");
    assert_ne!(tab.committer.avatar, left, "the save's and an amend's");
}

/// HEAD's author landing before the worktree's identity is told from no
/// one until that read lands — not from the people the worktree left
/// records.
#[test]
fn heads_author_landing_first_elsewhere_waits_for_that_worktrees_identity() {
    let mut tab = stood_elsewhere();
    tab.hear(yukis_head());
    assert!(
        !tab.head_author_differs,
        "Make me the author is not offered"
    );
    assert!(!tab.head_author_another, "nor a second face stacked");
    holds_no_one_left(&tab);

    tab.hear(identity(
        "Yuki Tanaka",
        "yuki@example.com",
        "Yuki Tanaka",
        "yuki@example.com",
    ));
    assert!(!tab.head_author_differs, "HEAD is the worktree's own");
    assert!(!tab.head_author_another);
}

/// The worktree's identity landing first is the one HEAD's author is told
/// from as it lands.
#[test]
fn the_identity_landing_first_elsewhere_is_the_one_heads_author_is_told_from() {
    let mut tab = stood_elsewhere();
    tab.hear(identity(
        "Yuki Tanaka",
        "yuki@example.com",
        "Yuki Tanaka",
        "yuki@example.com",
    ));
    tab.hear(yukis_head());
    assert!(!tab.head_author_differs);
    assert!(!tab.head_author_another);
    assert_eq!(tab.author.avatar, crate::encode::avatar_code("Yuki Tanaka"));
}

/// Where the worktree's identity read fails, the people the one left
/// records stay gone: HEAD's author is told from no one, and no face of
/// theirs stands for a commit there.
#[test]
fn a_failed_read_elsewhere_keeps_no_one_the_worktree_left_records() {
    for heads_first in [false, true] {
        let mut tab = stood_elsewhere();
        if heads_first {
            tab.hear(yukis_head());
        }
        tab.hear(vec![TabMsg::AuthorUnread]);
        tab.hear(yukis_head());
        assert!(!tab.head_author_differs, "heads first: {heads_first}");
        assert!(!tab.head_author_another, "heads first: {heads_first}");
        holds_no_one_left(&tab);
    }
}

/// The same person read again keeps the spelling `.mailmap` gave them;
/// another is shown as recorded until their own spelling lands.
#[test]
fn only_another_person_waits_for_their_spelling() {
    let mut tab = RepoTab::default();
    tab.hear(identity(
        "Demo User",
        "demo@old.example.com",
        "Demo User",
        "demo@example.com",
    ));
    tab.hear(vec![recorded("Demo User", "demo@old.example.com")]);
    assert_eq!(tab.author.shown_email, "demo@example.com", "read again");
    tab.hear(vec![recorded("Ada", "ada@example.com")]);
    assert_eq!(tab.author.shown_email, "ada@example.com", "another person");
}

/// The empty answer core gives where the last author's HEAD is gone
/// (`RepoSession::watch_amend`) lets the offer and the second face go.
#[test]
fn an_empty_answer_lets_heads_author_go() {
    let mut tab = RepoTab::default();
    tab.hear(identity(
        "Demo User",
        "demo@example.com",
        "Demo User",
        "demo@example.com",
    ));
    tab.hear(head(
        "Yuki Tanaka",
        "yuki@example.com",
        "Yuki Tanaka",
        "yuki@example.com",
    ));
    tab.hear(vec![TabMsg::HeadAuthor {
        author: platitude_core::commit::HeadAuthor::default(),
    }]);
    assert!(!tab.head_author_differs);
    assert!(!tab.head_author_another);
}

/// Who a commit is by is git's answer, not `user.*`'s: where `author.*`
/// stands before it, HEAD authored as `user.*` says is another author than
/// git records now, so taking it over is offered — and the face the button
/// wears for a commit of one's own is that author's.
#[test]
fn the_author_git_records_is_the_one_heads_is_told_from() {
    let mut tab = RepoTab::default();
    tab.hear(vec![read(
        person("Work Name", "work@example.com"),
        person("Demo User", "demo@example.com"),
    )]);
    tab.hear(head(
        "Demo User",
        "demo@example.com",
        "Demo User",
        "demo@example.com",
    ));
    assert!(
        tab.head_author_differs,
        "--reset-author puts Work Name on it"
    );
    assert!(
        !tab.head_author_another,
        "the committer an amend records is HEAD's author"
    );
    assert_eq!(
        tab.author.avatar,
        crate::encode::avatar_code("Work Name"),
        "a commit of one's own wears the author git records"
    );
    assert_eq!(
        tab.committer.avatar,
        crate::encode::avatar_code("Demo User"),
        "one keeping HEAD's author wears the committer"
    );
}

/// One read moves every face it finds moved, whichever of the others moved
/// too: an identity names two people, and a picture assigned to an address
/// all three share moves three.
#[test]
fn one_read_moves_every_face_that_moved() {
    let face = crate::encode::avatar_code;
    let mut tab = RepoTab::default();
    tab.hear(vec![read(
        person("Work Name", "work@example.com"),
        person("Demo User", "demo@example.com"),
    )]);
    assert_eq!(
        (tab.author.avatar, tab.committer.avatar),
        (face("Work Name"), face("Demo User")),
        "both people of the one identity read"
    );

    for person in [&mut tab.author, &mut tab.committer, &mut tab.head_author] {
        person.shown_name = "Yuki Tanaka".to_string();
    }
    assert!(tab.read_faces());
    let moved = face("Yuki Tanaka");
    assert_eq!(
        [
            tab.author.avatar,
            tab.committer.avatar,
            tab.head_author.avatar
        ],
        [moved; 3]
    );
    assert!(!tab.read_faces(), "nothing moved since");
}

/// The second face stands for the committer an amend keeping HEAD's author
/// records: HEAD authored as git's author now, committed by someone else,
/// is two people as the amend records them, though nothing is offered.
#[test]
fn heads_author_is_stacked_over_another_committer() {
    let mut tab = RepoTab::default();
    tab.hear(vec![read(
        person("Demo User", "demo@example.com"),
        person("Build Bot", "bot@example.com"),
    )]);
    tab.hear(head(
        "Demo User",
        "demo@example.com",
        "Demo User",
        "demo@example.com",
    ));
    assert!(!tab.head_author_differs, "--reset-author changes nothing");
    assert!(tab.head_author_another);
}

/// Whether a commit can be recorded is git's answer: a read that records
/// both lets the commit go, one that records neither holds it, and with no
/// committer to tell HEAD's author by there is no second face.
#[test]
fn a_commit_is_ready_where_git_records_both_people() {
    let mut tab = RepoTab::default();
    tab.hear(vec![recorded("Ada", "ada@example.com")]);
    assert!(tab.identity_ready());
    tab.hear(vec![read(None, None)]);
    assert!(!tab.identity_ready());
    tab.hear(head(
        "Yuki Tanaka",
        "yuki@example.com",
        "Yuki Tanaka",
        "yuki@example.com",
    ));
    assert!(!tab.head_author_another, "no committer to tell apart");
}

/// What git lacks is said once a read has landed, each person apart: the
/// band and a commit of one's own read both (`identityMissing`), a press
/// keeping another's author the committer alone (`committerMissing`). Not
/// before a read lands, nor after one failed — nothing is known there.
#[test]
fn what_git_lacks_is_said_once_a_read_lands_person_by_person() {
    let mut tab = RepoTab::default();
    assert!(
        !tab.identity_missing() && !tab.committer_missing(),
        "nothing read"
    );
    tab.hear(vec![read(None, person("C", "c@example.com"))]);
    assert_eq!(
        tab.recordable,
        Recordable {
            author: false,
            committer: true,
        }
    );
    assert!(tab.identity_missing());
    assert!(tab.author_missing());
    assert!(!tab.committer_missing());

    tab.hear(vec![TabMsg::AuthorUnread]);
    assert!(
        !tab.identity_missing() && !tab.author_missing(),
        "a read that failed says nothing is missing"
    );
}
