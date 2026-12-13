//! The screen brought to what the reader put on the graph beyond what the
//! refs draw ([`Shown`](super::repo_session::Shown)): the discard log's
//! picked entry (`session::shown_discard`) and the one tag on a graph of
//! none (`session::shown_tag`), each a start more for the walk.
//!
//! The screen follows without a walk wherever the rows stand as they are
//! ([`RepoSession::draw_shown`]): what is shown now standing on commits the
//! graph has rows for changes chips only, and the rows only something no
//! longer shown held are taken off the walk's record and laid again. A start
//! shown now with no row waits for the walk — the window walked again
//! whole, the walk any refresh takes —, and so does a picked entry that
//! would draw a row left otherwise than it stands: a laying keeps how each
//! row draws. The walk behind rows taken off still runs, to fill a full
//! window from below, as one behind a delete does (`leaving::footer_without`).
//!
//! The walk's record says what it was walked for (`Walked::drawn_for`), and
//! a laying for what is shown now says it was laid for that. A walk that
//! set off for something other than what is shown when it lands is drawn
//! over once it has ([`RepoSession::draw_shown_if_moved`]).

use std::collections::HashSet;

use super::leaving::{Going, Holders, doomed};
use super::relay::Walked;
use super::shown_discard::marks_of;
use super::*;

/// What the reader had put on the graph at one moment: what a walk set off
/// for, and what the walk's record on screen is drawn for
/// (`Walked::drawn_for`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ShownNow {
    pub(super) tag: Option<crate::Name>,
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
    /// What the reader has put on the graph now.
    pub(super) fn shown_now(&self) -> ShownNow {
        ShownNow {
            tag: self.shown_tag(),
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

    /// A walk has landed. Where what is shown moved since it set off, the
    /// screen is brought to what is shown now: the walk brought the rows of
    /// what it set off for, which the screen keeps until something lays it
    /// again.
    pub(super) fn draw_shown_if_moved(self: &Arc<Self>) {
        let drawn_for = self.lock_shared().walked.drawn_for.clone();
        if drawn_for != self.shown_now() {
            self.draw_shown_soon();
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
            let tags = self.tags_drawn();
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
            let (stripped, walk) = Self::lay_for_shown(&mut guard, now, &tags, &holders);
            drop(guard);
            if stripped {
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
    fn lay_for_shown(
        shared: &mut Shared,
        now: ShownNow,
        tags: &TagsDrawn,
        holders: &Holders,
    ) -> (bool, bool) {
        if shared.walked.footer.is_none() || shared.walked.failed {
            return (false, true);
        }
        let (gone, unrowed, remarked) = {
            let was = &shared.walked.drawn_for;
            let held: HashSet<Oid> = shared.walked.iter().map(|(row, _)| row.oid).collect();
            let kept = now.discard.as_deref().map(|d| d.tips.as_slice());
            let kept = kept.unwrap_or_default();
            let mut unrowed = kept.iter().any(|tip| !held.contains(tip));
            if let TagsDrawn::One(tag) = tags {
                let tips = shared.label_map.tag_commits(tag);
                unrowed |= tips.iter().any(|tip| !held.contains(tip));
            }
            // The starts with rows nothing shown now starts.
            let mut undrawn: Vec<Oid> = shared.label_map.undrawn_tag_commits(tags);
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
            return (false, true);
        }
        let stripped = !gone.is_empty();
        if stripped {
            shared.walked.strip(&gone);
        }
        // Each row left draws as what is shown now draws it; a start of it
        // with no row is the walk's to bring.
        shared.walked.drawn_for = now;
        (stripped, unrowed)
    }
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
