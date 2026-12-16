//! What a repository keeps off its graph: whole sections of the left menu,
//! folders of refs, and refs, worktrees and stashes one by one
//! (デザイン規約 §左メニューの所作).
//!
//! **A section or a folder is kept as the one key it is**, not as what was
//! in it the day it was hidden: a branch fetched into it later is hidden
//! too, and the rules stay as few as the rows a person pressed. **One thing
//! in it shown again ends it as a whole** (user decision — ask before
//! changing): the key goes, what it still held is hidden one by one — a
//! folder beside the one shown as that folder — and what arrives from then
//! on is drawn ([`Hiding::toggled`]). So no key ever stands under another,
//! and what a key says is all there is to say about what is in it.
//!
//! What the graph leaves out is **left out of the walk** (`session::hidden`),
//! so the commits only hidden refs reach are never laid or held as rows: of a
//! hidden branch's the ids alone are read, for what its menu asks
//! (`session::undrawn`). The sidebar still lists everything: it is where a
//! thing comes back from.
//!
//! **Where the reader stands is drawn whatever the rules say** (user
//! decision — ask before changing): the walk starts from `HEAD`, the branch
//! it is on wears its chip, and this window's own worktree has its row. The
//! rule stands all the same, and takes hold once HEAD has moved on.

/// Where each kind of thing lives, as a key starts — the left menu's
/// sections. The refs' are git's own namespaces; a worktree is named by
/// where it is (`session::same_path_key`) and a stash by its commit, since
/// `stash@{n}` moves with every push.
pub const BRANCHES: &str = "refs/heads/";
pub const REMOTES: &str = "refs/remotes/";
pub const WORKTREES: &str = "worktrees/";
pub const STASHES: &str = "stashes/";
pub const TAGS: &str = "refs/tags/";

/// Every section, in the left menu's order.
pub const SECTIONS: [&str; 5] = [BRANCHES, REMOTES, WORKTREES, STASHES, TAGS];

/// The namespaces git reads a key of as a pattern ([`Hiding::excludes`]).
const REFS: [&str; 3] = [BRANCHES, REMOTES, TAGS];

/// The sections listed as a tree, where a folder has a row and an eye of
/// its own. The others are listed flat: a key on a folder there would hide
/// what arrives in it with no row to say so or to take it off.
const TREES: [&str; 2] = [BRANCHES, REMOTES];

/// What one repository hides: the keys of sections (`refs/tags/`), folders
/// (`refs/remotes/origin/`) and things by name (`refs/heads/main`), sorted,
/// none under another.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hiding {
    hidden: Vec<crate::Name>,
}

impl Hiding {
    /// The keys a file wrote down ([`Hiding::keys`]). One nothing could have
    /// is dropped (a glob's `*` in one would widen what the walk leaves
    /// out), and so is one under another.
    pub fn from_keys<'a>(keys: impl IntoIterator<Item = &'a str>) -> Self {
        let mut hidden: Vec<crate::Name> = keys
            .into_iter()
            .filter(|key| is_key(key))
            .map(crate::Name::from)
            .collect();
        // A folder sorts before everything in it.
        hidden.sort();
        let mut kept = Self::default();
        for key in hidden {
            if !kept.hides(&key) {
                kept.hidden.push(key);
            }
        }
        kept
    }

    /// The keys, in order — what a file writes down.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.hidden.iter().map(crate::Name::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.hidden.is_empty()
    }

    /// Whether `key` — a thing, a folder or a section — is hidden: by a key
    /// of its own, or with a folder or the section it is in.
    pub fn hides(&self, key: &str) -> bool {
        !self.is_empty() && self.over(key).is_some()
    }

    /// Whether anything in `section` is hidden.
    pub fn hides_in(&self, section: &str) -> bool {
        self.keys().any(|key| key.starts_with(section))
    }

    /// The set with `key` turned the other way from how it stands now.
    ///
    /// Hidden, a folder or a section takes the keys in it into its own.
    /// Shown, `key` ends the one it was hidden with: what else that held of
    /// `listed` — everything its section has now, by full key — is hidden
    /// under keys of its own, each the widest folder `key` is not in.
    #[must_use]
    pub fn toggled<'a>(&self, key: &str, listed: impl IntoIterator<Item = &'a str>) -> Self {
        if !is_key(key) {
            return self.clone();
        }
        let Some(over) = self.over(key) else {
            return Self::from_keys(self.keys().chain([key]));
        };
        let beside = listed
            .into_iter()
            .filter(|name| covers(over, name) && !covers(key, name))
            .map(|name| beside(key, name));
        Self::from_keys(self.keys().filter(|kept| *kept != over).chain(beside))
    }

    /// The set without the keys on things `listed` says are gone from
    /// `section` — or `None` where every one still stands. A folder's stays,
    /// and the section's: a folder emptied today is where the next branch
    /// fetched into it lands, and the key is what hides that branch.
    pub fn pruned(&self, section: &str, listed: impl Fn(&str) -> bool) -> Option<Self> {
        let stands = |key: &str| is_folder(key) || !key.starts_with(section) || listed(key);
        // Asked of every listing, which nearly always has them all.
        if self.keys().all(&stands) {
            return None;
        }
        let hidden = self.hidden.iter().filter(|key| stands(key));
        Some(Self {
            hidden: hidden.cloned().collect(),
        })
    }

    /// The set with `to` hidden as `from` is, which goes by that name now —
    /// or `None` where `from` has no key of its own: hidden with a folder, it
    /// is the folder that is hidden, whatever leaves it or comes into it.
    ///
    /// `from`'s own key goes once a listing no longer has that name
    /// ([`Hiding::pruned`]), and not before: a tag renamed here still goes by
    /// it on the remotes that carry it.
    pub fn renamed(&self, from: &str, to: &str) -> Option<Self> {
        self.keys()
            .any(|key| key == from)
            .then(|| Self::from_keys(self.keys().chain([to])))
    }

    /// The refs hidden in `section`, as git is told to start from them: one
    /// by its full name, a folder by the pattern all in it match
    /// (git-rev-list(1) `--glob`, whose `*` crosses `/`).
    pub fn globs(&self, section: &str) -> impl Iterator<Item = String> {
        let here = self.keys().filter(move |key| key.starts_with(section));
        here.map(|key| match is_folder(key) {
            true => format!("--glob={key}*"),
            false => key.to_string(),
        })
    }

    /// The `--exclude` patterns to put before the walk's `--branches`,
    /// `--remotes` or `--tags` (`section`): one per key there, by the name
    /// the option matches — the short name, so a full one would exclude
    /// nothing — and a folder's with `*` after its slash (git's `*` crosses
    /// `/` here: `origin/*` takes `origin/dependabot/x` too). Each pattern
    /// applies to the one option after it and is gone after it (git-log(1)
    /// `--exclude`).
    ///
    /// A remote's `HEAD` goes with the first key among the remotes: it is
    /// another name of one of its branches, which no listing names
    /// (`refs::list`) and which would bring a hidden one back.
    pub fn excludes(&self, section: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .keys()
            .filter_map(|key| key.strip_prefix(section))
            .map(|short| match short.strip_suffix('/') {
                Some(folder) => format!("{folder}/*"),
                None => short.to_string(),
            })
            .collect();
        if section == REMOTES && !out.is_empty() {
            out.push("*/HEAD".to_string());
        }
        out
    }

    /// The key hiding `key`: its own, or the folder or section over it.
    fn over(&self, key: &str) -> Option<&str> {
        let ends = key.match_indices('/').map(|(at, _)| at + 1);
        ends.filter_map(|end| key.get(..end))
            .filter(|over| is_folder(over))
            .chain([key])
            .find_map(|over| {
                let at = self
                    .hidden
                    .binary_search_by(|held| held.as_str().cmp(over))
                    .ok()?;
                self.hidden.get(at).map(crate::Name::as_str)
            })
    }
}

/// The stash entry `key` names; `None` for every other key.
pub fn stash_of(key: &str) -> Option<crate::oid::Oid> {
    crate::oid::Oid::from_hex_str(key.strip_prefix(STASHES)?).ok()
}

/// Whether `key` is `name`'s own or a folder or section over it.
pub(crate) fn covers(key: &str, name: &str) -> bool {
    key == name || (is_folder(key) && name.starts_with(key))
}

/// Whether `key` is a section's or a folder's, which hide what is in them
/// and what comes into them. A worktree at a drive's root ends in a slash
/// too (`worktrees/d:/`), and is neither.
fn is_folder(key: &str) -> bool {
    key.ends_with('/') && (SECTIONS.contains(&key) || in_a_tree(key))
}

fn in_a_tree(key: &str) -> bool {
    TREES.iter().any(|section| key.starts_with(section))
}

/// The widest key `name` is under and `shown` is not: the folder `name` is
/// in where the two part, or `name` itself — always, in a section listed
/// flat.
fn beside<'a>(shown: &str, name: &'a str) -> &'a str {
    if !in_a_tree(name) {
        return name;
    }
    let mut end = 0;
    for part in name.split_inclusive('/') {
        end += part.len();
        match name.get(..end) {
            Some(over) if !shown.starts_with(over) => return over,
            _ => {}
        }
    }
    name
}

/// Whether `key` names a section, or something in one. A ref's or a ref
/// folder's holds nothing git would read as a pattern or refuse in a refname
/// (`check-ref-format`): a key comes from a file a person can edit, and goes
/// into `--exclude`.
fn is_key(key: &str) -> bool {
    let Some(rest) = REFS.iter().find_map(|section| key.strip_prefix(section)) else {
        return key.starts_with(WORKTREES) || key == STASHES || stash_of(key).is_some();
    };
    rest.is_empty()
        || (rest
            .strip_suffix('/')
            .filter(|_| is_folder(key))
            .unwrap_or(rest)
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
            && !key.chars().any(|c| {
                c.is_control() || matches!(c, ' ' | '*' | '?' | '[' | '\\' | '~' | '^' | ':')
            }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(keys: &[&str]) -> Hiding {
        Hiding::from_keys(keys.iter().copied())
    }

    fn keys(hiding: &Hiding) -> Vec<&str> {
        hiding.keys().collect()
    }

    const LISTED: [&str; 6] = [
        "refs/heads/feature/a",
        "refs/heads/feature/b",
        "refs/heads/feature/deep/c",
        "refs/heads/feature/deep/d",
        "refs/heads/feature/other/e",
        "refs/heads/main",
    ];

    #[test]
    fn a_folder_hides_everything_in_it_and_only_that() {
        let hiding = set(&["refs/heads/feature/"]);
        assert!(hiding.hides("refs/heads/feature/a"));
        assert!(hiding.hides("refs/heads/feature/deep/b"));
        assert!(hiding.hides("refs/heads/feature/deep/"));
        assert!(hiding.hides("refs/heads/feature/"));
        assert!(!hiding.hides("refs/heads/feature"));
        assert!(!hiding.hides("refs/heads/features/a"));
        assert!(!hiding.hides("refs/remotes/feature/a"));
        assert!(hiding.hides_in(BRANCHES) && !hiding.hides_in(REMOTES));
    }

    #[test]
    fn a_section_hides_everything_it_lists() {
        for section in [BRANCHES, REMOTES, WORKTREES, STASHES, TAGS] {
            let hiding = Hiding::default().toggled(section, []);
            assert_eq!(keys(&hiding), vec![section]);
            assert!(hiding.hides(section) && hiding.hides(&format!("{section}x")));
            assert!(hiding.toggled(section, []).is_empty(), "and shows it again");
        }
    }

    /// A rename hides the new name too, and a listing tells whether the old
    /// one is gone: a tag's is not where a remote still carries it.
    #[test]
    fn a_rename_hides_the_new_name_until_a_listing_settles_the_old() {
        let hiding = set(&["refs/heads/a", "refs/heads/feature/"]);
        let both = hiding.renamed("refs/heads/a", "refs/heads/b").unwrap();
        assert!(both.hides("refs/heads/a") && both.hides("refs/heads/b"));
        let gone = both.pruned(BRANCHES, |key| key == "refs/heads/b").unwrap();
        assert_eq!(keys(&gone), vec!["refs/heads/b", "refs/heads/feature/"]);
        assert_eq!(both.pruned(BRANCHES, |_| true), None, "both still listed");

        let into = hiding.renamed("refs/heads/a", "refs/heads/feature/a");
        assert_eq!(into.unwrap(), hiding, "hidden with the folder it went into");
        assert_eq!(hiding.renamed("refs/heads/feature/a", "refs/heads/c"), None);
    }

    #[test]
    fn hiding_a_folder_takes_the_keys_in_it_into_its_own() {
        let hiding = set(&["refs/heads/feature/a", "refs/heads/feature/deep/"]);
        assert!(!hiding.hides("refs/heads/feature/"), "not as a whole yet");
        let whole = hiding.toggled("refs/heads/feature/", LISTED);
        assert_eq!(keys(&whole), vec!["refs/heads/feature/"]);
        let section = whole.toggled(BRANCHES, LISTED);
        assert_eq!(keys(&section), vec![BRANCHES]);
    }

    /// One branch shown again ends the folder as a whole: the rest stays
    /// hidden under keys of its own, a folder beside it as that folder.
    #[test]
    fn one_shown_again_ends_the_folder_and_leaves_the_rest_hidden() {
        let hiding = set(&["refs/heads/feature/"]);
        let one = hiding.toggled("refs/heads/feature/deep/c", LISTED);
        assert_eq!(
            keys(&one),
            vec![
                "refs/heads/feature/a",
                "refs/heads/feature/b",
                "refs/heads/feature/deep/d",
                "refs/heads/feature/other/",
            ]
        );
        assert!(!one.hides("refs/heads/feature/") && !one.hides("refs/heads/feature/deep/"));
        assert!(
            !one.hides("refs/heads/feature/new"),
            "what arrives is drawn"
        );
        assert!(
            one.hides("refs/heads/feature/other/new"),
            "not where a folder stands"
        );

        let folder = hiding.toggled("refs/heads/feature/deep/", LISTED);
        assert_eq!(
            keys(&folder),
            vec![
                "refs/heads/feature/a",
                "refs/heads/feature/b",
                "refs/heads/feature/other/",
            ]
        );
    }

    #[test]
    fn one_shown_again_ends_the_section() {
        let hiding = set(&[BRANCHES, "refs/tags/v1"]);
        let one = hiding.toggled("refs/heads/main", LISTED);
        assert_eq!(keys(&one), vec!["refs/heads/feature/", "refs/tags/v1"]);
    }

    /// A section listed flat has no row for a folder, so no key may stand
    /// for one: the rest is hidden by name, and what arrives is drawn.
    #[test]
    fn one_shown_again_in_a_flat_section_leaves_the_rest_by_name() {
        let held = ["worktrees/c:/a/wt", "worktrees/c:/a/wt2", "worktrees/c:/b"];
        let one = set(&[WORKTREES]).toggled("worktrees/c:/a/wt", held);
        assert_eq!(keys(&one), vec!["worktrees/c:/a/wt2", "worktrees/c:/b"]);

        let held = ["refs/tags/release/1", "refs/tags/release/2", "refs/tags/v1"];
        let one = set(&[TAGS]).toggled("refs/tags/v1", held);
        assert_eq!(
            keys(&one),
            vec!["refs/tags/release/1", "refs/tags/release/2"]
        );
        assert!(!one.hides("refs/tags/release/3"));
        assert!(set(&["refs/tags/release/"]).is_empty(), "no row wears it");
    }

    /// A worktree at a drive's root is spelled with a slash at its end, and
    /// is no folder of the worktrees under it all the same.
    #[test]
    fn a_worktree_at_a_drives_root_is_no_folder() {
        let held = ["worktrees/c:/a", "worktrees/d:/", "worktrees/d:/wt"];
        let root = Hiding::default().toggled("worktrees/d:/", held);
        assert!(root.hides("worktrees/d:/") && !root.hides("worktrees/d:/wt"));
        assert!(root.toggled("worktrees/d:/", held).is_empty());
        let one = set(&[WORKTREES]).toggled("worktrees/d:/", held);
        assert_eq!(keys(&one), vec!["worktrees/c:/a", "worktrees/d:/wt"]);
        let gone = root.pruned(WORKTREES, |_| false);
        assert!(gone.expect("it goes with the worktree").is_empty());
    }

    #[test]
    fn what_a_file_says_twice_or_wrongly_is_left_out() {
        let oid = "0123456789012345678901234567890123456789";
        let stash = format!("stashes/{oid}");
        let hiding = set(&[
            "refs/heads/feature/a",
            "refs/heads/feature/",
            "refs/heads/feature/",
            "refs/heads/*",
            "refs/heads/a b",
            "refs/heads//a",
            "refs/heads/../a",
            "refs/notes/x",
            "stashes/stash@{0}",
            &stash,
            "",
        ]);
        assert_eq!(keys(&hiding), vec!["refs/heads/feature/", stash.as_str()]);
        assert_eq!(hiding.toggled("refs/heads/*", LISTED), hiding);
    }

    #[test]
    fn what_is_hidden_is_named_to_git_in_full() {
        let hiding = set(&[REMOTES, "refs/heads/feature/", "refs/heads/old"]);
        let branches: Vec<String> = hiding.globs(BRANCHES).collect();
        assert_eq!(branches, ["--glob=refs/heads/feature/*", "refs/heads/old"]);
        let remotes: Vec<String> = hiding.globs(REMOTES).collect();
        assert_eq!(remotes, ["--glob=refs/remotes/*"]);
        assert_eq!(hiding.globs(TAGS).count(), 0);
    }

    /// A remote's `HEAD` is a second name of one of its branches: it goes
    /// with the first one hidden, or it brings it back.
    #[test]
    fn the_patterns_are_the_short_names_and_a_remotes_head_goes_with_them() {
        let hiding = set(&["refs/heads/feature/", "refs/remotes/origin/main"]);
        assert_eq!(hiding.excludes(BRANCHES), vec!["feature/*"]);
        assert_eq!(hiding.excludes(REMOTES), vec!["origin/main", "*/HEAD"]);
        assert!(hiding.excludes(TAGS).is_empty());
    }

    #[test]
    fn a_thing_gone_takes_its_key_and_a_folder_keeps_its_own() {
        let hiding = set(&["refs/heads/feature/", "refs/heads/old", "refs/tags/v1"]);
        let kept = hiding.pruned(BRANCHES, |_| false).expect("one is gone");
        assert_eq!(keys(&kept), vec!["refs/heads/feature/", "refs/tags/v1"]);
        assert_eq!(kept.pruned(BRANCHES, |_| false), None);
        assert_eq!(hiding.pruned(BRANCHES, |_| true), None);
    }
}
