//! Why a remote could not be reached for want of a credential, as far as
//! git's own words — and OpenSSH's, which git passes through — say. The
//! screen's header line names these three in its own words
//! (デザイン規約 §git が言ったことを読む場所); every other failure to reach
//! a remote (no route, a name that does not resolve, a timeout) is git's
//! first line as it stands. The three are everyday (a new machine, WSL, a
//! first SSH connection), hence a sentence of the screen's (user decision —
//! ask before changing). OpenSSH never translates its words, so they read
//! the same under any locale.

use crate::relied_messages;

/// What kept the remote out of reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreached {
    /// HTTPS, and git had no credential to send: no helper answered and
    /// the prompt is off (`GIT_TERMINAL_PROMPT=0` — prompt.c `git_prompt`),
    /// or a helper's answer was turned down (remote-curl.c `Authentication
    /// failed for`).
    Credentials,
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
    /// The word the screen picks its sentence by (`Words.unreachedWhy`).
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Credentials => "credentials",
            Self::SshKey => "ssh-key",
            Self::HostKey => "host-key",
        }
    }
}

/// Reads which of the three `said` — git's whole message, `LC_ALL=C` —
/// is, if any.
#[must_use]
pub fn unreached(said: &str) -> Option<Unreached> {
    if relied_messages::CREDENTIALS_UNSENT.found_in(said) {
        Some(Unreached::Credentials)
    } else if relied_messages::SSH_KEY_REFUSED.found_in(said) {
        Some(Unreached::SshKey)
    } else if relied_messages::HOST_KEY_UNVERIFIED.found_in(said) {
        Some(Unreached::HostKey)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Copied off git 2.55 with `GIT_TERMINAL_PROMPT=0` and no helper, a
    /// helper's wrong answer, and OpenSSH 9's two refusals as git prints
    /// them.
    #[test]
    fn the_three_wants_are_read_off_gits_and_sshs_words() {
        assert_eq!(
            unreached(
                "fatal: could not read Username for 'https://github.com': terminal prompts disabled"
            ),
            Some(Unreached::Credentials)
        );
        assert_eq!(
            unreached(
                "remote: Invalid username or password.\n\
                 fatal: Authentication failed for 'https://github.com/o/r.git/'"
            ),
            Some(Unreached::Credentials)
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
