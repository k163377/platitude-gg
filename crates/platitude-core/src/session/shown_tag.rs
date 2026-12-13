//! One tag on a graph that draws none (`LogOptions::include_tags` off): a
//! click on its TAGS row puts it on the graph as every tag is with the eye
//! open, it alone — its chips ([`TagsDrawn::One`]), and the walk starting
//! from it too, so the commits only it reaches get rows. It stays while the
//! history is on what it brought ([`RepoSession::reading_at`]), follows a
//! rename and goes with a delete of the tag (`writes::names`), and goes
//! when the eye shuts ([`RepoSession::set_include_tags`]).
//!
//! The screen follows without a walk wherever the rows stand as they are:
//! a tag on a commit the graph has a row for changes chips only, and the
//! rows a tag taken off alone held are taken off the walk's record and laid
//! again (`draw_shown_tag`). Only a tag whose commit has no row waits for
//! the walk — the window walked again whole, the walk any refresh takes.
//! The walk behind a tag taken off still runs, to fill a full window from
//! below, as one behind a delete does (`leaving::footer_without`). A walk
//! that set off for another tag than the one shown when it lands is drawn
//! over once it has ([`RepoSession::landed_walked_for`]).

use std::collections::HashSet;

use super::leaving::{Going, doomed};
use super::*;

impl RepoSession {
    /// Puts the tag named `tag` on the graph, or takes the one there off
    /// (`None`); the screen follows off the caller's thread
    /// (`draw_shown_tag`). Nothing while the graph draws every tag — no
    /// TAGS row puts one up there.
    pub fn show_tag(self: &Arc<Self>, tag: Option<&str>) {
        if self.log_options().include_tags {
            return;
        }
        {
            let mut shown = relock(&self.shown.tag);
            if shown.as_deref() == tag {
                return;
            }
            *shown = tag.map(crate::Name::from);
        }
        self.draw_shown_tag_soon();
    }

    /// The history landed on `oid` (`None`: on no commit). The shown tag
    /// stays where `oid` wears its chip or is a commit only it brings onto
    /// the graph — taken off there, the row would go from under the click
    /// — and goes anywhere else. Judged off the caller's thread (a pass
    /// over the window), against the tag shown now: one shown since is not
    /// this landing's to take off.
    pub fn reading_at(self: &Arc<Self>, oid: Option<Oid>) {
        let Some(tag) = self.shown_tag() else {
            return;
        };
        let held = self.graph_passes.enter();
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            let _held = held;
            if oid.is_some_and(|oid| s.tag_brings(&tag).contains(&oid)) {
                return;
            }
            {
                let mut shown = relock(&s.shown.tag);
                if shown.as_ref() != Some(&tag) {
                    return;
                }
                *shown = None;
            }
            s.draw_shown_tag();
        });
    }

    /// The commits on the graph the tag named `tag` puts there: those
    /// wearing its chip — a remote's reading's too, which the walk does
    /// not start from — and those nothing else holds that only it reaches.
    fn tag_brings(&self, tag: &str) -> HashSet<Oid> {
        let holders = self.holders();
        let full = format!("refs/tags/{tag}");
        let going = Going {
            refs: std::iter::once(full.as_str()).collect(),
            ..Going::default()
        };
        let shared = self.lock_shared();
        let tips = shared.label_map.tag_commits(tag);
        let mut brings = doomed(&shared.walked, &tips, |oid, stash| {
            holders.hold(oid, stash, &shared.label_map, &going)
        });
        brings.extend(shared.label_map.tag_worn_on(tag));
        brings
    }

    /// [`Self::draw_shown_tag`] off the caller's thread, counted among the
    /// graph's passes until it has drawn (as `relay_screen_soon`).
    fn draw_shown_tag_soon(self: &Arc<Self>) {
        let held = self.graph_passes.enter();
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            let _held = held;
            s.draw_shown_tag();
        });
    }

    /// Brings the screen to the tag shown now, whichever was before: the
    /// rows only a tag not drawn holds come off the walk's record and the
    /// graph is laid again without them; else the chips are cut again.
    /// Walks where the shown tag's commit has no row, or rows came off.
    /// Asks only what stands now, so two of these in either order leave the
    /// same screen. A stream still arriving, or one stopped short, is no
    /// record to take rows off: the walk answers then.
    fn draw_shown_tag(self: &Arc<Self>) {
        let tags = self.tags_drawn();
        let holders = self.holders();
        let (stripped, walk) = {
            let Some(mut guard) = self.store_shared() else {
                return;
            };
            let shared = &mut *guard;
            let unrowed = match &tags {
                TagsDrawn::One(tag) => shared
                    .label_map
                    .tag_commits(tag)
                    .iter()
                    .any(|tip| shared.builder.row_of(tip).is_none()),
                TagsDrawn::All | TagsDrawn::None => false,
            };
            if shared.walked.footer.is_none() || shared.walked.failed {
                (false, true)
            } else {
                let tips: Vec<Oid> = shared
                    .label_map
                    .undrawn_tag_commits(&tags)
                    .into_iter()
                    .filter(|tip| shared.builder.row_of(tip).is_some())
                    .collect();
                let gone = doomed(&shared.walked, &tips, |oid, stash| {
                    holders.hold(oid, stash, &shared.label_map, &Going::default())
                });
                let stripped = !gone.is_empty();
                if stripped {
                    shared.walked.strip(&gone);
                }
                (stripped, unrowed || stripped)
            }
        };
        if stripped {
            self.relay_screen();
        } else {
            self.recut_chips();
        }
        if walk {
            self.refresh_log();
        }
    }

    /// A walk that read its starts while `walked_for` was shown has landed.
    /// Put on or taken off since, the tag is drawn again: the walk brought
    /// the rows of the tag it set off for, which the screen keeps until
    /// something lays it again (`draw_shown_tag`).
    pub(super) fn landed_walked_for(self: &Arc<Self>, walked_for: Option<&crate::Name>) {
        if self.shown_tag().as_ref() != walked_for {
            self.draw_shown_tag_soon();
        }
    }

    /// The tag a click put on the graph, if any.
    pub(super) fn shown_tag(&self) -> Option<crate::Name> {
        relock(&self.shown.tag).clone()
    }

    /// Takes the tag off without walking: the caller walks.
    pub(super) fn forget_shown_tag(&self) {
        *relock(&self.shown.tag) = None;
    }

    /// The tag `from` was renamed `to` in this repository: shown, it goes
    /// on under the new name. Without walking — the write's reads walk.
    pub(super) fn shown_tag_renamed(&self, from: &str, to: &str) {
        let mut shown = relock(&self.shown.tag);
        if shown.as_deref() == Some(from) {
            *shown = Some(crate::Name::from(to));
        }
    }

    /// The tag `name` was deleted in this repository: shown, it goes with
    /// it — a tag of that name made again is not the one clicked. Without
    /// walking: what it alone held leaves with the delete
    /// (`session::leaving`).
    pub(super) fn shown_tag_deleted(&self, name: &str) {
        let mut shown = relock(&self.shown.tag);
        if shown.as_deref() == Some(name) {
            *shown = None;
        }
    }

    /// The tag on the graph and the commits it stands on, as the chips last
    /// read put it — more starts for the walk, as `--tags` would make them;
    /// none while no tag is shown. The walk hands the tag back as it lands
    /// ([`Self::landed_walked_for`]). Read before the walk takes the graph's
    /// lock.
    pub(super) fn shown_tag_walk(&self) -> (Option<crate::Name>, Vec<Oid>) {
        let tag = self.shown_tag();
        let tips = match &tag {
            Some(tag) => self.lock_shared().label_map.tag_commits(tag),
            None => Vec::new(),
        };
        (tag, tips)
    }
}
