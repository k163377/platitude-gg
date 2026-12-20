//! What the tab tells beside its writes' answers, as a notice: a merge or a
//! rebase pressed on a ref's row that landed on the row's commit where the
//! ref pointed to another commit by then (`SessionEvent::RowRefMoved`), a
//! move that wrote over commits (`SessionEvent::MoveRanOver`), a read that
//! failed (`SessionEvent::OpFailed`).

use platitude_core::refs::RefNamespace;
use qtbridge::qtbridge_type_lib::QVariantMap;

use super::wire::{Fields, Record, field};

/// As the page says it (`RepoPage.tellRowMoved`): `rebase` for a rebase
/// (else a merge), the ref's kind as the mark its name wears (`branch` /
/// `remote` / `tag`, [`space_word`]) and its name as the row spelled it,
/// and the row's commit, which the write took, as the rows spell a commit
/// (`GraphRowItem.short_sha`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowMoved {
    pub rebase: bool,
    pub space: String,
    pub name: String,
    pub row: String,
}

/// A landed move of the branch `local` that wrote over `count` commits
/// written to it from outside after it was shown (`RepoPage.tellMoveOver`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MoveOver {
    pub local: String,
    pub count: i32,
}

impl Record for MoveOver {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("local", &self.local)
            .put("count", &self.count)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            local: field(map, "local")?,
            count: field(map, "count")?,
        })
    }
}

/// A read that failed, `op` which (`ReportWords.readFailed`), and what this
/// application says of it where the command log has no row that does, and
/// the run of git whose row does otherwise (`TabMsg::ReadFailed`;
/// `RepoPage.tellReadFailure`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadFailure {
    pub op: String,
    pub own_words: String,
    pub command: String,
}

impl Record for ReadFailure {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("op", &self.op)
            .put("ownWords", &self.own_words)
            .put("command", &self.command)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            op: field(map, "op")?,
            own_words: field(map, "ownWords")?,
            command: field(map, "command")?,
        })
    }
}

/// The mark a ref of the kind `space` wears on the screen.
#[must_use]
pub fn space_word(space: RefNamespace) -> &'static str {
    match space {
        RefNamespace::LocalBranch => "branch",
        RefNamespace::RemoteBranch => "remote",
        RefNamespace::Tag => "tag",
    }
}

impl Record for RowMoved {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("rebase", &self.rebase)
            .put("space", &self.space)
            .put("name", &self.name)
            .put("row", &self.row)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            rebase: field(map, "rebase")?,
            space: field(map, "space")?,
            name: field(map, "name")?,
            row: field(map, "row")?,
        })
    }
}
