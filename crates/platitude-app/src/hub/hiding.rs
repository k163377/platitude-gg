//! What each repository keeps off its graph (`platitude_core::hiding`):
//! held by the repository's own worktree, put in force on the tab's
//! sessions, read by its sidebar lists and kept in the window's state.
//!
//! **One book a repository ([`RuleBook`]), for as long as the window runs**:
//! a press turns the rules in it, a rename and the listings move them there
//! (`session::hidden`) — through whichever session git answers, one its tab
//! has left included. Everybody reads them off the book, each at a moment of
//! its own: the state as it is written out ([`Hub::flush_state`] — a press's,
//! the window's report on its timer, the last as it closes); a list's eyes as
//! it takes a listing of its rows, since a rename moves a rule and the row it
//! is on together, and at the word of a press ([`Tab::tell_turned`]); a click
//! on a hidden row as it is made. One tab per repository (デザイン規約
//! §タブの所作), but the book outlives the tab too.

use super::*;
use platitude_core::hiding::Hiding;
use platitude_core::settings::repo_key;

impl Tab {
    /// The repository the tab shows, as the state names it.
    fn repo_key(&self) -> String {
        repo_key(&self.home.to_string_lossy())
    }

    /// Has the tab's lists read the rules again, with no listing to come: a
    /// press has turned them.
    pub(super) fn tell_turned(&self) {
        for feed in &self.feeds.hiding {
            feed.push_replace(());
        }
    }
}

impl Hub {
    /// The book of the rules of the repository tab `id` shows, begun with the
    /// ones the state has; `None` for a tab not open.
    pub(super) fn rule_book(&mut self, id: i32) -> Option<RuleBook> {
        let repo = self.tabs.get(&id)?.repo_key();
        let kept = &self.state.hiding;
        let begun = |repo: &String| RuleBook::new(kept.of(repo));
        let book = self.rule_books.entry(repo).or_insert_with_key(begun);
        Some(book.clone())
    }

    /// Brings the state to what each book has come to.
    pub(super) fn take_up_hiding(&mut self) {
        for (repo, book) in &self.rule_books {
            self.state.hiding.set(repo, book.hiding());
        }
    }
}

/// Turns what `key` names (`refs/heads/feature/`) the other way on tab
/// `tab_id`'s graph, `listed` being every key its section has a row for
/// (`RepoSession::toggle_hiding`).
pub fn toggle_hiding(tab_id: i32, key: &str, listed: &[String]) {
    with_session(tab_id, |session| {
        session.toggle_hiding(key, listed.iter().map(String::as_str));
    });
    Hub::with(|hub| {
        if let Some(tab) = hub.tabs.get(&tab_id) {
            tab.tell_turned();
        }
        // Written at once: a press on a row is a decision, and a crash ahead
        // of the window's next report would lose it.
        hub.flush_state();
    });
}

/// The rules of tab `tab_id`'s repository now; none for a tab not open.
pub fn hiding_of(tab_id: i32) -> Arc<Hiding> {
    let book = Hub::with(|hub| hub.rule_book(tab_id)).flatten();
    book.map(|book| book.hiding()).unwrap_or_default()
}
