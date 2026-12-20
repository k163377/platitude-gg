//! What a ref's menu reads off the sections beside its own row: what the
//! refs say of it (`RowReach`), the row and where it leads among the
//! worktrees (`RowLead`), and the record its card stood on handed back
//! whole (`CardRecord`). What reads them is core's —
//! the menu type and the move's rule —, asked through `GitFacts.menuOn` /
//! `switchMove`.

use platitude_core::menu::{Placing, RowWorktree, UpstreamName};
use platitude_core::offers::{FarSide, Leads, RefKind};
use platitude_core::remote::Owning;
use qtbridge::qtbridge_type_lib::QVariantMap;

use super::{BranchUpstream, NavSectionModel, NewWorktree, Source, TagMenu, WorktreeRow};
use crate::encode::{Fields, Record, field, optional_record};

/// What the refs say of a row beside its own words, off the one snapshot
/// that shows it (`NavSectionModel.reachOf`): a second feed would race the
/// first double-click.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowReach {
    /// The local branch the row lands on: a remote row's as git names it
    /// (`landing_of`), a branch row's own; empty on any other row.
    pub local: String,
    /// That branch is there: a remote row whose local one is takes its way
    /// through that branch's row (`menu::Subject::local_listed`,
    /// `offers::switch_action`).
    pub local_listed: bool,
    /// Whose the reading the row reaches over there is: a remote row's own
    /// as the remotes' section read it, a local branch's upstream as the
    /// branches' did (`owning_of`; `menu::Subject::owning`).
    pub owning: Owning,
    /// The commit a remote row stands on as the remotes' section shows it,
    /// as hex — what a press on the row makes its local branch at
    /// (`SwitchAction::checkout`); empty on any other row.
    pub at: String,
}

/// A row's reach put on a record: its own, and flat among a lead's fields,
/// where QML reads it by the same names ([`RowReach::from_map`] reads
/// either).
fn put_reach(fields: Fields, reach: &RowReach) -> Fields {
    fields
        .put("local", &reach.local)
        .put("localListed", &reach.local_listed)
        .put("owning", reach.owning.word())
        .put("at", &reach.at)
}

impl Record for RowReach {
    fn to_map(&self) -> QVariantMap {
        put_reach(Fields::new(), self).done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            local: field(map, "local")?,
            local_listed: field(map, "localListed")?,
            owning: Owning::from_word(&field::<String>(map, "owning")?),
            at: field(map, "at")?,
        })
    }
}

/// A ref's row as its menu asks core about it: the row's two words and what
/// the refs say of it, where it leads beside the tree the tab stands in, the
/// worktree its WORKTREE card stands on and what that one is to the tab, and
/// where new worktrees go — one answer (`NavSectionModel.leadOf`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowLead {
    /// The row's kind word (`offers::RefKind::from_word`), and its name as
    /// git knows it; empty on a commit row that draws no name.
    pub kind: String,
    pub full: String,
    pub reach: RowReach,
    pub leads: Leads,
    /// The worktree the row leads to, as git lists it; empty where it
    /// leads nowhere.
    pub path: String,
    /// The name that worktree goes by (`name_of_worktree`) — its WORKTREES
    /// row's.
    pub called: String,
    /// That worktree is the repository's own: its marks are the house.
    pub home: bool,
    /// The worktree the row's WORKTREE card stands on, as its row says it:
    /// the one the menu was opened on, else a worktree row's own — the
    /// tab's too —, or the one holding a local branch's; none for a remote
    /// row, which only leads there (デザイン規約 §メニュー の入れ子), for any
    /// other, and for a worktree not listed or listed as going.
    pub card: Option<WorktreeRow>,
    /// The tab stands in that worktree.
    pub card_here: bool,
    /// That worktree holds uncommitted work, as its last reading found it,
    /// its row drawn on the graph or hidden by the rules
    /// (`RepoSession::carries_work`, `menu::Why::WorktreeChanged`): git
    /// keeps a worktree that holds any. One read clean, or not read yet,
    /// greys nothing, and git answers at the press.
    pub card_changed: bool,
    /// Where new worktrees go — `Unread` until the worktree listing has
    /// arrived, when what the rest says of worktrees is read off it and
    /// every row leads nowhere —, the row's own branch's folder being
    /// taken or not (`worktrees_nowhere`, `place`).
    pub placing: Placing,
    /// Where the row's own branch would go out in a worktree of its own
    /// (`new_worktree`); none with no local branch, or nowhere to go.
    pub place: Option<NewWorktree>,
}

impl RowLead {
    /// The ref the row names, by a kind a menu names itself by; none on a
    /// row that names none, which is its commit's (`menu::Subject::kind`).
    pub fn named_kind(&self) -> Option<RefKind> {
        RefKind::from_word(&self.kind).filter(|_| !self.full.is_empty())
    }

    /// The worktree the row's WORKTREE card stands on, as the menu's type
    /// reads it (`menu::Subject::worktree`).
    pub fn card_worktree(&self) -> Option<RowWorktree> {
        self.card.as_ref().map(|card| RowWorktree {
            main: card.change == super::MAIN,
            here: self.card_here,
            locked: card.change == super::LOCKED,
            changed: self.card_changed,
        })
    }
}

impl Record for RowLead {
    fn to_map(&self) -> QVariantMap {
        // A card and a place are left out where there is none, which QML
        // reads as `undefined`.
        let words = Fields::new()
            .put("kind", &self.kind)
            .put("full", &self.full);
        put_reach(words, &self.reach)
            .put("leads", self.leads.word())
            .put("path", &self.path)
            .put("called", &self.called)
            .put("home", &self.home)
            .put("cardHere", &self.card_here)
            .put("cardChanged", &self.card_changed)
            .put("placing", self.placing.word())
            .put_record("card", self.card.as_ref())
            .put_record("place", self.place.as_ref())
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            kind: field(map, "kind")?,
            full: field(map, "full")?,
            reach: RowReach::from_map(map)?,
            leads: Leads::from_word(&field::<String>(map, "leads")?)?,
            path: field(map, "path")?,
            called: field(map, "called")?,
            home: field(map, "home")?,
            card: optional_record(map, "card")?,
            card_here: field(map, "cardHere")?,
            card_changed: field(map, "cardChanged")?,
            placing: Placing::from_word(&field::<String>(map, "placing")?)?,
            place: optional_record(map, "place")?,
        })
    }
}

/// The record a ref's card stood on, handed back as the section built it
/// (`GitFacts.menuOn`, picked by the row's kind in `card_record`): a branch's upstream
/// — nothing over there on any row but a local branch's — or a tag's menu
/// (`tag_card`). Told apart by the far side it carries (`encode::put_far`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardRecord {
    Branch(BranchUpstream),
    Tag(TagMenu),
}

impl CardRecord {
    /// What the card's rows read over there.
    pub fn far(&self) -> FarSide {
        match self {
            Self::Branch(upstream) => upstream.far.map_or(FarSide::Unread, FarSide::Branch),
            Self::Tag(menu) => FarSide::Tag(menu.far.clone()),
        }
    }

    /// The upstream a branch's card names (`menu::Subject::upstream`); none
    /// on a tag's, and where the branch has none.
    pub fn upstream_name(&self) -> Option<UpstreamName<'_>> {
        match self {
            Self::Branch(card) if !card.upstream.is_empty() => Some(if card.upstream_here {
                UpstreamName::Here(&card.upstream)
            } else {
                UpstreamName::Remote(&card.upstream)
            }),
            _ => None,
        }
    }
}

impl NavSectionModel {
    /// The record the card of the row `name` of `kind` stands on — the one
    /// place a row's kind picks it (`card_of`): a local branch's upstream
    /// (`RefsSnapshot::branch_upstream`); the same record empty on a remote
    /// branch's row, a reading with no upstream of its own — and its name
    /// may be a local branch's as well; a tag's menu (`tag_card`); none on
    /// a row with no card.
    pub(super) fn card_record(
        &self,
        kind: &str,
        name: &str,
        against: String,
        aim: &str,
    ) -> Option<CardRecord> {
        use platitude_core::offers::RefKind;
        match RefKind::from_word(kind)? {
            RefKind::Branch => Some(CardRecord::Branch(self.all.branch_upstream(name))),
            RefKind::Remote => Some(CardRecord::Branch(BranchUpstream::default())),
            RefKind::Tag => Some(CardRecord::Tag(self.tag_card(name, against, aim))),
            RefKind::Stash | RefKind::Worktree => None,
        }
    }

    /// What a menu on tag `name` stands on (`RefTagMenu`): where the push
    /// goes and what it is leased to, which remote the deletes reach and
    /// why they stand greyed, and whether the row goes with them
    /// (`RefsSnapshot::tag_menu`), and the sides the name stands on. With
    /// no name, or before the refs are read, it reaches nothing beyond
    /// `against`.
    pub(super) fn tag_card(&self, name: &str, against: String, aim: &str) -> TagMenu {
        let found = crate::encode::optional_text(name)
            .and_then(|name| self.all.tag_menu(name, &against, aim));
        found.unwrap_or_else(|| {
            platitude_core::session::TagMenuFacts {
                far: platitude_core::offers::TagFar {
                    push_remote: against,
                    ..Default::default()
                },
                ..Default::default()
            }
            .into()
        })
    }
}

impl Record for CardRecord {
    fn to_map(&self) -> QVariantMap {
        match self {
            Self::Branch(upstream) => upstream.to_map(),
            Self::Tag(menu) => menu.to_map(),
        }
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        match field::<String>(map, "far")?.as_str() {
            "tag" => TagMenu::from_map(map).map(Self::Tag),
            _ => BranchUpstream::from_map(map).map(Self::Branch),
        }
    }
}

impl NavSectionModel {
    /// What this section's snapshot says of the row `full` of `kind`
    /// (contract on the `reachOf` slot).
    pub(super) fn row_reach(&self, kind: &str, full: &str) -> RowReach {
        let local = self.landing_of(kind, full);
        RowReach {
            local_listed: self.all.local_named(&local).is_some(),
            owning: self.owning_of(kind, full),
            at: if RefKind::from_word(kind) == Some(RefKind::Remote) {
                self.oid_of_name(full.to_string())
            } else {
                String::new()
            },
            local,
        }
    }

    /// Where the row `full` of `kind` leads (contract on the `leadOf` slot):
    /// a branch's or a remote branch's holder, by the local branch the row
    /// lands on (`reach`), and a worktree on no branch itself while
    /// the tab does not stand in it — a branch an operation stopped here
    /// keeps is HEAD's reading's to say (`TreeStanding::kept`).
    /// `opened` is the worktree the menu was opened on (a WORKTREES row's
    /// path), which the WORKTREE card stands on over the row's own; empty
    /// for none. Asked of any other section, the row leads nowhere.
    pub(super) fn row_lead(
        &self,
        kind: &str,
        full: &str,
        reach: RowReach,
        opened: &str,
    ) -> RowLead {
        let read = RefKind::from_word(kind);
        let row = RowLead {
            kind: kind.to_string(),
            full: full.to_string(),
            reach,
            ..RowLead::default()
        };
        let Source::Worktrees { current, .. } = &self.all else {
            return row;
        };
        let local = row.reach.local.as_str();
        let (leads, path) = match read {
            Some(kind) if kind.names_branch() => {
                let holder = self.worktree_with(local);
                let leads = if holder.is_empty() {
                    Leads::Nowhere
                } else {
                    Leads::Holder
                };
                (leads, holder)
            }
            Some(RefKind::Worktree) if platitude_core::session::same_path_key(full) != *current => {
                (Leads::Itself, full.to_string())
            }
            _ => (Leads::Nowhere, String::new()),
        };
        // A branch out in this window's own worktree stands its card there,
        // as that worktree's row does: the same branch, the same rows.
        let here = if read == Some(RefKind::Branch) && path.is_empty() {
            self.worktree_here_with(local)
        } else {
            String::new()
        };
        let worktree = if !opened.is_empty() {
            opened
        } else {
            match read {
                Some(RefKind::Worktree) => full,
                Some(RefKind::Branch) if path.is_empty() => here.as_str(),
                Some(RefKind::Branch) => path.as_str(),
                _ => "",
            }
        };
        let card = self.worktree_of(worktree);
        let card_here = card
            .as_ref()
            .is_some_and(|card| platitude_core::session::same_path_key(&card.full) == *current);
        let card_changed = card
            .as_ref()
            .is_some_and(|card| self.carries_work(&card.full));
        let place = self.new_worktree(local);
        let named = if path.is_empty() {
            super::WorktreeName::default()
        } else {
            self.called_worktree(&path)
        };
        let placing = match self.worktrees_nowhere() {
            Some(nowhere) => Placing::Nowhere(nowhere),
            None => Placing::Beside {
                taken: place.as_ref().is_some_and(|place| !place.taken.is_empty()),
            },
        };
        RowLead {
            leads,
            card,
            card_here,
            card_changed,
            place,
            called: named.called,
            home: named.home,
            path,
            placing,
            ..row
        }
    }
}
