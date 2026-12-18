//! Tests of [`crate::stash`]'s parsers and standing (structure.md §分割).

use crate::stash::*;

const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn z(tokens: &[&str]) -> Vec<u8> {
    let mut v = Vec::new();
    for t in tokens {
        v.extend_from_slice(t.as_bytes());
        v.push(0);
    }
    v
}

const BASE: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const HEAD: &str = "cccccccccccccccccccccccccccccccccccccccc";

#[test]
fn parses_entries() {
    let parents = format!("{BASE} {SHA}");
    let bytes = z(&[
        "stash@{0}",
        SHA,
        "1700000000",
        "WIP on main: 1234567 subject",
        &parents,
        "",
        "stash@{1}",
        SHA,
        "1699999999",
        "On feature: custom message",
        &parents,
        HEAD,
    ]);
    let stashes = parse_stashes(&bytes).unwrap();
    assert_eq!(stashes.len(), 2);
    assert_eq!(stashes[0].name, "stash@{0}");
    assert_eq!(stashes[0].time, 1_700_000_000);
    assert_eq!(stashes[0].stands, None, "a stash git made");
    assert_eq!(stashes[1].message, "On feature: custom message");
    let oid = |hex: &str| crate::oid::Oid::from_hex_str(hex).unwrap();
    assert_eq!(
        stashes[1].stands,
        Some(crate::discards::Stands {
            made: oid(BASE),
            on: oid(HEAD),
        }),
        "a discard's copy on a base made for it"
    );
}

#[test]
fn empty_output_means_no_stashes() {
    assert!(parse_stashes(b"").unwrap().is_empty());
    assert!(parse_stashes(b"\n").unwrap().is_empty());
}

#[test]
fn wrong_arity_is_an_error() {
    let bytes = z(&["stash@{0}", SHA]);
    assert!(parse_stashes(&bytes).is_err());
}

/// Real git's `stash list -z` bytes under tests/fixtures/, regenerated
/// only by `worktree_state::capture_fixtures` (command in the panic below).
#[test]
fn committed_stash_fixture_parses() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/stash_list.bin");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| {
        panic!(
            "missing fixture {} ({e}); regenerate with: cargo test -p platitude-core \
             --test it -- --ignored capture",
            path.display()
        )
    });
    let stashes = parse_stashes(&bytes).unwrap();
    assert_eq!(stashes.len(), 2);
    assert_eq!(stashes[0].name, "stash@{0}");
    assert!(stashes[1].message.contains("first stash メッセージ"));
}

#[test]
fn a_label_is_one_line_with_something_on_it() {
    assert!(is_valid_message("half of the refactor"));
    assert!(is_valid_message("日本語のラベル"));
    assert!(!is_valid_message(""));
    assert!(!is_valid_message("   "));
    assert!(!is_valid_message("two\nlines"));
    assert!(!is_valid_message("tab\there"));
}

#[test]
fn a_label_is_read_out_of_the_prefix_git_put_on_it() {
    assert_eq!(
        label_in("On main: half of the refactor"),
        "half of the refactor"
    );
    assert_eq!(
        label_in("On (no branch): on a detached head"),
        "on a detached head"
    );
    // Cut at the first `": "`, git's; a commit-style summary keeps its own.
    assert_eq!(
        label_in("On main: feat: write the summary"),
        "feat: write the summary"
    );
    // git's own, naming the commit rather than the work.
    assert_eq!(label_in("WIP on main: 1234567 subject"), "");
    assert_eq!(label_in("WIP on (no branch): 1234567 subject"), "");
    // `stash store` (a rename) writes no prefix.
    assert_eq!(label_in("a plain label"), "a plain label");
    assert_eq!(
        label_in("On its own with no colon"),
        "On its own with no colon"
    );
    // Accepted misreads: a label opening like git's prefix is read as one.
    assert_eq!(label_in("On second thought: revert it"), "revert it");
    assert_eq!(label_in("WIP on the parser"), "");
}

#[test]
fn the_standing_names_the_one_refusal_that_applies() {
    use crate::status::Counts;
    let counts = |staged, unstaged, untracked, conflicted| Counts {
        staged,
        unstaged,
        untracked,
        conflicted,
        partially_staged: 0,
    };
    // Unborn outranks everything: git refuses however dirty the tree is.
    assert_eq!(
        standing(true, &counts(1, 2, 3, 0), false).as_str(),
        "unborn"
    );
    assert_eq!(
        standing(false, &counts(1, 0, 0, 2), true).as_str(),
        "conflicts"
    );
    assert_eq!(
        standing(false, &counts(0, 0, 0, 0), false).as_str(),
        "clean"
    );
    assert_eq!(
        standing(false, &counts(0, 0, 1, 0), false).as_str(),
        "ready"
    );
    assert_eq!(
        standing(false, &counts(2, 1, 0, 0), false).as_str(),
        "ready"
    );
    // A file git cannot clean turns the whole push down.
    assert_eq!(
        standing(false, &counts(0, 1, 1, 0), true).as_str(),
        "lfs-stuck"
    );
}

/// The word a standing goes out in reads back as it; any other — the empty
/// one of a tree not read yet — as none.
#[test]
fn a_standing_reads_back_from_its_word() {
    for standing in [
        StashStanding::Unborn,
        StashStanding::Conflicts,
        StashStanding::Clean,
        StashStanding::Ready,
    ] {
        assert_eq!(StashStanding::from_word(standing.as_str()), Some(standing));
    }
    assert_eq!(StashStanding::from_word(""), None);
    assert_eq!(StashStanding::from_word("Ready"), None);
}

/// `stash list -z --date=unix` names each entry by its reflog second.
#[test]
fn the_place_listing_reads_each_entry_s_reflog_second() {
    let bytes = z(&[
        "stash@{1796428804}",
        SHA,
        "On main: s4",
        "stash@{1796428803}",
        BASE,
        "On main: s3",
    ]);
    let listed = parse_placed(&bytes).unwrap();
    let times: Vec<i64> = listed.iter().map(|entry| entry.time).collect();
    assert_eq!(times, [1_796_428_804, 1_796_428_803]);
    assert_eq!(listed[1].message, "On main: s3");
    assert!(parse_placed(b"").unwrap().is_empty());
    assert!(parse_placed(&z(&["stash@{0}", SHA])).is_err());
}

/// The list newest first, one entry per reflog second given.
fn list_of(times: &[i64]) -> Vec<Listed> {
    times
        .iter()
        .map(|&time| Listed {
            time,
            oid: crate::oid::Oid::from_hex_str(SHA).unwrap(),
            message: String::new(),
        })
        .collect()
}

/// git removes the newest entry older than the date it is given, so an
/// entry no newer one shares a second with is named by its second plus
/// one — an older one sharing it changes nothing.
#[test]
fn an_entry_no_newer_one_shares_a_second_with_is_named_by_its_time() {
    assert_eq!(
        name_at(&list_of(&[400, 300, 200, 100]), 2),
        "stash@{1970-01-01 00:03:21 +0000}"
    );
    assert_eq!(
        name_at(&list_of(&[400, 300, 200, 200]), 2),
        "stash@{1970-01-01 00:03:21 +0000}"
    );
}

/// Where its time would name another entry — a newer one in its second, or
/// times out of the list's order — it is named by its number.
#[test]
fn an_entry_its_time_cannot_single_out_is_named_by_its_number() {
    assert_eq!(name_at(&list_of(&[400, 200, 200, 100]), 2), "stash@{2}");
    assert_eq!(name_at(&list_of(&[400, 300, 200, 250]), 2), "stash@{2}");
    assert_eq!(name_at(&list_of(&[150, 300, 200, 100]), 2), "stash@{2}");
}

#[test]
fn a_second_is_written_as_a_utc_date_git_reads() {
    assert_eq!(utc_date(0), "1970-01-01 00:00:00 +0000");
    assert_eq!(utc_date(-1), "1969-12-31 23:59:59 +0000");
    assert_eq!(utc_date(951_782_400), "2000-02-29 00:00:00 +0000");
    assert_eq!(utc_date(1_796_428_805), "2026-12-05 00:00:05 +0000");
}

#[test]
fn a_file_is_within_a_path_as_a_literal_pathspec_names_it() {
    assert!(within(b"notes.txt", "notes.txt"));
    assert!(within(b"notes/todo.md", "notes"));
    assert!(within(b"notes/todo.md", "notes/"));
    assert!(within(b"notes/deep/todo.md", "notes"));
    assert!(
        within(b"anything.txt", ""),
        "the empty path is the whole tree"
    );
    assert!(!within(b"notes.txt.bak", "notes.txt"));
    assert!(!within(b"notes-old/todo.md", "notes"));
    assert!(!within(b"notes", "notes/todo.md"));
}
