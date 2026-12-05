//! What a standing menu stands under, and what moves under it.

use super::super::*;

/// Writes out as the tab keeps them: each `(id, words)`.
fn writes<'a>(out: &'a [(u64, &'static str)]) -> impl Fn(Over<'_>) -> Vec<String> + 'a {
    move |over: Over<'_>| {
        out.iter()
            .filter(|(id, _)| match over {
                Over::Opened(held) => held.contains(id),
                Over::All => true,
            })
            .map(|(_, word)| (*word).to_string())
            .collect()
    }
}

#[test]
fn a_menu_stands_under_every_write_out() {
    let mut stands = MenuStands::default();
    let stand = stands.stood(0, vec![1]);
    assert_ne!(stand, 0, "a number of its own");
    let out = [(1, "remotes"), (2, "tree")];
    assert_eq!(stands.under(stand, writes(&out)), ["remotes", "tree"]);
    assert_eq!(stands.moved(stand, writes(&out)), Moved::default());
}

/// One out as it opened settling is a wait let go; one asked since
/// settling is a follow.
#[test]
fn what_settles_under_a_menu_says_which_moved() {
    let mut stands = MenuStands::default();
    let stand = stands.stood(0, vec![1]);
    stands.under(stand, writes(&[(1, "remotes"), (2, "tree")]));
    assert_eq!(
        stands.moved(stand, writes(&[(2, "tree")])),
        Moved {
            open: true,
            all: true
        },
        "the one out as it opened settled"
    );
    assert_eq!(
        stands.moved(stand, writes(&[(1, "remotes")])),
        Moved {
            open: false,
            all: true
        },
        "the one asked since settled"
    );
    assert_eq!(
        stands.moved(stand, writes(&[(1, "remotes"), (2, "tree")])),
        Moved::default(),
        "reading moves nothing"
    );
}

/// Each menu keeps its own stand, and standing fresh again takes it anew.
#[test]
fn each_menu_has_its_stand_and_stands_fresh_on_its_number() {
    let mut stands = MenuStands::default();
    let first = stands.stood(0, vec![1]);
    let second = stands.stood(0, Vec::new());
    assert_ne!(first, second);
    let out = [(1, "remotes")];
    stands.under(first, writes(&out));
    stands.under(second, writes(&out));
    assert!(
        stands.moved(first, writes(&[])).open,
        "first opened over it"
    );
    assert!(!stands.moved(second, writes(&[])).open, "second did not");
    assert_eq!(stands.stood(first, Vec::new()), first, "the same number");
    stands.under(first, writes(&out));
    assert!(!stands.moved(first, writes(&[])).open, "stood anew");
}

// The safe side: a row that cannot tell what it stands under waits for
// every write out, as one under a write it cannot read does.
#[test]
fn a_menu_that_never_stood_stands_under_every_write_out() {
    let mut stands = MenuStands::default();
    let out = [(1, "remotes"), (2, "tree")];
    assert_eq!(stands.under(0, writes(&out)), ["remotes", "tree"]);
    assert_eq!(stands.under(7, writes(&out)), ["remotes", "tree"]);
    assert_eq!(stands.moved(7, writes(&out)), Moved::default());
}
