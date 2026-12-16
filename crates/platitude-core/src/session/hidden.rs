//! What this repository keeps off its graph ([`crate::hiding`]): the rules
//! the walk starts by and the chips are cut by, and the one hidden thing a
//! click put on it past them (`session::shown_hidden`).
//!
//! **One book holds both ([`RuleBook`]), and whatever moves them moves them
//! there, under one lock**: a press ([`RepoSession::toggle_hiding`]), a
//! rename, and the listings, which say what is gone. The application keeps
//! what the rules come to (`hub::hiding` there) and works none of it out:
//! rules worked out from a copy would put back a key a rename had moved
//! meanwhile.

use std::cell::LazyCell;
use std::collections::HashSet;

use super::*;
use crate::hiding::{BRANCHES, Hiding, REMOTES, STASHES, TAGS, WORKTREES, covers};
use crate::refs::RefEntry;
use crate::stash::StashEntry;
use crate::worktrees::WorktreeEntry;

/// What one repository keeps off its graph. Every session on it draws by
/// the one book and moves it: a rename still out when its tab is closed, or
/// stands in another worktree, lands in the session it was asked of
/// ([`RepoSession::close`]), and the rule has to go along in the one opened
/// since. Whoever opens the sessions holds the book between them.
#[derive(Clone, Default)]
pub struct RuleBook(Arc<Mutex<Rules>>);

impl RuleBook {
    /// The book of a repository that hides what `hiding` says.
    pub fn new(hiding: Arc<Hiding>) -> Self {
        let shown = None;
        let rules = Rules {
            now: Showing { hiding, shown },
            ..Rules::default()
        };
        Self(Arc::new(Mutex::new(rules)))
    }

    /// The rules as they stand.
    pub fn hiding(&self) -> Arc<Hiding> {
        Arc::clone(&self.lock().now.hiding)
    }

    /// The book as a session opens on it: what a click showed went with the
    /// page it was made on (`session::shown_hidden`).
    pub(super) fn opened_on(self) -> Self {
        self.lock().now.shown = None;
        self
    }

    /// Has `rename` run — git renaming what `from` names, answered with the
    /// key it goes by from there on — and takes the rule on it along
    /// ([`Rules::rename`]). Until git has answered no listing lets go of that
    /// rule: in between the repository may have the thing by neither name,
    /// the old one taken off first. Without drawing — the reads behind the
    /// write draw.
    pub(super) async fn renaming(
        &self,
        from: String,
        rename: impl Future<Output = Result<String, GitError>>,
    ) -> Result<(), GitError> {
        self.lock().renaming.push(from.clone());
        let mut renaming = Renaming {
            rules: self,
            from,
            to: None,
        };
        renaming.to = Some(rename.await?);
        Ok(())
    }

    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, Rules> {
        relock(&self.0)
    }
}

/// The rules in force, and what stands past them.
#[derive(Default)]
pub(super) struct Rules {
    pub(super) now: Showing,
    /// When git was last through renaming one of them ([`Standing::stamp`]):
    /// a listing that looked before has the thing under its old name alone,
    /// or by neither.
    renamed: u64,
    /// What git is renaming ([`RuleBook::renaming`]).
    renaming: Vec<String>,
}

impl Rules {
    /// What `from` named goes by `to` as of `at`: hidden by a key of its own,
    /// it stays so ([`Hiding::renamed`]), and shown by a click, it stays shown.
    fn rename(&mut self, at: u64, from: &str, to: &str) {
        let rules = self.now.hiding.renamed(from, to);
        let shown = self.now.shown.as_deref() == Some(from);
        if rules.is_some() || shown {
            self.renamed = self.renamed.max(at);
        }
        if let Some(rules) = rules {
            self.now.hiding = Arc::new(rules);
        }
        if shown {
            self.now.shown = Some(to.into());
        }
    }

    /// Lets go of what a listing of `section` that looked at `looked` does
    /// not have: the keys on it ([`Hiding::pruned`]), so that the rules stay
    /// as few as the things that stand, and what a click showed
    /// ([`Self::settle_shown`]). Nothing to draw: of everything that stands
    /// they say what they did. A listing from before a rename lets go of
    /// nothing — the one behind the write has the new name —, and one from
    /// inside it not of what is being renamed, which git may have by neither.
    fn settle(&mut self, looked: u64, section: &str, listed: impl Fn(&str) -> bool) {
        self.settle_shown(looked, section, &listed);
        if looked < self.renamed {
            return;
        }
        let renaming = |key: &str| self.renaming.iter().any(|from| from == key);
        let stands = |key: &str| listed(key) || renaming(key);
        if let Some(rules) = self.now.hiding.pruned(section, stands) {
            self.now.hiding = Arc::new(rules);
        }
    }

    /// As [`Self::settle`], for what a click showed alone: gone by whatever
    /// road, it goes with its name — one that comes back by it is not the one
    /// clicked.
    fn settle_shown(&mut self, looked: u64, section: &str, listed: impl Fn(&str) -> bool) {
        let renaming = |key: &str| self.renaming.iter().any(|from| from == key);
        let gone = |key: &str| key.starts_with(section) && !listed(key) && !renaming(key);
        if looked >= self.renamed {
            self.now.shown.take_if(|key| gone(key));
        }
    }
}

/// A rename git is at ([`RuleBook::renaming`]), over as this goes: with
/// `to` the key git's answer gave the thing, or come to nothing — refused, or
/// given up.
struct Renaming<'a> {
    rules: &'a RuleBook,
    from: String,
    to: Option<String>,
}

impl Drop for Renaming<'_> {
    fn drop(&mut self) {
        let mut rules = self.rules.lock();
        if let Some(at) = rules.renaming.iter().position(|from| *from == self.from) {
            rules.renaming.swap_remove(at);
        }
        let over = Standing::stamp();
        match &self.to {
            Some(to) => rules.rename(over, &self.from, to),
            None => rules.renamed = over,
        }
    }
}

/// What the graph draws at one moment: everything but what the rules hide,
/// and the one hidden thing a click put on it all the same
/// (`session::shown_hidden`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Showing {
    pub(crate) hiding: Arc<Hiding>,
    pub(crate) shown: Option<crate::Name>,
}

impl Showing {
    /// Whether the thing `key` names is drawn.
    pub(crate) fn draws(&self, key: &str) -> bool {
        !self.hiding.hides(key) || self.shown.as_deref() == Some(key)
    }

    /// Whether the stash entry `oid` is.
    pub(crate) fn draws_stash(&self, oid: &Oid) -> bool {
        self.draws_all() || self.draws(&format!("{STASHES}{}", oid.to_hex()))
    }

    /// Whether the worktree at `path` (`same_path_key`) is: its uncommitted
    /// row, and its chip and the commit it stands on where it has no branch.
    pub(crate) fn draws_worktree(&self, path: &str) -> bool {
        self.draws_all() || self.draws(&format!("{WORKTREES}{path}"))
    }

    /// Whether nothing is hidden, which spares spelling any key.
    pub(crate) fn draws_all(&self) -> bool {
        self.hiding.is_empty()
    }
}

impl RepoSession {
    /// What the graph draws now.
    pub(super) fn showing(&self) -> Showing {
        self.rules.lock().now.clone()
    }

    /// Turns what `key` names the other way ([`Hiding::toggled`]), `listed`
    /// being everything its section has, and the screen follows off the
    /// caller's thread (`RepoSession::draw_shown`): what the rules now hide
    /// leaves at once — chips, and the rows only it held — with a walk behind
    /// filling the window from below, and what they show again comes with
    /// that walk, since it has no row to come back by. Before the tab has a
    /// worktree (still opening), the opening's own walk and read take the
    /// rules as they find them.
    ///
    /// What a click showed goes where `key` is over it, whichever way that
    /// turned: the press says what is drawn of it from here on. A press on
    /// anything else leaves it — the history is still on it, and its row
    /// would go from under the reader.
    pub fn toggle_hiding<'a>(
        self: &Arc<Self>,
        key: &str,
        listed: impl IntoIterator<Item = &'a str>,
    ) {
        {
            let now = &mut self.rules.lock().now;
            now.hiding = Arc::new(now.hiding.toggled(key, listed));
            now.shown.take_if(|shown| covers(key, shown));
        }
        if self.workdir().is_some() {
            self.draw_shown_soon();
        }
    }

    /// The refs as a read that looked at `looked` lists them, for the rules
    /// to go by — as the two listings below, ahead of the event that says it
    /// and of the walk behind it, which is then the one walk there is.
    /// `renamed` is the local branches it found renamed outside, by short
    /// name: hidden, they stay so, as by [`RuleBook::renaming`].
    ///
    /// `far` is what the remotes have said they carry as tags, and
    /// `far_whole` whether every one of them has (`HeardTags::whole`): the
    /// tags a remote alone has are not in the first listing of a session, nor
    /// in any where nothing fetches, and the rules on them stand until then.
    /// What a click showed was listed as it was clicked, and goes by what the
    /// remotes have said so far.
    pub(super) fn refs_listed(
        &self,
        looked: u64,
        refs: &[RefEntry],
        renamed: &[(crate::Name, crate::Name)],
        (far, far_whole): (&RemoteTagIndex, bool),
    ) {
        // Most repositories hide nothing by name, and need no lookup.
        let here = LazyCell::new(|| -> HashSet<&str> {
            refs.iter().map(|entry| entry.name.as_str()).collect()
        });
        let mut rules = self.rules.lock();
        for (old, new) in renamed {
            let full = |short: &crate::Name| format!("{BRANCHES}{short}");
            rules.rename(looked, &full(old), &full(new));
        }
        for section in [BRANCHES, REMOTES] {
            rules.settle(looked, section, |key| here.contains(key));
        }
        let tag_listed = |key: &str| {
            here.contains(key) || key.strip_prefix(TAGS).is_some_and(|tag| far.carries(tag))
        };
        if far_whole {
            rules.settle(looked, TAGS, tag_listed);
        } else {
            rules.settle_shown(looked, TAGS, tag_listed);
        }
    }

    /// As [`Self::refs_listed`], for the stash entries.
    pub(super) fn stashes_listed(&self, looked: u64, stashes: &[StashEntry]) {
        self.rules.lock().settle(looked, STASHES, |key| {
            crate::hiding::stash_of(key).is_some_and(|oid| stashes.iter().any(|s| s.oid == oid))
        });
    }

    /// As [`Self::refs_listed`], for the worktrees — as git lists them, one
    /// whose removal is under way included (`session::removals`): git may
    /// still refuse it.
    pub(super) fn trees_listed(&self, looked: u64, worktrees: &[WorktreeEntry]) {
        self.rules.lock().settle(looked, WORKTREES, |key| {
            let path = key.strip_prefix(WORKTREES);
            worktrees
                .iter()
                .any(|tree| path == Some(same_path_key(&tree.path).as_str()))
        });
    }
}

/// What a walk starts from: `HEAD`, the three namespaces less what the
/// rules hide in them ([`Hiding::excludes`]), and the commits named by id.
pub(super) struct WalkStarts<'a> {
    pub(super) hiding: &'a Hiding,
    /// Whether the walk reads tags: a restart's first pass does not
    /// (`restart_log`).
    pub(super) tags: bool,
    /// The refs as they were last read ([`Self::named_in`]).
    pub(super) refs: Option<Arc<RefsSnapshot>>,
    pub(super) named: Vec<Oid>,
}

/// How many refs are weighed against how many patterns, at most, for git to
/// be handed the patterns: it tries every pattern on every ref of the option
/// they cut. One tag shown of a hidden TAGS leaves a pattern for each of the
/// others, the square of their number to try at every walk.
const WEIGHED: usize = 1_000_000;

impl WalkStarts<'_> {
    /// `cmd` reading the starts from its standard input: one shown again in
    /// a hidden folder leaves a key for each of the rest, which a command
    /// line does not hold on Windows (32,767 characters) past a few hundred.
    ///
    /// `--ignore-missing` ahead of them covers the ids: a stash or a worktree
    /// may be gone since the listing that named it, and a commit the record
    /// names since it was written.
    pub(super) fn onto(&self, cmd: GitCommand) -> GitCommand {
        cmd.args(["--ignore-missing", "--stdin"])
            .input(self.lines())
    }

    /// The commits of `section`'s drawn refs, to be named by id where its
    /// `patterns` are too many to hand git ([`WEIGHED`]); `None` where they
    /// are not, or no refs read has landed yet.
    fn named_in(&self, section: &str, patterns: usize) -> Option<Vec<Oid>> {
        let refs = self.refs.as_deref()?;
        let held = refs.held_in(section).count();
        (held.saturating_mul(patterns) > WEIGHED).then(|| {
            refs.held_in(section)
                .filter(|(full, _)| !self.hiding.hides(full))
                .map(|(_, oid)| oid)
                .collect()
        })
    }

    /// The starts, one a line. `HEAD` stands whatever the rules say: where
    /// the reader is, is drawn (`crate::hiding`). A section hidden whole is
    /// not asked for at all; the excludes stand right before the option they
    /// cut, which spends them (git-log(1) `--exclude`).
    pub(super) fn lines(&self) -> String {
        let mut out = String::from("HEAD\n");
        let mut named = self.named.clone();
        for (section, option) in [
            (BRANCHES, "--branches"),
            (REMOTES, "--remotes"),
            (TAGS, "--tags"),
        ] {
            if self.hiding.hides(section) || (section == TAGS && !self.tags) {
                continue;
            }
            let patterns = self.hiding.excludes(section);
            if let Some(drawn) = self.named_in(section, patterns.len()) {
                named.extend(drawn);
                continue;
            }
            for pattern in patterns {
                out.push_str(&format!("--exclude={pattern}\n"));
            }
            out.push_str(option);
            out.push('\n');
        }
        for oid in &named {
            out.push_str(&oid.to_hex());
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(keys: &[&str], tags: bool) -> Vec<String> {
        let hiding = Hiding::from_keys(keys.iter().copied());
        let starts = WalkStarts {
            hiding: &hiding,
            tags,
            refs: None,
            named: Vec::new(),
        };
        starts.lines().lines().map(str::to_string).collect()
    }

    /// Each namespace's excludes stand right before its own option: git
    /// spends them on the next one (git-log(1) `--exclude`).
    #[test]
    fn each_namespace_is_cut_by_its_own_rules() {
        let keys = [
            "refs/heads/feature/",
            "refs/remotes/origin/dependabot/",
            "refs/tags/v1",
        ];
        let branches = ["HEAD", "--exclude=feature/*", "--branches"];
        let remotes = [
            "--exclude=origin/dependabot/*",
            "--exclude=*/HEAD",
            "--remotes",
        ];
        assert_eq!(
            lines(&keys, true),
            [&branches[..], &remotes, &["--exclude=v1", "--tags"]].concat()
        );
        assert_eq!(lines(&keys, false), [&branches[..], &remotes].concat());
    }

    #[test]
    fn a_section_hidden_whole_is_not_asked_for() {
        assert_eq!(
            lines(&[], true),
            ["HEAD", "--branches", "--remotes", "--tags"]
        );
        assert_eq!(lines(&[BRANCHES, TAGS], true), ["HEAD", "--remotes"]);
        assert_eq!(lines(&[BRANCHES, REMOTES, TAGS], true), ["HEAD"]);
    }

    /// A pattern for each of more tags than git is let weigh is not handed to
    /// it: the one drawn is named by its commit, and so is none of a section
    /// nothing is drawn of.
    #[test]
    fn a_namespace_cut_to_pieces_is_named_by_what_is_drawn() {
        let tag = |n: u32, here: bool| TagItem {
            short: crate::Name::from(format!("v{n:04}")),
            oid: Oid::from_hex_str(&format!("{n:040}")).expect("an id"),
            annotated: false,
            created_unix: 0,
            has_remote: !here,
            here,
        };
        let many = 1_200;
        let refs = RefsSnapshot {
            tags: (0..many).map(|n| tag(n, true)).collect(),
            ..RefsSnapshot::default()
        };
        let keys: Vec<String> = (1..many).map(|n| format!("refs/tags/v{n:04}")).collect();
        let lines = |hidden: usize, refs: Option<Arc<RefsSnapshot>>| -> Vec<String> {
            let hiding = Hiding::from_keys(keys.iter().take(hidden).map(String::as_str));
            let starts = WalkStarts {
                hiding: &hiding,
                tags: true,
                refs,
                named: Vec::new(),
            };
            starts.lines().lines().map(str::to_string).collect()
        };
        let refs = Arc::new(refs);
        assert_eq!(
            lines(keys.len(), Some(Arc::clone(&refs))),
            ["HEAD", "--branches", "--remotes", &"0".repeat(40)]
        );
        assert_eq!(lines(3, Some(refs)).len(), 3 + 4, "a few are handed over");
        assert_eq!(lines(keys.len(), None).len(), keys.len() + 4);
    }

    /// A listing that looked before a rename and lands after it has the thing
    /// under its old name alone: the rule on the new one stays through it.
    #[test]
    fn a_listing_from_before_a_rename_lets_go_of_nothing() {
        let mut rules = Rules {
            now: Showing {
                hiding: Arc::new(Hiding::from_keys(["refs/heads/gone", "refs/heads/old"])),
                shown: Some("refs/heads/old".into()),
            },
            ..Rules::default()
        };
        rules.rename(5, "refs/heads/old", "refs/heads/new");
        rules.settle(4, BRANCHES, |key| key == "refs/heads/old");
        assert!(rules.now.hiding.hides("refs/heads/new"));
        assert_eq!(rules.now.shown.as_deref(), Some("refs/heads/new"));
        rules.settle(5, BRANCHES, |key| key == "refs/heads/new");
        assert_eq!(*rules.now.hiding, Hiding::from_keys(["refs/heads/new"]));
        assert_eq!(rules.now.shown.as_deref(), Some("refs/heads/new"));
    }

    /// One that looks while git is at the rename may have the thing by
    /// neither name: what is on it stands however late that listing lands —
    /// behind the end of one that came to nothing, too.
    #[tokio::test]
    async fn a_listing_from_inside_a_rename_keeps_what_is_on_it() {
        let hidden = ["refs/heads/gone", "refs/heads/old"];
        let book = RuleBook::new(Arc::new(Hiding::from_keys(hidden)));
        book.lock().now.shown = Some("refs/heads/old".into());
        let listed = |looked: u64, name: &str| {
            let mut rules = book.lock();
            rules.settle(looked, BRANCHES, |key| key == name);
            let shown = rules.now.shown.as_deref().map(str::to_string);
            (Arc::clone(&rules.now.hiding), shown)
        };
        let on = |name: &str| {
            let rules = Arc::new(Hiding::from_keys([name]));
            (rules, Some(name.to_string()))
        };
        let looked = std::cell::Cell::new(0);

        let refused = async {
            looked.set(Standing::stamp());
            assert_eq!(
                listed(looked.get(), "refs/heads/main"),
                on("refs/heads/old")
            );
            let message = String::new();
            Err(GitError::Rejected { message })
        };
        let refused = book.renaming("refs/heads/old".into(), refused).await;
        assert!(refused.is_err());
        assert_eq!(
            listed(looked.get(), "refs/heads/main"),
            on("refs/heads/old")
        );

        let renamed = async { Ok("refs/heads/new".to_string()) };
        let renamed = book.renaming("refs/heads/old".into(), renamed).await;
        renamed.expect("git renamed it");
        let after = Standing::stamp();
        assert_eq!(listed(after, "refs/heads/new"), on("refs/heads/new"));
        assert_eq!(listed(after, "refs/heads/main"), (Arc::default(), None));
    }

    /// The one a click put on the graph is drawn, and nothing beside it.
    #[test]
    fn what_a_click_shows_is_drawn_past_the_rules() {
        let showing = Showing {
            hiding: Arc::new(Hiding::from_keys([TAGS, "stashes/"])),
            shown: Some("refs/tags/v1".into()),
        };
        assert!(showing.draws("refs/tags/v1") && showing.draws("refs/heads/v1"));
        assert!(!showing.draws("refs/tags/v2"));
        let oid = Oid::from_hex_str(&"1".repeat(40)).expect("an id");
        assert!(!showing.draws_stash(&oid) && showing.draws_worktree("c:/a"));
    }
}
