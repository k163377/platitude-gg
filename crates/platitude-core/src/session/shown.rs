//! The screen brought to what the reader has the graph draw ([`ShownNow`]):
//! all but what the rules hide (`session::hidden`), and what was put on it
//! beyond that — one hidden thing a click showed (`session::shown_hidden`)
//! and the discard log's picked entry (`session::shown_discard`), each a
//! start more for the walk.
//!
//! The screen follows without a walk wherever the rows stand as they are
//! ([`RepoSession::draw_shown`]): what is shown now standing on commits the
//! graph has rows for changes chips only, and the rows only something no
//! longer shown held are taken off the walk's record and laid again. A start
//! shown now with no row waits for the walk — the window walked again whole,
//! the walk any refresh takes —, and so do the rules' changes, which may show
//! any of them, and a picked entry that would draw a row left otherwise than
//! it stands: a laying keeps how each row draws. The walk behind rows taken
//! off still runs, to fill a full window from below, as one behind a delete
//! does (`leaving::footer_without`).
//!
//! The walk's record says what it was walked for (`Walked::drawn_for`), and
//! a laying for what is shown now says it was laid for that. A walk that
//! set off for something other than what is shown when it lands is drawn
//! over once it has ([`RepoSession::draw_shown_if_moved`]); rules another
//! session moved are drawn by the next poll
//! ([`RepoSession::draw_moved_rules`]).

use std::collections::HashSet;

use super::leaving::{Going, Holders, doomed};
use super::relay::{Redraw, Walked};
use super::shown_discard::marks_of;
use super::*;

/// What the reader had the graph draw at one moment: what a walk set off
/// for, and what the walk's record on screen is drawn for
/// (`Walked::drawn_for`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ShownNow {
    pub(super) showing: Showing,
    pub(super) discard: Option<Arc<ShownDiscard>>,
}

/// What [`RepoSession::draw_shown`] left the screen at.
pub(super) enum Drawn {
    /// Laid again off the record, or its chips cut again: the screen shows
    /// what is shown now. A walk behind rows taken off still fills the
    /// window from below, waited on by nobody.
    Laid,
    /// Walked for, what is shown now standing where the screen has no row
    /// or drawing a row otherwise — the walk's boundary. Rows only
    /// something no longer shown held may have gone already.
    Walking(RefreshTask),
    /// The session has let go of what it drew.
    Closed,
}

impl RepoSession {
    /// What the reader has the graph draw now.
    pub(super) fn shown_now(&self) -> ShownNow {
        ShownNow {
            showing: self.showing(),
            discard: self.shown_discard(),
        }
    }

    /// [`Self::draw_shown`] off the caller's thread, counted among the
    /// graph's passes until it has drawn (as `relay_screen_soon`).
    pub(super) fn draw_shown_soon(self: &Arc<Self>) {
        let held = self.graph_passes.enter();
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            let _held = held;
            drop(s.draw_shown());
        });
    }

    /// What the graph on screen was drawn for; `None` where none stands: a
    /// stream still arriving is drawn over as it lands, and one that stopped
    /// short left nothing to bring anywhere.
    fn drawn_for(&self) -> Option<ShownNow> {
        let walked = &self.lock_shared().walked;
        walked.footer.is_some().then(|| walked.drawn_for.clone())
    }

    /// A walk has landed. Where what is shown moved since it set off, the
    /// screen is brought to what is shown now: the walk brought the rows of
    /// what it set off for, which the screen keeps until something lays it
    /// again.
    pub(super) fn draw_shown_if_moved(self: &Arc<Self>) {
        if self.drawn_for().is_some_and(|was| was != self.shown_now()) {
            self.draw_shown_soon();
        }
    }

    /// Brings the screen to the rules where they moved since its graph was
    /// drawn, and answers what that came to: a poll's, which found nothing to
    /// walk for. They are another session's to move too (`session::hidden`),
    /// and one that listed a name ahead of the rename's answer has no more to
    /// read.
    ///
    /// Once for each move, however the walk it may take ends. Not over a
    /// picked entry not drawn yet: its own walk is out, or failed and was
    /// said, and would be asked for again by every poll.
    pub(super) async fn draw_moved_rules(self: &Arc<Self>) -> RefreshOutcome {
        let now = self.shown_now();
        let moved = |was: ShownNow| was.discard == now.discard && was.showing != now.showing;
        if !self.drawn_for().is_some_and(moved) {
            return RefreshOutcome::Unchanged;
        }
        match self.draw_shown() {
            Drawn::Laid => RefreshOutcome::Changed,
            Drawn::Walking(walk) => walk.outcome().await,
            Drawn::Closed => RefreshOutcome::Cancelled,
        }
    }

    /// Brings the screen to what is shown now, whatever the record on screen
    /// was drawn for: the rows only a start no longer shown holds come off
    /// the walk's record and the graph is laid again without them; else the
    /// chips are cut again. Walked for where a start shown now has no row or
    /// a row left would draw otherwise; where rows came off, a walk fills the
    /// window from below behind the laying. Asks only what stands now, so two
    /// of these in either order leave the same screen. A stream still
    /// arriving, or one stopped short, is no record to take rows off: the
    /// walk answers then.
    pub(super) fn draw_shown(self: &Arc<Self>) -> Drawn {
        loop {
            let now = self.shown_now();
            let holders = self.holders();
            let Some(mut guard) = self.store_shared() else {
                return Drawn::Closed;
            };
            // Read again under the lock every drawing takes: what changed
            // since has a drawing of its own coming, and this one, landing
            // after it, would lay the screen back to what was shown before.
            if self.shown_now() != now {
                continue;
            }
            let Laying { stripped, walk } = Self::lay_for_shown(&mut guard, now, &holders);
            drop(guard);
            // The rows of other worktrees, which stand in no record
            // (`relay::standing_rows`), come and go with what is hidden.
            let relaid = stripped || self.readings_moved() != Redraw::Unmoved;
            if relaid {
                self.relay_screen();
            } else {
                self.recut_chips();
            }
            if walk {
                return Drawn::Walking(self.refresh_log_tracked());
            }
            if stripped {
                self.refresh_log();
            }
            return Drawn::Laid;
        }
    }

    /// [`Self::draw_shown`] under the graph's lock: takes off the record the
    /// rows only a start no longer shown holds, and answers whether it did
    /// and whether what is shown now is the walk's to draw.
    ///
    /// Whether a start has a row is the record's to say, not the builder's:
    /// rows taken off here stay in the builder until the laying that follows
    /// outside the lock. And it is asked of every start shown now, whatever
    /// the record was drawn for — a start shown before may have had its rows
    /// taken off by a drawing whose walk has not landed. A start past the
    /// window is walked for again so, as a refresh would.
    fn lay_for_shown(shared: &mut Shared, now: ShownNow, holders: &Holders) -> Laying {
        const WALKED: Laying = Laying {
            stripped: false,
            walk: true,
        };
        if shared.walked.footer.is_none() || shared.walked.failed {
            return WALKED;
        }
        // What the rules show again only a walk reads.
        let ruled = shared.walked.drawn_for.showing.hiding != now.showing.hiding;
        let (gone, unrowed, remarked) = {
            let was = &shared.walked.drawn_for;
            let held: HashSet<Oid> = shared.walked.iter().map(|(row, _)| row.oid).collect();
            let kept = now.discard.as_deref().map(|d| d.tips.as_slice());
            let kept = kept.unwrap_or_default();
            let mut unrowed = kept.iter().any(|tip| !held.contains(tip));
            if let Some(key) = &now.showing.shown {
                let tips = holders.tips_of(&shared.label_map, key);
                unrowed |= tips.iter().any(|tip| !held.contains(tip));
            }
            // The starts with rows nothing shown now starts.
            let mut undrawn: Vec<Oid> = shared.label_map.undrawn_tips(&now.showing);
            let stashes = shared.walked.iter().filter(|(row, _)| row.stash);
            undrawn.extend(
                stashes
                    .map(|(row, _)| row.oid)
                    .filter(|oid| !now.showing.draws_stash(oid)),
            );
            let moved = was.discard != now.discard;
            if moved && let Some(was) = &was.discard {
                undrawn.extend(was.tips.iter().filter(|tip| !kept.contains(tip)));
            }
            undrawn.retain(|tip| held.contains(tip));
            let gone = doomed(&shared.walked, &undrawn, |oid, stash| {
                holders.hold(oid, stash, &shared.label_map, &Going::default())
            });
            let remarked = moved && marks_moved(&shared.walked, &gone, was, &now);
            (gone, unrowed, remarked)
        };
        if remarked {
            return WALKED;
        }
        let stripped = !gone.is_empty();
        if stripped {
            shared.walked.strip(&gone);
        }
        // Each row left draws as what is shown now draws it; a start of it
        // with no row is the walk's to bring.
        shared.walked.drawn_for = now;
        Laying {
            stripped,
            walk: unrowed || ruled,
        }
    }
}

/// What [`RepoSession::lay_for_shown`] found the screen needs.
struct Laying {
    /// Rows came off the record, for a laying to follow.
    stripped: bool,
    /// A walk, for what has no row to lay.
    walk: bool,
}

/// Whether a row `walked` keeps past `gone` draws otherwise for the entry
/// picked `now` than for the one it was drawn for: provisional or not, and
/// sifted as a stash is or not (`rows::sift_batch`). Only a walk draws
/// that — a laying keeps how each row draws.
fn marks_moved(walked: &Walked, gone: &HashSet<Oid>, was: &ShownNow, now: &ShownNow) -> bool {
    let (was, now) = (was.discard.as_deref(), now.discard.as_deref());
    walked.iter().any(|(row, _)| {
        !gone.contains(&row.oid) && marks_of(was, &row.oid) != marks_of(now, &row.oid)
    })
}
