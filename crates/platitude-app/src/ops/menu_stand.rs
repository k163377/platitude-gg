//! What each open menu of a tab stands under (`MenuLines`): every write
//! out, whoever asked it — those out as it stood fresh, and the ones asked
//! while it is up (a row pressed in it among them, whose write its siblings
//! would act on wrongly). A row waits only for a write among them that may
//! change what it reads (`menu::Why::Running`). Of them, the ones out as it
//! stood are kept apart: one of those settling is a wait let go, one asked
//! since a follow ([`Moved`]).
//!
//! Kept per menu, by the number each is handed as it first stands
//! ([`MenuStands::stood`]): a menu holds that number and nothing of the
//! writes themselves.

/// What a standing menu stood under at its last read, set against what it
/// stands under now ([`MenuStands::moved`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Moved {
    /// The writes out as it opened changed what they may change — one of
    /// them settled.
    pub open: bool,
    /// Those with the ones asked since did.
    pub all: bool,
}

/// Which of the writes out a menu's words are read off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over<'a> {
    /// Those of these ids still out: what was out as the menu stood.
    Opened(&'a [u64]),
    /// Every write out: what a menu stands under.
    All,
}

/// One menu's stand.
#[derive(Debug, Clone, Default)]
struct Stand {
    /// The writes out as it stood fresh.
    held: Vec<u64>,
    /// What `held` still out may change, and every write out, as the last
    /// read found them (`Footprint::words`).
    open: Vec<String>,
    all: Vec<String>,
}

/// Every menu's stand on one tab ([module docs](self)).
#[derive(Debug, Default)]
pub struct MenuStands {
    stands: Vec<Stand>,
}

impl MenuStands {
    /// The menu numbered `stand` — 0 for one that has not stood yet —
    /// stands fresh over the writes `out` now. Answers its number, never 0.
    pub fn stood(&mut self, stand: usize, out: Vec<u64>) -> usize {
        let fresh = Stand {
            held: out,
            ..Stand::default()
        };
        match self.stands.get_mut(stand.wrapping_sub(1)) {
            Some(held) => {
                *held = fresh;
                stand
            }
            None => {
                self.stands.push(fresh);
                self.stands.len()
            }
        }
    }

    /// What the menu `stand` stands under — every write out, as `words`
    /// reads them (`RepoTab`'s `held_footprint`) —, remembered with what
    /// those out as it stood may change as this read found them. A menu
    /// that has not stood stands under every write out too.
    pub fn under(&mut self, stand: usize, words: impl Fn(Over<'_>) -> Vec<String>) -> Vec<String> {
        let all = words(Over::All);
        if let Some(held) = self.stands.get_mut(stand.wrapping_sub(1)) {
            held.open = words(Over::Opened(&held.held));
            held.all.clone_from(&all);
        }
        all
    }

    /// What moved under the menu `stand` since its last read
    /// ([`Self::under`]); nothing for a menu that has not stood.
    pub fn moved(&self, stand: usize, words: impl Fn(Over<'_>) -> Vec<String>) -> Moved {
        let Some(held) = self.stands.get(stand.wrapping_sub(1)) else {
            return Moved::default();
        };
        let open = words(Over::Opened(&held.held)) != held.open;
        Moved {
            open,
            all: open || words(Over::All) != held.all,
        }
    }
}
