//! What a delete leaves on screen at each of its three moments — the
//! press, git's answer, and the list that draws the reading proving the
//! row gone.

use super::super::*;

/// A press's id and somebody else's; any two different numbers do.
const OURS: u64 = 7;
const SOMEBODY_ELSE: u64 = 8;

/// Read stamps either side of the write's end (`Standing::fence`).
const IN_FLIGHT: u64 = 40;
const FENCE: u64 = 41;
const AFTERWARDS: u64 = 42;

/// Every list has drawn a reading taken at `at`.
fn every_list_drew(gone: &mut StandIn, at: u64) {
    for row in [
        Row::Branch,
        Row::Remote,
        Row::Tag,
        Row::Stash,
        Row::Worktree,
    ] {
        gone.listing_applied(row, at);
    }
    gone.look_again();
}

/// One branch row taken away for a write the queue accepted.
fn branch_asked() -> StandIn {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Branch, "feature/x")], Some(OURS));
    gone
}

/// A worktree on no branch taken away, with the chip the graph draws of it.
fn worktree_asked() -> StandIn {
    let mut gone = StandIn::default();
    gone.asked(
        &[
            (Row::Worktree, "C:/work/topic"),
            (Row::WorktreeChip, "topic"),
            (Row::WorktreeBranch, ""),
        ],
        Some(OURS),
    );
    gone
}

/// …and git took it, with the fence its listings are measured against.
fn branch_landed() -> StandIn {
    let mut gone = branch_asked();
    gone.answered(OURS, false, FENCE);
    gone
}

/// Both halves of `Delete both`, out under one write git has taken.
fn composite_landed() -> StandIn {
    let mut gone = StandIn::default();
    gone.asked(
        &[
            (Row::Branch, "feature/x"),
            (Row::Remote, "origin/feature/x"),
        ],
        Some(OURS),
    );
    gone.answered(OURS, false, FENCE);
    gone
}

#[test]
fn a_press_takes_its_row_off_the_screen_before_git_answers() {
    let gone = branch_asked();
    assert_eq!(gone.rows().branch, ["feature/x"]);
    assert_eq!(gone.rows().remote, Vec::<String>::new());
}

// No answer is coming to put the row back: it would stay gone until the
// tab was read again.
#[test]
fn a_press_the_queue_would_not_take_leaves_its_row_alone() {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Branch, "feature/x")], None);
    assert_eq!(gone.rows(), &Rows::default());
}

#[test]
fn a_press_numbered_zero_is_no_press_at_all() {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Branch, "feature/x")], Some(0));
    assert_eq!(gone.rows(), &Rows::default());
}

#[test]
fn a_refusal_puts_back_exactly_what_the_press_took() {
    let mut gone = branch_asked();
    gone.answered(OURS, true, FENCE);
    assert_eq!(gone.rows(), &Rows::default());
}

// A fetch behind the press answers in the middle of it, and a stash drop
// answers under the same word as an apply pressed just before: counted by
// turn, somebody else's refusal would put this row back.
#[test]
fn somebody_elses_answer_leaves_the_row_standing() {
    let mut gone = branch_asked();
    gone.answered(SOMEBODY_ELSE, true, FENCE);
    assert_eq!(gone.rows().branch, ["feature/x"]);
    // …and this write's own answer still lands afterwards, whatever came
    // in between.
    gone.answered(OURS, true, FENCE);
    assert_eq!(gone.rows(), &Rows::default());
}

// The list on screen, read before the write, still holds the row itself.
#[test]
fn a_landing_leaves_the_row_away_until_the_refs_arrive() {
    let mut gone = branch_landed();
    assert_eq!(gone.rows().branch, ["feature/x"]);
    every_list_drew(&mut gone, AFTERWARDS);
    assert_eq!(gone.rows(), &Rows::default());
}

#[test]
fn a_listing_that_looked_before_the_write_ended_answers_for_nothing() {
    let mut gone = branch_landed();
    every_list_drew(&mut gone, IN_FLIGHT);
    assert_eq!(
        gone.rows().branch,
        ["feature/x"],
        "it was read before the write ended and says nothing about it"
    );
    // The write's own read, behind it, is what the row goes on.
    every_list_drew(&mut gone, AFTERWARDS);
    assert_eq!(gone.rows(), &Rows::default());
}

#[test]
fn a_listing_stamped_at_the_fence_is_the_writes_own() {
    let mut gone = branch_landed();
    every_list_drew(&mut gone, FENCE);
    assert_eq!(gone.rows(), &Rows::default());
}

#[test]
fn a_section_that_has_caught_up_answers_only_for_its_own_row() {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Tag, "v1.0")], Some(OURS));
    gone.answered(OURS, false, FENCE);
    gone.listing_applied(Row::Branch, AFTERWARDS);
    gone.look_again();
    assert_eq!(
        gone.rows().tag,
        ["v1.0"],
        "the branches section has caught up; the tags section has not"
    );
    gone.listing_applied(Row::Tag, AFTERWARDS);
    gone.look_again();
    assert_eq!(gone.rows(), &Rows::default());
}

#[test]
fn the_composite_goes_one_row_at_a_time_as_its_lists_catch_up() {
    let mut gone = composite_landed();
    gone.listing_applied(Row::Remote, AFTERWARDS);
    gone.look_again();
    assert_eq!(
        gone.rows().remote,
        Vec::<String>::new(),
        "the remotes section has caught up"
    );
    assert_eq!(
        gone.rows().branch,
        ["feature/x"],
        "the branches section has not"
    );
    gone.listing_applied(Row::Branch, AFTERWARDS);
    gone.look_again();
    assert_eq!(gone.rows(), &Rows::default());
}

// A single newest-applied would pass this order too: only the pair binds.
#[test]
fn the_composite_goes_the_other_way_round_just_as_well() {
    let mut gone = composite_landed();
    gone.listing_applied(Row::Branch, AFTERWARDS);
    gone.look_again();
    assert_eq!(gone.rows().branch, Vec::<String>::new());
    assert_eq!(gone.rows().remote, ["origin/feature/x"]);
    gone.listing_applied(Row::Remote, AFTERWARDS);
    gone.look_again();
    assert_eq!(gone.rows(), &Rows::default());
}

#[test]
fn a_reading_that_arrives_before_the_answer_answers_for_nothing() {
    let mut gone = branch_asked();
    every_list_drew(&mut gone, AFTERWARDS);
    assert_eq!(gone.rows().branch, ["feature/x"]);
}

// …but it is kept: whichever of the answer and the listing comes second
// completes the pair.
#[test]
fn a_listing_already_in_hand_settles_the_answer_that_follows_it() {
    let mut gone = branch_asked();
    every_list_drew(&mut gone, AFTERWARDS);
    gone.answered(OURS, false, FENCE);
    assert_eq!(gone.rows(), &Rows::default());
}

// The same for the stash's own listing.
#[test]
fn a_stash_listing_in_hand_settles_the_answer_that_follows_it() {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Stash, "9f4a21c0")], Some(OURS));
    gone.listing_applied(Row::Stash, AFTERWARDS);
    gone.answered(OURS, false, FENCE);
    assert_eq!(gone.rows(), &Rows::default());
}

#[test]
fn the_stash_waits_for_its_own_listing() {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Stash, "9f4a21c0")], Some(OURS));
    gone.answered(OURS, false, FENCE);
    gone.listing_applied(Row::Branch, AFTERWARDS);
    gone.listing_applied(Row::Remote, AFTERWARDS);
    gone.listing_applied(Row::Tag, AFTERWARDS);
    gone.look_again();
    assert_eq!(gone.rows().stash, ["9f4a21c0"]);
    gone.listing_applied(Row::Stash, AFTERWARDS);
    gone.look_again();
    assert_eq!(gone.rows(), &Rows::default());
}

#[test]
fn a_stash_listing_from_before_the_write_answers_for_nothing() {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Stash, "9f4a21c0")], Some(OURS));
    gone.answered(OURS, false, FENCE);
    gone.listing_applied(Row::Stash, IN_FLIGHT);
    gone.look_again();
    assert_eq!(gone.rows().stash, ["9f4a21c0"]);
}

#[test]
fn the_composite_takes_two_rows_and_one_answer_puts_both_back() {
    let mut gone = StandIn::default();
    gone.asked(
        &[
            (Row::Branch, "feature/x"),
            (Row::Remote, "origin/feature/x"),
        ],
        Some(OURS),
    );
    assert_eq!(gone.rows().branch, ["feature/x"]);
    assert_eq!(gone.rows().remote, ["origin/feature/x"]);
    gone.answered(OURS, true, FENCE);
    assert_eq!(gone.rows(), &Rows::default());
}

// A refusal that overtook its own refs read cannot put back a later
// press's row.
#[test]
fn an_answer_under_a_spent_id_moves_nothing() {
    let mut gone = branch_landed();
    every_list_drew(&mut gone, AFTERWARDS);
    gone.asked(&[(Row::Tag, "v1.0")], Some(SOMEBODY_ELSE));
    gone.answered(OURS, true, FENCE);
    assert_eq!(gone.rows().tag, ["v1.0"]);
}

// Two deletes on screen at once: the first has answered, its listing has
// not arrived, and the second is pressed. Each waits on its own answer and
// fence.
#[test]
fn a_second_press_waits_on_its_own_without_holding_the_first() {
    let mut gone = branch_landed();
    gone.asked(&[(Row::Tag, "v1.0")], Some(SOMEBODY_ELSE));
    assert_eq!(gone.rows().branch, ["feature/x"]);
    assert_eq!(gone.rows().tag, ["v1.0"]);
    every_list_drew(&mut gone, AFTERWARDS);
    assert!(
        gone.rows().branch.is_empty(),
        "the first's own listing put it down"
    );
    assert_eq!(gone.rows().tag, ["v1.0"], "the second has not answered");
    gone.answered(SOMEBODY_ELSE, false, AFTERWARDS + 1);
    every_list_drew(&mut gone, AFTERWARDS + 2);
    assert_eq!(gone.rows(), &Rows::default());
}

/// Two remote branches' deletes out at once — the second pressed while the
/// first is on the network: both rows are away, and the first's refusal
/// brings back its own row alone.
#[test]
fn a_refusal_among_deletes_out_puts_back_its_own_row_alone() {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Remote, "origin/x")], Some(OURS));
    gone.asked(&[(Row::Remote, "origin/y")], Some(SOMEBODY_ELSE));
    assert_eq!(gone.rows().remote, ["origin/x", "origin/y"]);
    gone.answered(OURS, true, 0);
    assert_eq!(gone.rows().remote, ["origin/y"], "the refused one is back");
    gone.answered(SOMEBODY_ELSE, false, FENCE);
    every_list_drew(&mut gone, FENCE);
    assert_eq!(gone.rows(), &Rows::default());
}

/// A name two deletes out took stays away while either stands: the one
/// refused puts back nothing the other still stands in for.
#[test]
fn a_name_two_deletes_took_stays_away_while_either_stands() {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Branch, "feature/x")], Some(OURS));
    gone.asked(
        &[
            (Row::Branch, "feature/x"),
            (Row::Remote, "origin/feature/x"),
        ],
        Some(SOMEBODY_ELSE),
    );
    assert_eq!(gone.rows().branch, ["feature/x"], "one name, once");
    gone.answered(OURS, true, 0);
    assert_eq!(gone.rows().branch, ["feature/x"]);
    gone.answered(SOMEBODY_ELSE, true, 0);
    assert_eq!(gone.rows(), &Rows::default());
}

/// git is still at the delete as its session goes: the next session's
/// listings have the name until it lands, so none of them answers for the
/// row — the read made for the write does, once drawn.
#[test]
fn a_delete_still_out_as_its_session_goes_waits_for_the_read_made_for_it() {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Remote, "origin/x")], Some(OURS));
    every_list_drew(&mut gone, IN_FLIGHT);
    gone.session_gone(&[OURS]);
    for at in [1, 2] {
        every_list_drew(&mut gone, at);
        assert_eq!(gone.rows().remote, ["origin/x"], "listed at {at}");
    }
    gone.read_for(SOMEBODY_ELSE);
    assert_eq!(gone.rows().remote, ["origin/x"], "another write's read");
    gone.read_for(OURS);
    assert_eq!(gone.rows(), &Rows::default());
}

/// Refused after its session went, the delete's rows come back at git's
/// answer, as they do under a session standing.
#[test]
fn a_delete_refused_after_its_session_went_puts_its_rows_back() {
    let mut gone = worktree_asked();
    gone.session_gone(&[OURS]);
    assert_eq!(gone.rows().worktree_chip, ["topic"]);
    gone.answered(OURS, true, 0);
    assert_eq!(gone.rows(), &Rows::default());
}

/// A read asked for the write by a session that went in its turn says
/// nothing: the next one reads for it again.
#[test]
fn a_second_session_going_leaves_the_delete_waiting_by_its_write() {
    let mut gone = branch_asked();
    gone.session_gone(&[OURS]);
    every_list_drew(&mut gone, 1);
    gone.session_gone(&[OURS]);
    every_list_drew(&mut gone, 1);
    assert_eq!(gone.rows().branch, ["feature/x"]);
    gone.read_for(OURS);
    assert_eq!(gone.rows(), &Rows::default());
}

/// Answered and off the writes out as the session goes, the delete is a
/// fact: the rows wait for any reading of the next session, each off the
/// list that draws it.
#[test]
fn letting_the_session_go_keeps_an_answered_deletes_rows_until_the_next_session_lists() {
    let mut gone = worktree_asked();
    gone.session_gone(&[]);
    assert_eq!(gone.rows().worktree, ["C:/work/topic"]);
    assert_eq!(gone.rows().worktree_chip, ["topic"]);
    // The next session's first readings.
    gone.listing_applied(Row::Worktree, AFTERWARDS);
    gone.look_again();
    assert_eq!(
        gone.rows().worktree,
        ["C:/work/topic"],
        "the chip is still the refs' to say"
    );
    gone.listing_applied(Row::Branch, AFTERWARDS);
    gone.look_again();
    assert_eq!(gone.rows(), &Rows::default());
}

#[test]
fn letting_a_session_with_nothing_stood_in_go_leaves_nothing_waiting() {
    let mut gone = StandIn::default();
    gone.session_gone(&[SOMEBODY_ELSE]);
    every_list_drew(&mut gone, 1);
    assert_eq!(gone.rows(), &Rows::default());
}

/// A press in the next session waits on its own answer; the rows of one
/// answered before the last one went go with that session's first listing.
#[test]
fn a_press_after_the_session_went_waits_beside_the_carried_rows() {
    let mut gone = worktree_asked();
    gone.session_gone(&[]);
    gone.asked(&[(Row::Branch, "feature/x")], Some(SOMEBODY_ELSE));
    every_list_drew(&mut gone, 1);
    assert!(
        gone.rows().worktree.is_empty(),
        "carried, put down by the first listing"
    );
    assert_eq!(
        gone.rows().branch,
        ["feature/x"],
        "the press waits on its answer"
    );
    gone.answered(SOMEBODY_ELSE, false, 3);
    every_list_drew(&mut gone, 3);
    assert_eq!(gone.rows(), &Rows::default());
}

/// The rows carried over wait for a reading of the next session: what the
/// lists drew under the one before is no word on them.
#[test]
fn a_reading_drawn_under_the_session_before_answers_for_nothing() {
    let mut gone = branch_asked();
    every_list_drew(&mut gone, IN_FLIGHT);
    gone.session_gone(&[]);
    gone.look_again();
    assert_eq!(gone.rows().branch, ["feature/x"]);
    every_list_drew(&mut gone, AFTERWARDS);
    assert_eq!(gone.rows(), &Rows::default());
}

// Thrown away with each delete, the next one in the same session would
// wait for a listing it had already been given.
#[test]
fn a_delete_ending_leaves_what_the_lists_have_drawn_alone() {
    let mut gone = branch_landed();
    every_list_drew(&mut gone, AFTERWARDS);
    assert_eq!(gone.rows(), &Rows::default());

    // A second delete, answered under a fence the listing on screen
    // already meets.
    gone.asked(&[(Row::Tag, "v1.0")], Some(SOMEBODY_ELSE));
    gone.answered(SOMEBODY_ELSE, false, AFTERWARDS);
    assert_eq!(gone.rows(), &Rows::default());
}

#[test]
fn an_unnamed_row_stands_nothing_in() {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Branch, "")], Some(OURS));
    assert_eq!(gone.rows(), &Rows::default());
}

/// The worktree's buckets have rows, but nothing takes one away ahead
/// of git; the worktrees' section (`worktrees`) does.
#[test]
fn only_the_five_sections_that_draw_a_stood_in_row_are_named() {
    assert_eq!(Row::drawn_by("branches"), Some(Row::Branch));
    assert_eq!(Row::drawn_by("remotes"), Some(Row::Remote));
    assert_eq!(Row::drawn_by("tags"), Some(Row::Tag));
    assert_eq!(Row::drawn_by("stashes"), Some(Row::Stash));
    assert_eq!(Row::drawn_by("worktrees"), Some(Row::Worktree));
    assert_eq!(Row::drawn_by("files"), None);
}

/// A removed worktree's row is read off the worktree listing, which runs
/// beside the refs read: the refs catching up answers for nothing.
#[test]
fn a_removed_worktree_waits_for_its_own_listing() {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Worktree, "C:/work/topic")], Some(OURS));
    gone.answered(OURS, false, FENCE);
    for row in [Row::Branch, Row::Remote, Row::Tag, Row::Stash] {
        gone.listing_applied(row, AFTERWARDS);
    }
    gone.look_again();
    assert_eq!(gone.rows().worktree, ["C:/work/topic"]);
    gone.listing_applied(Row::Worktree, AFTERWARDS);
    gone.look_again();
    assert_eq!(gone.rows(), &Rows::default());
}

/// The chip and the branch's mark are drawn off the refs: the worktree's own
/// listing is not enough to let them go.
#[test]
fn a_removed_worktree_s_marks_wait_for_the_refs_too() {
    let mut gone = StandIn::default();
    gone.asked(
        &[
            (Row::Worktree, "C:/work/out"),
            (Row::WorktreeChip, ""),
            (Row::WorktreeBranch, "topic"),
        ],
        Some(OURS),
    );
    assert_eq!(gone.rows().worktree_branch, ["topic"]);
    gone.answered(OURS, false, FENCE);
    gone.listing_applied(Row::Worktree, AFTERWARDS);
    gone.look_again();
    assert_eq!(gone.rows().worktree_branch, ["topic"]);
    gone.listing_applied(Row::Branch, AFTERWARDS);
    gone.look_again();
    assert_eq!(gone.rows(), &Rows::default());
}

/// Refused, the worktree comes back with what it marked.
#[test]
fn a_refused_removal_puts_the_marks_back_with_the_row() {
    let mut gone = worktree_asked();
    gone.answered(OURS, true, FENCE);
    assert_eq!(gone.rows(), &Rows::default());
}

/// Two deletes in one list, each landed behind its own fence: a listing
/// stamped at or after the first fence and before the second answers for the
/// first alone — each record holds its own `reads_from`.
#[test]
fn each_delete_lets_go_at_its_own_fence() {
    let mut gone = StandIn::default();
    gone.asked(&[(Row::Remote, "origin/x")], Some(OURS));
    gone.asked(&[(Row::Remote, "origin/y")], Some(SOMEBODY_ELSE));
    gone.answered(OURS, false, FENCE);
    gone.answered(SOMEBODY_ELSE, false, AFTERWARDS);
    assert_eq!(
        gone.rows().remote,
        ["origin/x", "origin/y"],
        "no listing yet"
    );
    gone.listing_applied(Row::Remote, FENCE);
    gone.look_again();
    assert_eq!(
        gone.rows().remote,
        ["origin/y"],
        "the first one's listing came"
    );
    gone.listing_applied(Row::Remote, AFTERWARDS);
    gone.look_again();
    assert!(gone.rows().remote.is_empty(), "and the second one's");
}
