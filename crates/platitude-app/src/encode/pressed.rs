//! A merge or a rebase pressed on a ref's row, told once it landed on the
//! row's commit where the ref pointed to another commit by then
//! (`SessionEvent::RowRefMoved`).

use platitude_core::refs::RefNamespace;
use qtbridge::qtbridge_type_lib::QVariantMap;

use super::wire::{Fields, Record, field};

/// As the page says it (`RepoPage.absorbRowMoved`): `rebase` for a rebase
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
