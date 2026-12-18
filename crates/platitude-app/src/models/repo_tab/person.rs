//! One of the two people git records a commit with, as the tab holds them
//! (`identity::AuthorConfig::recorded`).

use crate::hub::Hub;

/// A person git records — the author of a commit of one's own, or the
/// committer every commit names — as `git var` spells them, as `.mailmap`
/// spells them, and the face drawn from that spelling: its identicon, and
/// the picture assigned to its address if any (デザイン規約 §アバターを与え
/// る). Empty before a read lands and where git records no such person.
#[derive(Debug, Default)]
pub(super) struct Person {
    pub(super) name: String,
    pub(super) email: String,
    /// How the graph will show what this person commits, and the spelling
    /// the face is drawn from and told apart from another's by
    /// (`encode::two_people`): read behind each identity read and again
    /// wherever HEAD moves (`TabMsg::AuthorShown`); as git spells it until
    /// the first lands.
    pub(super) shown_name: String,
    pub(super) shown_email: String,
    pub(super) avatar: i32,
    pub(super) avatar_url: String,
}

impl Person {
    /// The person a read found. Another person is shown as git spells them
    /// until their `.mailmap` spelling lands; the same one read again keeps
    /// the spelling it has.
    pub(super) fn read(&mut self, found: Option<platitude_core::identity::Identity>) {
        let found = found.unwrap_or_default();
        let name = found.name.unwrap_or_default();
        let email = found.email.unwrap_or_default();
        if name != self.name || email != self.email {
            self.shown_name.clone_from(&name);
            self.shown_email.clone_from(&email);
        }
        self.name = name;
        self.email = email;
    }

    /// HEAD's author, read as recorded and as `.mailmap` spells them in one
    /// go (`commit::head_author`).
    pub(super) fn read_head(&mut self, author: platitude_core::commit::HeadAuthor) {
        self.name = author.name;
        self.email = author.email;
        self.shown_name = author.shown_name;
        self.shown_email = author.shown_email;
    }

    /// The same person as `.mailmap` spells them.
    pub(super) fn spelt(&mut self, shown: Option<platitude_core::identity::Identity>) {
        let shown = shown.unwrap_or_default();
        self.shown_name = shown.name.unwrap_or_default();
        self.shown_email = shown.email.unwrap_or_default();
    }

    /// The person as recorded, `(name, address)` (`encode::author_replaced`).
    pub(super) fn recorded(&self) -> (&str, &str) {
        (&self.name, &self.email)
    }

    /// Someone read: git records no one by an empty name, so an empty one is
    /// no read landed — or none git records.
    pub(super) fn named(&self) -> bool {
        !self.name.is_empty()
    }

    /// Both halves known: a face to tell another person apart from.
    pub(super) fn whole(&self) -> bool {
        self.named() && !self.email.is_empty()
    }

    /// Re-reads the face from the shown spelling. Answers whether it moved;
    /// the caller does the telling (the feed once at the end of its drain).
    pub(super) fn read_avatar(&mut self) -> bool {
        let code = crate::encode::avatar_code(&self.shown_name);
        let url = Hub::with(|hub| hub.avatar_url(&self.shown_email)).unwrap_or_default();
        if code == self.avatar && url == self.avatar_url {
            return false;
        }
        self.avatar = code;
        self.avatar_url = url;
        true
    }
}
