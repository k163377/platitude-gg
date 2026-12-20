//! Why a remote could not be reached for want of a credential, as far as
//! git's own words — and OpenSSH's, which git passes through — say. The
//! failure's notice names these in this application's words
//! (デザイン規約 §答えの要らない報せ); for every other failure to reach a
//! remote (no route, a name that does not resolve, a timeout) it names the
//! log, where git's are. They are everyday (a new machine, WSL, a
//! first SSH connection), hence a sentence of the screen's (user decision —
//! ask before changing). OpenSSH never translates its words, so they read
//! the same under any locale.

use crate::relied_messages;

/// What kept the remote out of reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreached {
    /// HTTPS, and git had no credential to send: no helper answered and
    /// the prompt is off (`GIT_TERMINAL_PROMPT=0` — prompt.c `git_prompt`).
    CredentialsMissing,
    /// HTTPS, and the server turned down the credential a helper gave
    /// (remote-curl.c `Authentication failed for`). Apart from the one
    /// above: there the machine lacks a helper, here the helper holds the
    /// wrong thing.
    CredentialsRefused,
    /// SSH, and the server took none of the keys offered — OpenSSH's own
    /// `Permission denied (publickey)`, which git repeats as the remote's
    /// words.
    SshKey,
    /// SSH, and OpenSSH could not verify the server's host key: `Host key
    /// verification failed`, its last word on a key `known_hosts` does not
    /// hold (it asks on a terminal, and there is none), one that differs
    /// from the key it holds, and a revoked one alike. Which of them it was
    /// is in the lines above it, under the row in the log, and is not told
    /// apart (user decision — ask before changing).
    HostKey,
}

impl Unreached {
    /// The word the screen picks its sentence by (`ReportWords.writeFailedWhy`).
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::CredentialsMissing => "credentials-missing",
            Self::CredentialsRefused => "credentials-refused",
            Self::SshKey => "ssh-key",
            Self::HostKey => "host-key",
        }
    }
}

/// Reads which of them `said` — git's whole message, `LC_ALL=C` —
/// is, if any.
#[must_use]
pub fn unreached(said: &str) -> Option<Unreached> {
    if relied_messages::PROMPTS_DISABLED.found_in(said) {
        Some(Unreached::CredentialsMissing)
    } else if relied_messages::AUTHENTICATION_FAILED.found_in(said) {
        Some(Unreached::CredentialsRefused)
    } else if relied_messages::SSH_KEY_REFUSED.found_in(said) {
        Some(Unreached::SshKey)
    } else if relied_messages::HOST_KEY_UNVERIFIED.found_in(said) {
        Some(Unreached::HostKey)
    } else {
        None
    }
}

/// Whether another try would be told the same, until somebody changes
/// something — a credential, a key, a host's line in `known_hosts`, the
/// remote's address: what the timer does not go on asking after
/// (デザイン規約 §リモートから取り込む; user decision — ask before changing).
/// `said` as for [`unreached`], whose answers are all such.
///
/// The rest may pass by itself, and is tried again: no route, a server
/// answering 5xx, a 403 (a rate limit wears it as a ban does).
#[must_use]
pub fn retry_is_idle(said: &str) -> bool {
    unreached(said).is_some()
        || relied_messages::REPOSITORY_ABSENT.diagnosed_in(said)
        || forge_has_none(said)
}

/// A forge reached over SSH, with no repository for this key by that name.
/// It answers before its git runs, in words of its own, and this end's git
/// says only that it could not read (`Could not read from remote
/// repository`) — what it says of a line that dropped too.
fn forge_has_none(said: &str) -> bool {
    [
        // not git's words: GitHub's, the line whole behind its `ERROR: `
        "ERROR: Repository not found.",
        // not git's words: GitLab's (`lib/gitlab/git_access.rb`)
        "The project you were looking for could not be found",
    ]
    .iter()
    .any(|words| said.contains(words))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Copied off git 2.55 with `GIT_TERMINAL_PROMPT=0` and no helper, a
    /// helper's wrong answer, and OpenSSH 9's two refusals as git prints
    /// them.
    #[test]
    fn the_wants_are_read_off_gits_and_sshs_words() {
        assert_eq!(
            unreached(
                "fatal: could not read Username for 'https://github.com': terminal prompts disabled"
            ),
            Some(Unreached::CredentialsMissing)
        );
        assert_eq!(
            unreached(
                "remote: Invalid username or password.\n\
                 fatal: Authentication failed for 'https://github.com/o/r.git/'"
            ),
            Some(Unreached::CredentialsRefused)
        );
        assert_eq!(
            unreached(
                "git@github.com: Permission denied (publickey).\n\
                 fatal: Could not read from remote repository."
            ),
            Some(Unreached::SshKey)
        );
        assert_eq!(
            unreached(
                "Host key verification failed.\n\
                 fatal: Could not read from remote repository."
            ),
            Some(Unreached::HostKey)
        );
    }

    /// What nobody's waiting mends, against what may mend itself: 403 and
    /// 500 copied off git 2.55 as the rest are.
    #[test]
    fn only_what_somebody_has_to_change_is_left_untried() {
        for said in [
            "fatal: could not read Username for 'https://github.com': terminal prompts disabled",
            "Host key verification failed.\nfatal: Could not read from remote repository.",
            "remote: Repository not found.\n\
             fatal: repository 'https://github.com/o/gone.git/' not found",
            "fatal: 'E:/backup/r.git' does not appear to be a git repository\n\
             fatal: Could not read from remote repository.",
            "ERROR: Repository not found.\n\
             fatal: Could not read from remote repository.",
            "remote: ERROR: The project you were looking for could not be found or you don't \
             have permission to view it.\n\
             fatal: Could not read from remote repository.",
        ] {
            assert!(retry_is_idle(said), "{said}");
        }
        for said in [
            "fatal: unable to access 'https://github.com/o/r.git/': Could not resolve host: github.com",
            "fatal: unable to access 'https://example.com/r.git/': The requested URL returned error: 403",
            "fatal: unable to access 'https://example.com/r.git/': The requested URL returned error: 500",
            "ssh: Could not resolve hostname forge.test: Name or service not known\n\
             fatal: Could not read from remote repository.",
            "remote: the repository 'r' is being moved\n\
             fatal: unable to access 'https://example.com/r.git/': The requested URL returned error: 503",
        ] {
            assert!(!retry_is_idle(said), "{said}");
        }
    }

    /// No route and no such name are git's own words to show.
    #[test]
    fn a_remote_that_is_simply_away_is_nobodys_want() {
        assert_eq!(
            unreached(
                "fatal: unable to access 'https://github.com/o/r.git/': Could not resolve host: github.com"
            ),
            None
        );
        assert_eq!(
            unreached("fatal: '../gone.git' does not appear to be a git repository"),
            None
        );
    }
}
