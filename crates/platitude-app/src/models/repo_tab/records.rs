//! The records a tab hands QML and takes back: what a remote was asked
//! about, a write's report, the commit editor's unsent words, the rows a
//! delete has taken off the screen, and a press on part of a diff.

use platitude_core::remote::RemoteBranch;

use crate::encode::{Fields, PartAt, Record, Routing, field};

/// The name a remote was asked about (`checkRemoteBranch`), and the branch
/// here whose history the answer weighed it against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteBranchAsked {
    pub target: RemoteBranch,
    pub local: String,
}

impl Record for RemoteBranchAsked {
    fn to_map(&self) -> qtbridge::qtbridge_type_lib::QVariantMap {
        Fields::new()
            .put("remote", &self.target.remote)
            .put("branch", &self.target.branch)
            .put("local", &self.local)
            .done()
    }

    fn from_map(map: &qtbridge::qtbridge_type_lib::QVariantMap) -> Option<Self> {
        Some(Self {
            target: RemoteBranch {
                remote: field(map, "remote")?,
                branch: field(map, "branch")?,
            },
            local: field(map, "local")?,
        })
    }
}

/// What a write that did not happen — or a stash's landing with something to
/// tell (`SessionEvent::StashTold`) — says for itself, for the page's notice
/// (デザイン規約 §答えの要らない報せ): `kind` (`drain::report_word`) is what both
/// sentences turn on, `remote` and `name` what it is about, `fact` the one
/// thing the second line names beside them (`WriteReport::fact`), and
/// `files` the files it is about, all of them (`WriteReport::files`) —
/// never anybody's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reported {
    pub kind: String,
    pub remote: String,
    pub name: String,
    pub fact: String,
    pub files: Vec<String>,
}

impl Record for Reported {
    fn to_map(&self) -> qtbridge::qtbridge_type_lib::QVariantMap {
        Fields::new()
            .put("kind", &self.kind)
            .put("remote", &self.remote)
            .put("name", &self.name)
            .put("fact", &self.fact)
            .put("files", &self.files)
            .done()
    }

    fn from_map(map: &qtbridge::qtbridge_type_lib::QVariantMap) -> Option<Self> {
        Some(Self {
            kind: field(map, "kind")?,
            remote: field(map, "remote")?,
            name: field(map, "name")?,
            fact: field(map, "fact")?,
            files: field(map, "files")?,
        })
    }
}

/// A stash's landing with something to tell (`SessionEvent::StashTold`):
/// the write's `id`, which the log's rows of it carry
/// (`CommandsModel.sendTo`), and its report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StashNews {
    pub id: i32,
    pub report: Reported,
}

impl Record for StashNews {
    fn to_map(&self) -> qtbridge::qtbridge_type_lib::QVariantMap {
        Fields::new()
            .put("id", &self.id)
            .put_record("report", Some(&self.report))
            .done()
    }

    fn from_map(map: &qtbridge::qtbridge_type_lib::QVariantMap) -> Option<Self> {
        Some(Self {
            id: field(map, "id")?,
            report: crate::encode::optional_record(map, "report")??,
        })
    }
}

/// The commit editor's unsent words as the tab holds them while it has no
/// page (`hub::Draft`), handed back whole: the words and whether they
/// were an amend's travel together.
impl Record for crate::hub::Draft {
    fn to_map(&self) -> qtbridge::qtbridge_type_lib::QVariantMap {
        Fields::new()
            .put("subject", &self.subject)
            .put("body", &self.body)
            .put("amending", &self.amending)
            .done()
    }

    fn from_map(map: &qtbridge::qtbridge_type_lib::QVariantMap) -> Option<Self> {
        Some(Self {
            subject: field(map, "subject")?,
            body: field(map, "body")?,
            amending: field(map, "amending")?,
        })
    }
}

/// What `RepoTab.goneRows` hands the graph (`GraphModel.setGone`), under the
/// fields' own names.
impl Record for crate::ops::Rows {
    fn to_map(&self) -> qtbridge::qtbridge_type_lib::QVariantMap {
        Fields::new()
            .put("branch", &self.branch)
            .put("remote", &self.remote)
            .put("tag", &self.tag)
            .put("stash", &self.stash)
            .put("worktree", &self.worktree)
            .put("worktreeChip", &self.worktree_chip)
            .put("worktreeBranch", &self.worktree_branch)
            .done()
    }

    fn from_map(map: &qtbridge::qtbridge_type_lib::QVariantMap) -> Option<Self> {
        Some(Self {
            branch: field(map, "branch")?,
            remote: field(map, "remote")?,
            tag: field(map, "tag")?,
            stash: field(map, "stash")?,
            worktree: field(map, "worktree")?,
            worktree_chip: field(map, "worktreeChip")?,
            worktree_branch: field(map, "worktreeBranch")?,
        })
    }
}

/// `bucket` / `path` / `origPath` / `hunk` / `line` (the pane's signed
/// pair, `PartAt::of`) / `fingerprint` (hex, as `DiffModel.fingerprint`
/// holds it) / `whole`. A record that does not read is no press: a
/// conflicted file's, a row outside any hunk, a diff with no fingerprint
/// yet.
impl Record for crate::ops::Spot {
    fn to_map(&self) -> qtbridge::qtbridge_type_lib::QVariantMap {
        let (hunk, line) = self.at.signed();
        Fields::new()
            .put("bucket", self.bucket.word())
            .put("path", &self.path)
            .put("origPath", &self.orig_path)
            .put("hunk", &hunk)
            .put("line", &line)
            .put("fingerprint", format!("{:x}", self.fingerprint).as_str())
            .put("whole", &self.whole)
            .done()
    }

    fn from_map(map: &qtbridge::qtbridge_type_lib::QVariantMap) -> Option<Self> {
        let bucket = Routing::of_word(&field::<String>(map, "bucket")?)
            .filter(|bucket| *bucket != Routing::Conflicts)?;
        let fingerprint = u64::from_str_radix(&field::<String>(map, "fingerprint")?, 16).ok()?;
        Some(Self {
            bucket,
            path: field(map, "path")?,
            orig_path: field(map, "origPath")?,
            at: PartAt::of(field(map, "hunk")?, field(map, "line")?)?,
            fingerprint,
            whole: field(map, "whole")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use qtbridge::qtbridge_type_lib::{QString, QVariant};

    use super::*;
    use crate::ops::Spot;

    /// Every record a tab hands QML comes back as it went, under the
    /// fields' own names.
    #[test]
    fn a_tabs_records_round_trip() {
        let asked = RemoteBranchAsked {
            target: RemoteBranch {
                remote: "my/fork".into(),
                branch: "feature/x".into(),
            },
            local: "x".into(),
        };
        assert_eq!(RemoteBranchAsked::from_map(&asked.to_map()), Some(asked));
        let report = Reported {
            kind: "outdated".into(),
            remote: "origin".into(),
            name: "main".into(),
            fact: String::new(),
            files: vec!["README.md".into(), "docs/a b.md".into()],
        };
        assert_eq!(Reported::from_map(&report.to_map()), Some(report));
        let draft = crate::hub::Draft {
            subject: "fix: the subject".into(),
            body: "The body.\n".into(),
            amending: true,
        };
        assert_eq!(crate::hub::Draft::from_map(&draft.to_map()), Some(draft));
        let rows = crate::ops::Rows {
            branch: vec!["topic".into(), "spike".into()],
            worktree_chip: vec!["topic-tree".into()],
            worktree_branch: vec!["topic".into()],
            ..crate::ops::Rows::default()
        };
        assert_eq!(crate::ops::Rows::from_map(&rows.to_map()), Some(rows));
    }

    /// The pane's record of a press reads back as itself, and one that names
    /// no part of a worktree diff is no press: a conflicted file's, a
    /// committed diff's, a row outside any hunk, a diff with no fingerprint.
    #[test]
    fn a_press_record_reads_once_and_names_a_part_or_nothing() {
        let press = Spot {
            bucket: Routing::Unstaged,
            path: "a.txt".into(),
            orig_path: String::new(),
            at: PartAt {
                hunk: 1,
                line: None,
            },
            fingerprint: 0xaaaa,
            whole: true,
        };
        assert_eq!(Spot::from_map(&press.to_map()), Some(press.clone()));
        let line = Spot {
            at: PartAt {
                hunk: 2,
                line: Some(5),
            },
            ..press.clone()
        };
        assert_eq!(Spot::from_map(&line.to_map()), Some(line));
        let with = |key: &'static str, value: &str| {
            let mut map = press.to_map();
            map.insert(QString::from(key), QVariant::from(&QString::from(value)));
            Spot::from_map(&map)
        };
        assert_eq!(with("bucket", "conflicts"), None, "a conflicted file's");
        assert_eq!(with("bucket", "commit"), None, "a committed diff's");
        assert_eq!(with("fingerprint", ""), None, "no bytes read yet");
        let mut outside = press.to_map();
        outside.insert(QString::from("hunk"), QVariant::from(&-1_i32));
        assert_eq!(Spot::from_map(&outside), None, "a row outside any hunk");
    }
}
