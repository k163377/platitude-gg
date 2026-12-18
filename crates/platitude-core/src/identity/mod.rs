//! Who commits are attributed to, and how they are signed — both ordinary
//! git configuration, read so the UI can ask for an identity before the
//! first commit fails and say whether signing is in play.
//!
//! A signing passphrase is the agent's to ask for. git's input is empty
//! and its output piped (on Windows its console shows no window), so a
//! terminal pinentry (`pinentry-tty`, `pinentry-curses`) cannot ask in
//! this window; a graphical one is the user's configuration matter.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::config;
use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor};

mod local;
mod read;
mod shown;
mod values;
mod verify;
mod write;

// Callers asking for an identity spell it `identity::ConfigScope`.
pub use crate::config::ConfigScope;
pub use local::{load_local, set_local_identity};
pub use read::{
    AuthorConfig, Identity, MergeFf, Needs, Recordable, Recorded, SignatureFormat, SigningConfig,
    load,
};
pub use shown::shown;
// Reached by the siblings through `use super::*`.
use read::{configured, parse_config};
pub use values::IdentityValues;
pub use verify::{Signature, SignatureStatus, verify_commit};
pub use write::{IdentityWrite, set_identity};
