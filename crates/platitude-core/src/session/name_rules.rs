//! What the name boxes ask of the repository's configuration beyond its
//! ref store: Git for Windows' whole-path limit (`ref_files::PathLimit`).

use super::*;
use crate::ref_files::{Logged, PathLimit, System};

/// The two keys, read with one `--get-regexp` that names each record's
/// level (`--show-scope`), which `core.longpaths` is decided by.
const PATTERN: &str = r"^core\.(longpaths|logallrefupdates)$";

impl RepoSession {
    /// Reads where Git for Windows draws a ref's whole path here, as a name
    /// box opens: a `core.longpaths` set since the last box is read by the
    /// next. Answers [`SessionEvent::NameRules`]; asks nothing where no
    /// such limit can be — another system, or a reftable.
    pub fn read_name_rules(self: &Arc<Self>) {
        let Some(info) = self.repo_info() else {
            return;
        };
        if System::HERE != System::Windows || info.ref_store != crate::repo::RefStore::Files {
            return;
        }
        let common = info
            .config_path
            .parent()
            .map_or(0, |common| common.to_string_lossy().encode_utf16().count());
        self.spawn_read_latest(
            "name-rules",
            &self.latest.name_rules,
            move |s, workdir, cancel| async move {
                let cmd = GitCommand::new()
                    .cwd(&workdir)
                    // Exit 1: neither key is set.
                    .answers_by_code(1)
                    .args(["config", "-z", "--show-scope", "--get-regexp", PATTERN]);
                let out = s.executor.run_unchecked(cmd, &cancel).await?;
                let records = match out.code {
                    0 => out.stdout,
                    1 => Vec::new(),
                    _ => return Err(out.failed()),
                };
                Ok(SessionEvent::NameRules {
                    path_limit: path_limit(&records, common),
                })
            },
        );
    }
}

/// The limit a `-z --show-scope` read sets: `<scope>\0<key>\n<value>\0`
/// per record, lowest level first. `None` where `core.longpaths` is on.
///
/// Git for Windows takes `core.longpaths` from the highest level that sets
/// it — system over global over `-c` over the repository's own file, the
/// last record within one (2.55.windows, a 240-character branch: global
/// `true` beside local `false` is made, global `false` beside local `true`
/// is refused, system `false` beside global `true` is refused) — where
/// `logAllRefUpdates`, like every other key, is the last record. Unset, it
/// logs the branches, as git does with a working tree.
fn path_limit(bytes: &[u8], common: usize) -> Option<PathLimit> {
    // The level `core.longpaths` was last taken from and what it said;
    // a lower rank stands over a higher one.
    let mut long_paths: Option<(u8, bool)> = None;
    let mut logged = Logged::Branches;
    let mut fields = bytes
        .split(|b| *b == 0)
        .filter(|field| !field.is_empty())
        .map(String::from_utf8_lossy);
    while let (Some(scope), Some(record)) = (fields.next(), fields.next()) {
        let (key, value) = match record.split_once('\n') {
            Some((key, value)) => (key, Some(value)),
            None => (record.as_ref(), None),
        };
        match key {
            "core.longpaths" => {
                let rank = match scope.as_ref() {
                    "system" => 0,
                    "global" => 1,
                    "command" => 2,
                    _ => 3,
                };
                if long_paths.is_none_or(|(taken, _)| rank <= taken) {
                    long_paths = Some((rank, crate::config::parse_bool(value)));
                }
            }
            "core.logallrefupdates" => {
                logged = match value {
                    // not git's words: the setting's own value
                    Some(value) if value.trim().eq_ignore_ascii_case("always") => {
                        Logged::Everything
                    }
                    value if crate::config::parse_bool(value) => Logged::Branches,
                    _ => Logged::Nothing,
                };
            }
            _ => {}
        }
    }
    let long_paths = long_paths.is_some_and(|(_, on)| on);
    (!long_paths).then_some(PathLimit { common, logged })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// `<scope>\0<key>\n<value>\0` records, as `--show-scope -z` prints them.
    fn scoped(records: &[(&str, &str)]) -> Vec<u8> {
        let mut v = Vec::new();
        for (scope, record) in records {
            v.extend_from_slice(scope.as_bytes());
            v.push(0);
            v.extend_from_slice(record.as_bytes());
            v.push(0);
        }
        v
    }

    #[test]
    fn long_paths_on_lifts_the_limit_from_the_highest_level_that_sets_it() {
        let limit = |logged| Some(PathLimit { common: 7, logged });
        let on = "core.longpaths\ntrue";
        let off = "core.longpaths\nfalse";
        assert_eq!(path_limit(&scoped(&[]), 7), limit(Logged::Branches));
        assert_eq!(path_limit(&scoped(&[("local", on)]), 7), None);
        assert_eq!(
            path_limit(&scoped(&[("global", on), ("local", off)]), 7),
            None
        );
        assert_eq!(
            path_limit(&scoped(&[("global", off), ("local", on)]), 7),
            limit(Logged::Branches)
        );
        assert_eq!(
            path_limit(&scoped(&[("system", off), ("global", on)]), 7),
            limit(Logged::Branches)
        );
        assert_eq!(
            path_limit(&scoped(&[("local", on), ("command", off)]), 7),
            limit(Logged::Branches)
        );
        assert_eq!(
            path_limit(&scoped(&[("local", off), ("local", on)]), 7),
            None
        );
        assert_eq!(
            path_limit(&scoped(&[("local", "core.logallrefupdates\nalways")]), 7),
            limit(Logged::Everything)
        );
        assert_eq!(
            path_limit(&scoped(&[("global", "core.logallrefupdates\nfalse")]), 7),
            limit(Logged::Nothing)
        );
    }
}
