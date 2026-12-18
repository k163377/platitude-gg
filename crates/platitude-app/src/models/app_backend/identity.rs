//! Applies a complete identity answer before the drain notifies QML.

use platitude_core::identity::IdentityWrite;

use super::{AppBackend, IdentityRead};

impl IdentityRead {
    pub(super) fn of(config: platitude_core::identity::AuthorConfig) -> Self {
        Self {
            recordable: config
                .recorded
                .recordable()
                .meets(platitude_core::identity::Needs::Both),
            name: config.identity.name.unwrap_or_default(),
            email: config.identity.email.unwrap_or_default(),
        }
    }
}

impl AppBackend {
    /// "missing" is git's answer, not `user.*`'s: an identity git records
    /// off something else (`EMAIL`, `GIT_*`, `author.*` and `committer.*`,
    /// an empty `user.email`) opens no gate, and one configured that git
    /// cannot record with does.
    pub(super) fn read_identity(&mut self, read: IdentityRead) {
        self.identity_state = if read.recordable { "ready" } else { "missing" }.into();
        self.identity_name = read.name;
        self.identity_email = read.email;
    }

    /// Takes the answer to identity read `ask` — dropped where a later read
    /// or a save was asked since (`identity_ask`). A read that failed over
    /// a known answer leaves it: what it would replace was git's, and the
    /// failure says nothing of the identity — only the start's own check
    /// (`checking`) turns into `error`, which keeps the gate away.
    pub(super) fn take_identity(&mut self, ask: u64, read: Result<IdentityRead, String>) {
        if ask != self.identity_ask {
            tracing::debug!(
                ask,
                last = self.identity_ask,
                "an identity read answered an ask moved past"
            );
            return;
        }
        match read {
            Ok(read) => self.read_identity(read),
            Err(message) => {
                tracing::warn!(error = %message, "could not read the author identity");
                if self.identity_state == "checking" {
                    self.identity_state = "error".into();
                    self.identity_error = message;
                }
            }
        }
    }

    /// Readback and verdict land together: a half-save reads as a complete
    /// identity, which alone would close the gate still owed an explanation.
    /// Whether git can record a commit is taken as the pair being whole
    /// until the read asked after the save answers (`recheck_identity`).
    pub(super) fn finish_identity(&mut self, written: Result<IdentityWrite, String>) {
        self.identity_busy = false;
        match written {
            Ok(written) => {
                self.identity_name_saved = written.name_saved;
                self.identity_email_saved = written.email_saved;
                self.identity_unsaved = !written.is_saved();
                self.identity_error = written.message;
                let name = written.identity.name.unwrap_or_default();
                let email = written.identity.email.unwrap_or_default();
                self.read_identity(IdentityRead {
                    recordable: !name.is_empty() && !email.is_empty(),
                    name,
                    email,
                });
            }
            Err(message) => {
                self.identity_name_saved = false;
                self.identity_email_saved = false;
                self.identity_unsaved = true;
                self.identity_error = message;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::Feed;
    use crate::models::app_backend::AppMsg;
    use platitude_core::identity::Identity;

    fn read(name: &str, email: &str, recordable: bool) -> IdentityRead {
        IdentityRead {
            name: name.into(),
            email: email.into(),
            recordable,
        }
    }

    fn waiting() -> AppBackend {
        let mut app = AppBackend::default();
        app.read_identity(read("", "old@example.com", false));
        app.identity_busy = true;
        app
    }

    fn answer(name_saved: bool, email_saved: bool) -> IdentityWrite {
        IdentityWrite {
            identity: Identity {
                name: Some("New name".into()),
                email: Some("old@example.com".into()),
            },
            name_saved,
            email_saved,
            message: String::new(),
        }
    }

    #[test]
    fn the_first_drain_of_a_half_save_keeps_the_identity_gate_wanted() {
        let mut app = waiting();
        let feed = Feed::default();
        feed.push(AppMsg::IdentitySaved(Ok(answer(true, false))));
        // Drained at once: the verdict must already be in this one message.
        let batch = feed.drain();
        assert_eq!(batch.len(), 1);
        let AppMsg::IdentitySaved(written) = batch.into_iter().next().unwrap() else {
            panic!("the readback arrived without its verdict");
        };
        app.finish_identity(written);
        assert_eq!(app.identity_state, "ready");
        assert!(app.identity_state == "missing" || app.identity_unsaved);
        assert!(app.identity_name_saved);
        assert!(!app.identity_email_saved);
        assert!(!app.identity_busy);
        assert!(feed.drain().is_empty());
    }

    #[test]
    fn a_complete_save_releases_the_gate_with_the_readback() {
        let mut app = waiting();
        app.finish_identity(Ok(answer(true, true)));
        assert_eq!(app.identity_state, "ready");
        assert_eq!(app.identity_name, "New name");
        assert!(!app.identity_unsaved);
        assert!(app.identity_name_saved && app.identity_email_saved);
        assert!(!app.identity_busy);
    }

    #[test]
    fn a_failed_save_preserves_the_known_identity_and_reports_the_error() {
        let mut app = waiting();
        app.finish_identity(Err("could not lock config file".into()));
        assert_eq!(app.identity_state, "missing");
        assert_eq!(app.identity_email, "old@example.com");
        assert!(app.identity_unsaved);
        assert!(!app.identity_name_saved && !app.identity_email_saved);
        assert!(!app.identity_busy);
        assert_eq!(app.identity_error, "could not lock config file");
    }

    /// What opens the gate is git's answer: `user.*` empty where git
    /// records off something else leaves it shut, and a configured pair
    /// git cannot record with opens it.
    #[test]
    fn the_gate_opens_on_gits_answer_not_on_user_star() {
        let mut app = AppBackend::default();
        app.take_identity(0, Ok(read("", "", true)));
        assert_eq!(app.identity_state, "ready");
        app.take_identity(0, Ok(read("Ada", "ada@example.com", false)));
        assert_eq!(app.identity_state, "missing");
    }

    /// Only the last read asked lands — a save counts as an ask, so a read
    /// that looked before it cannot put the old answer back after it. A
    /// read that failed over a known answer leaves it; the start's own
    /// check turns into `error`.
    #[test]
    fn only_the_last_identity_read_lands_and_a_failure_keeps_what_git_said() {
        let mut app = AppBackend {
            identity_ask: 2,
            identity_state: "ready".into(),
            ..AppBackend::default()
        };
        app.take_identity(1, Ok(read("", "", false)));
        assert_eq!(app.identity_state, "ready", "an older ask is dropped");
        app.take_identity(2, Err("unable to access".into()));
        assert_eq!(app.identity_state, "ready", "a failure says nothing new");
        assert_eq!(app.identity_error, "");
        app.identity_state = "checking".into();
        app.take_identity(2, Err("unable to access".into()));
        assert_eq!(app.identity_state, "error");
    }
}
