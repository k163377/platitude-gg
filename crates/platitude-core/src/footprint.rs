//! What a write may change and what a press relies on, in one vocabulary,
//! so the screen holds back only the presses a write out can make wrong.
//!
//! A write declares its [`Footprint`] when it is asked for; a menu row or a
//! door declares its [`Reliance`] from the facts it is decided on. A press
//! waits while any write out of the tab [`Footprint::meets`] its reliance;
//! anything else stays pressable and queues behind (the session serves its
//! writes one at a time, `session::write`).
//!
//! **A footprint is built from the press's own arguments, never from what
//! the repository looked like when it was asked**: writes queued ahead can
//! change that before this one runs (a branch set to track the remote
//! branch a delete queued behind it then untracks). What a write changes
//! through a relation — the branches tracking a remote branch, the branch
//! HEAD stands on — is named by the relation's anchor ([`Scope::Tracking`],
//! [`Scope::Head`]), and a reliance names the anchor of every relation it
//! reads at the moment it is built. The constructors here take
//! names, never a snapshot, so a footprint cannot read one.
//!
//! **Unknown is everything** ([`Footprint::everything`]): a write nobody
//! described holds every press back — the safe side.
//!
//! **A footprint names what git's own command changes, not what a hook it
//! runs may**: a hook can touch anything — a commit's, a checkout's, a
//! push's —, and counted in, every write that runs one would be
//! everything, holding back the presses a footprint is there to let
//! through. What a hook changed besides stands as a change made outside
//! does, a terminal's: the read behind the write shows it
//! (`session::write`).
//!
//! **A footprint is the worktree's it was asked in**: [`Scope::Tree`],
//! [`Scope::Head`] and [`Scope::Operation`] are that worktree's. Another
//! worktree of the repository reads it through [`Footprint::elsewhere`].

use crate::remote::TrackingRef;

/// One thing a write can change and a press can read.
///
/// **One or every**: a kind of name has a scope for one name and one for
/// every name (`BranchTip` / `Branches`, `Tracking` / `AllTracking`, `Tag` /
/// `Tags`, `StashEntry` / `Stash`), which meet each other; the remotes'
/// tags, one or every on each of two sides (the remote, the tag), are one
/// scope with both sides optional ([`Scope::FarTags`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Scope {
    /// The index, the worktree's files and the unmerged paths among them.
    Tree,
    /// Where HEAD stands: which branch, or which commit detached, and where
    /// the branch it stands on when the write runs is. **Every write that
    /// moves HEAD or the branch it stands on names it**, so a row reading
    /// only where HEAD is relies on this and not on [`Self::Tree`] (a stage
    /// leaves it be). Such a write may start or end an operation too, so it
    /// meets a reliance on [`Self::Operation`]. The anchor for writes that move whatever branch is out
    /// (a commit, a pull), which cannot name it at the ask. Both sides of the
    /// relation are read through: a reliance on a branch that is HEAD's
    /// names this too ([`Reliance::branch`]), and a reliance on HEAD names
    /// the branch it stands on ([`Reliance::head`]), so a write naming that
    /// branch's tip by name meets it. Which branch's settings are HEAD's
    /// goes with it: a reliance on what HEAD's branch is set to names this
    /// beside that branch's [`Self::BranchConfig`] ([`Reliance::head_config`]),
    /// so a switch, a branch made and switched to and a rename of HEAD's hold
    /// it, and a write setting the branch's upstream by its name does.
    Head,
    /// Which branch the worktree has out: HEAD put on another one — a
    /// switch, a branch made and switched to —, where a commit or a reset
    /// moves the one it is on. Every write that may do it names it beside
    /// [`Self::Head`], which is what the worktree it runs in reads: this is
    /// for another worktree, which reads it as the worktrees
    /// ([`Footprint::elsewhere`]).
    BranchOut,
    /// The operation stopped in the worktree: a merge's `MERGE_HEAD`, a
    /// pick's or a revert's, the sequencer's and a rebase's state, a
    /// bisect's — whether one stands, and which. The branch a stopped rebase
    /// or bisect keeps is read through HEAD, as the branch the tab moves
    /// (`menu::Reading::tie`, [`Reliance::head`]). Ended
    /// by more than what moves HEAD: `git reset` with no paths and `git
    /// stash push` take a merge's away (measured), and name this alone —
    /// a row reading only where HEAD is goes on under them. A reliance
    /// reading whether an operation stands names this; a write naming
    /// [`Self::Head`] meets it, as it may start or end one. One that has an
    /// operation standing as it runs — a pull, by its merge or its rebase —
    /// names this beside it ([`Footprint::names_operation`]).
    Operation,
    /// `refs/heads/<name>`: where the branch stands.
    BranchTip(String),
    /// The branch's `branch.<name>.*` configuration: its upstream, where it
    /// pushes.
    BranchConfig(String),
    /// Every local branch's tip: what reads which branches hold a commit
    /// (whether a drop takes the only copy of a tip). HEAD's is one of them.
    Branches,
    /// One remote-tracking ref, by the name the listing gives its row
    /// ([`TrackingRef`]). Also the anchor for every branch tracking it — a
    /// delete untracks them as it runs.
    Tracking(TrackingRef),
    /// Every remote-tracking ref (a fetch, a push whose press saw no
    /// destination).
    AllTracking,
    /// Whether a commit is on a remote already, as the remote-tracking refs
    /// say (the `already pushed` warnings) — read only for a warning that
    /// may be missing. Every write that may add to those refs names it: a
    /// fetch by [`Self::AllTracking`], a push beside the ref it lands on. A
    /// delete of one ([`Self::Tracking`] alone) only takes away, which can
    /// leave a warning standing a moment too long and never one missing, so
    /// it does not meet this. A reader that is wrong the other way (whether
    /// anything still holds a commit) relies on the refs themselves.
    Published,
    /// `refs/tags/<name>` here.
    Tag(String),
    /// Every tag here (a fetch brings new ones).
    Tags,
    /// What this repository last heard the remotes carry as tags: one tag
    /// on one remote, or — `None` on a side — every remote, every tag. A
    /// write names the tags it sends or deletes, on the remote it reaches;
    /// a tag's row reads the tag on every remote (who carries it). The read
    /// behind such a write takes that remote's whole listing again
    /// (`RepoSession::read_remote_tags`), so another tag's reading may move
    /// with it — as any change made outside does: a row on that tag follows
    /// the read, and a press on what moved is refused rather than sent (a
    /// delete or an overwrite is leased to what the row showed; git turns
    /// down a plain push over a tag the remote holds otherwise).
    FarTags {
        remote: Option<String>,
        tag: Option<String>,
    },
    /// The stash list whole: what is on it and in which order — a push
    /// puts an entry on top, a carry goes through it, and what reads whether
    /// anything still holds a commit reads every entry.
    Stash,
    /// One stash entry, by its commit: what a pop, a drop or a rename takes
    /// off the list, and what a row on that entry relies on. Its place in
    /// the list does not count — every write acts on its entry by the
    /// commit as it runs (`stash` module doc), so a press on one entry goes
    /// on while another is taken away.
    StashEntry(crate::Oid),
    /// The worktrees: the list, which branch each holds, where a new one
    /// would go, and what stands in each ([`Self::WorktreeState`]).
    Worktrees,
    /// What stands in a worktree of the list — the commit its branch is on,
    /// whether changes are there —, as a write running out there moves it:
    /// [`Footprint::elsewhere`] alone names it. A part of
    /// [`Self::Worktrees`], so what reads the worktrees waits for it; a
    /// press that only goes to one does not
    /// ([`Reliance::going_to_worktree`]).
    WorktreeState,
    /// The remotes' configuration: names, URLs, the marks that say where a
    /// push goes.
    Remotes,
    /// The merge tool the configuration names.
    ToolConfig,
}

impl Scope {
    /// Every tag on every remote.
    #[must_use]
    pub fn all_far_tags() -> Self {
        Self::FarTags {
            remote: None,
            tag: None,
        }
    }

    /// The tag `tag` on the remote `remote`.
    #[must_use]
    pub fn far_tag(remote: &str, tag: &str) -> Self {
        Self::FarTags {
            remote: Some(remote.to_string()),
            tag: Some(tag.to_string()),
        }
    }

    /// Every tag on the remote `remote`.
    #[must_use]
    pub fn far_tags_on(remote: &str) -> Self {
        Self::FarTags {
            remote: Some(remote.to_string()),
            tag: None,
        }
    }

    /// The tag `tag` on whichever remote carries it.
    #[must_use]
    pub fn far_tag_anywhere(tag: &str) -> Self {
        Self::FarTags {
            remote: None,
            tag: Some(tag.to_string()),
        }
    }

    /// Whether a write changing `self` can change what reads `other`.
    /// Symmetric — either side may be the broad one — but for HEAD over the
    /// operation: a write moving HEAD may start or end one, while one ending
    /// an operation alone moves nothing of where HEAD is.
    fn meets(&self, other: &Scope) -> bool {
        use Scope::{
            AllTracking, BranchConfig, BranchOut, BranchTip, Branches, FarTags, Head, Operation,
            Published, Remotes, Stash, StashEntry, Tag, Tags, ToolConfig, Tracking, Tree,
            WorktreeState, Worktrees,
        };
        /// Two sides of a name agree where either is every one.
        fn agree(a: Option<&String>, b: Option<&String>) -> bool {
            a.is_none() || b.is_none() || a == b
        }
        match (self, other) {
            (AllTracking, Tracking(_) | AllTracking | Published)
            | (Tracking(_) | Published, AllTracking) => true,
            (Branches, BranchTip(_) | Head | Branches) | (BranchTip(_) | Head, Branches) => true,
            (Head, Operation) => true,
            (Tags, Tag(_) | Tags) | (Tag(_), Tags) => true,
            (Stash, StashEntry(_) | Stash) | (StashEntry(_), Stash) => true,
            (Worktrees, WorktreeState | Worktrees) | (WorktreeState, Worktrees) => true,
            (FarTags { remote: a, tag: x }, FarTags { remote: b, tag: y }) => {
                agree(a.as_ref(), b.as_ref()) && agree(x.as_ref(), y.as_ref())
            }
            // The rest meets only itself. Every scope is named, not left to a
            // wildcard, so a new one stops the build here — where its
            // relations to the others are weighed. Added to this arm, it
            // says it meets only itself.
            (
                Tree
                | Head
                | BranchOut
                | Operation
                | BranchTip(_)
                | BranchConfig(_)
                | Branches
                | Tracking(_)
                | AllTracking
                | Published
                | Tag(_)
                | Tags
                | FarTags { .. }
                | Stash
                | StashEntry(_)
                | Worktrees
                | WorktreeState
                | Remotes
                | ToolConfig,
                _,
            ) => self == other,
        }
    }

    /// The scope as one word for the bridge: `tree`, `head`, `branch-out`,
    /// `operation`, `branch:<name>`, `branch-config:<name>`, `branches`,
    /// `tracking:<ref>`, `tracking`, `published`, `tag:<name>`, `tags`,
    /// `far-tags:<remote>:<tag>` (either side empty for every one), `stash`,
    /// `stash-entry:<commit>`, `worktrees`, `worktree-state`, `remotes`,
    /// `tool`. A name never holds `:` (git refuses one in a ref, and a
    /// remote's name goes into one), so the first `:` splits — a branch or a
    /// ref may hold `/`.
    #[must_use]
    pub fn word(&self) -> String {
        match self {
            Self::Tree => "tree".to_string(),
            Self::Head => "head".to_string(),
            Self::BranchOut => "branch-out".to_string(),
            Self::Operation => "operation".to_string(),
            Self::BranchTip(name) => format!("branch:{name}"),
            Self::BranchConfig(name) => format!("branch-config:{name}"),
            Self::Branches => "branches".to_string(),
            Self::Tracking(name) => format!("tracking:{}", name.as_str()),
            Self::AllTracking => "tracking".to_string(),
            Self::Published => "published".to_string(),
            Self::Tag(name) => format!("tag:{name}"),
            Self::Tags => "tags".to_string(),
            Self::FarTags { remote, tag } => format!(
                "far-tags:{}:{}",
                remote.as_deref().unwrap_or_default(),
                tag.as_deref().unwrap_or_default()
            ),
            Self::Stash => "stash".to_string(),
            Self::StashEntry(oid) => format!("stash-entry:{}", oid.to_hex()),
            Self::Worktrees => "worktrees".to_string(),
            Self::WorktreeState => "worktree-state".to_string(),
            Self::Remotes => "remotes".to_string(),
            Self::ToolConfig => "tool".to_string(),
        }
    }

    /// [`Self::word`] read back; `None` for a word no scope spells.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        let (head, name) = match word.split_once(':') {
            Some((head, name)) => (head, Some(name.to_string())),
            None => (word, None),
        };
        Some(match (head, name) {
            ("tree", None) => Self::Tree,
            ("head", None) => Self::Head,
            ("branch-out", None) => Self::BranchOut,
            ("operation", None) => Self::Operation,
            ("branch", Some(name)) => Self::BranchTip(name),
            ("branch-config", Some(name)) => Self::BranchConfig(name),
            ("branches", None) => Self::Branches,
            ("tracking", Some(name)) => Self::Tracking(TrackingRef::from_full(&name)?),
            ("tracking", None) => Self::AllTracking,
            ("published", None) => Self::Published,
            ("tag", Some(name)) => Self::Tag(name),
            ("tags", None) => Self::Tags,
            ("far-tags", Some(sides)) => {
                let (remote, tag) = sides.split_once(':')?;
                let side = |name: &str| (!name.is_empty()).then(|| name.to_string());
                Self::FarTags {
                    remote: side(remote),
                    tag: side(tag),
                }
            }
            ("stash", None) => Self::Stash,
            ("stash-entry", Some(hex)) => {
                Self::StashEntry(crate::Oid::from_hex(hex.as_bytes()).ok()?)
            }
            ("worktrees", None) => Self::Worktrees,
            ("worktree-state", None) => Self::WorktreeState,
            ("remotes", None) => Self::Remotes,
            ("tool", None) => Self::ToolConfig,
            _ => return None,
        })
    }
}

/// Where HEAD stands in the worktree a write was asked in, as it runs —
/// for another worktree of the repository to read the write's footprint by
/// ([`Footprint::elsewhere`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadThere<'a> {
    /// On this branch.
    On(&'a str),
    /// On no branch.
    Detached,
    /// Not known: not read yet, or a write ahead of this one may move it.
    Unknown,
}

/// The word [`Footprint::words`] spells "everything" with.
const EVERYTHING: &str = "everything";

/// What one write may change — or, as a union, what every write out may.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Footprint {
    scopes: Vec<Scope>,
    everything: bool,
}

impl Footprint {
    /// A write that changes only these.
    #[must_use]
    pub fn of(scopes: impl IntoIterator<Item = Scope>) -> Self {
        let mut footprint = Self::default();
        for scope in scopes {
            footprint.add(scope);
        }
        footprint
    }

    /// A write whose reach is not described: it meets every reliance.
    #[must_use]
    pub fn everything() -> Self {
        Self {
            scopes: Vec::new(),
            everything: true,
        }
    }

    /// Nothing out: meets nothing.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    fn add(&mut self, scope: Scope) {
        if !self.scopes.contains(&scope) {
            self.scopes.push(scope);
        }
    }

    /// This footprint with `scope` added.
    #[must_use]
    pub fn with(mut self, scope: Scope) -> Self {
        self.add(scope);
        self
    }

    /// The union of two writes' footprints.
    #[must_use]
    pub fn union(mut self, other: &Footprint) -> Self {
        self.everything |= other.everything;
        for scope in &other.scopes {
            self.add(scope.clone());
        }
        self
    }

    #[must_use]
    pub fn is_everything(&self) -> bool {
        self.everything
    }

    /// Whether the operation its worktree is read with may be the doing of a
    /// write of this footprint still running there, and not one stopped: a
    /// replay, a merge or a pick ([`Self::everything`]), or a write naming
    /// the operation ([`Scope::Operation`]). Not one that only moves HEAD: a
    /// commit has none standing but the one it was made in.
    #[must_use]
    pub fn names_operation(&self) -> bool {
        self.everything || self.scopes.contains(&Scope::Operation)
    }

    /// Whether a write of this footprint may move where HEAD stands or the
    /// branch it stands on ([`Scope::Head`]): from it on, another worktree
    /// knows HEAD in the one it was asked in no more ([`HeadThere::Unknown`]).
    #[must_use]
    pub fn may_move_head(&self) -> bool {
        self.meets(&Reliance::nothing().on(Scope::Head))
    }

    /// This footprint as another worktree of the repository reads it, HEAD
    /// in the worktree it was asked in standing as `there`. That worktree's
    /// files and index ([`Scope::Tree`]), its operation
    /// ([`Scope::Operation`]) and where its HEAD stands are not this one's;
    /// what goes through its HEAD ([`Scope::Head`]) is named by the branch
    /// HEAD stands on there — the branch's tip, and what stands in that
    /// worktree ([`Scope::WorktreeState`]). Which branch's settings are
    /// that HEAD's changes no branch's settings, so nothing of them is
    /// shared. On no branch, they reach nothing shared; where the branch is
    /// not known, every branch's tip — the safe side. HEAD put on another
    /// branch ([`Scope::BranchOut`]) is which branch that worktree holds
    /// ([`Scope::Worktrees`]), wherever HEAD was.
    ///
    /// A footprint of everything stays everything: a write that may change
    /// anything (a replay, which may move other branches with it —
    /// `--update-refs`) holds every write of the
    /// worktree stood in until git answers it (user decision — ask before
    /// changing: after a worktree move, the writes that could go inconsistent
    /// with one still running in the worktree left wait for it).
    #[must_use]
    pub fn elsewhere(&self, there: HeadThere<'_>) -> Self {
        if self.everything {
            return Self::everything();
        }
        let mut seen = Self::none();
        for scope in &self.scopes {
            match (scope, there) {
                (Scope::Tree | Scope::Operation, _) | (Scope::Head, HeadThere::Detached) => {}
                (Scope::Head, HeadThere::On(branch)) => {
                    seen.add(Scope::BranchTip(branch.to_string()));
                    seen.add(Scope::WorktreeState);
                }
                (Scope::Head, HeadThere::Unknown) => {
                    seen.add(Scope::Branches);
                    seen.add(Scope::WorktreeState);
                }
                (Scope::BranchOut, _) => seen.add(Scope::Worktrees),
                // What every worktree of the repository shares. Every scope is
                // named, so a new one stops the build here until it is
                // placed.
                (
                    Scope::BranchTip(_)
                    | Scope::BranchConfig(_)
                    | Scope::Branches
                    | Scope::Tracking(_)
                    | Scope::AllTracking
                    | Scope::Published
                    | Scope::Tag(_)
                    | Scope::Tags
                    | Scope::FarTags { .. }
                    | Scope::Stash
                    | Scope::StashEntry(_)
                    | Scope::Worktrees
                    | Scope::WorktreeState
                    | Scope::Remotes
                    | Scope::ToolConfig,
                    _,
                ) => seen.add(scope.clone()),
            }
        }
        seen
    }

    #[must_use]
    pub fn is_none(&self) -> bool {
        !self.everything && self.scopes.is_empty()
    }

    /// Whether a write of this footprint can change what `reliance` reads.
    /// A reliance on nothing (a row that only reads the screen) meets
    /// nothing, everything included; one on everything meets every write.
    #[must_use]
    pub fn meets(&self, reliance: &Reliance) -> bool {
        if reliance.everything {
            return !self.is_none();
        }
        if reliance.is_nothing() {
            return false;
        }
        self.everything
            || self.scopes.iter().any(|own| {
                reliance.held.contains(own) || reliance.scopes.iter().any(|read| own.meets(read))
            })
    }

    /// The footprint as words for the bridge ([`Scope::word`], and
    /// `everything` alone for [`Self::everything`]).
    #[must_use]
    pub fn words(&self) -> Vec<String> {
        if self.everything {
            return vec![EVERYTHING.to_string()];
        }
        self.scopes.iter().map(Scope::word).collect()
    }

    /// [`Self::words`] read back. A word no scope spells reads as
    /// everything: a footprint misread holds every press back rather than
    /// letting one through.
    #[must_use]
    pub fn from_words<S: AsRef<str>>(words: &[S]) -> Self {
        let mut footprint = Self::default();
        for word in words {
            let word = word.as_ref();
            if word == EVERYTHING {
                return Self::everything();
            }
            match Scope::from_word(word) {
                Some(scope) => footprint.add(scope),
                None => return Self::everything(),
            }
        }
        footprint
    }
}

/// What a press and the facts it was decided on read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reliance {
    scopes: Vec<Scope>,
    /// What the press names by the value its row showed ([`Self::holding`]).
    held: Vec<Scope>,
    everything: bool,
}

impl Reliance {
    /// Relies on nothing a write can change (a row that only reads the
    /// screen).
    #[must_use]
    pub fn nothing() -> Self {
        Self::default()
    }

    /// Relies on whatever any write changes: a press whose reach is not
    /// described waits for every write — the safe side, as an unknown
    /// write's [`Footprint::everything`].
    #[must_use]
    pub fn everything() -> Self {
        Self {
            scopes: Vec::new(),
            held: Vec::new(),
            everything: true,
        }
    }

    /// What reads the tree or where HEAD stands, wherever HEAD is: what
    /// waits for a write that may move either (the Commit button, the
    /// diff's marks).
    #[must_use]
    pub fn tree_and_head() -> Self {
        Self::nothing().on(Scope::Tree).on(Scope::Head)
    }

    /// What a press going to another worktree reads — the one that has a
    /// branch out, or the one its row names: which that is, and where. It
    /// goes by the path the screen showed and writes nothing here
    /// ([`Self::holding`]), so it waits for a write that names the
    /// worktrees — one added, moved or taken away, a branch renamed, another
    /// branch taken out over there — and for none that moves only what
    /// stands in one ([`Scope::WorktreeState`]).
    #[must_use]
    pub fn going_to_worktree() -> Self {
        Self::nothing().holding(Scope::Worktrees)
    }

    /// What says which remotes carry the tag `name`, and on which commit:
    /// moved by a push or a delete of the tag over there, and by what brings
    /// the remotes' word of every tag (a fetch, a remote's URL set).
    #[must_use]
    pub fn tag_over_there(name: &str) -> Self {
        Self::nothing().on(Scope::far_tag_anywhere(name))
    }

    /// This reliance with `scope` added.
    #[must_use]
    pub fn on(mut self, scope: Scope) -> Self {
        if !self.scopes.contains(&scope) {
            self.scopes.push(scope);
        }
        self
    }

    /// This reliance with `scope` named by the value the press's row showed
    /// — a tag by the commit it stood on, a worktree by its path —, where the
    /// row's decision reads nothing else of it and the press holds to that
    /// value as it runs: refused, nothing touched, where it has moved or gone
    /// (`session::writes::held`; a folder the tab cannot stand in). So the
    /// press waits only for a write that names the same thing — one known to
    /// change it (the name's delete, its rename) —, and one that may reach it
    /// among others (a fetch over every tag) is weighed as the press runs.
    #[must_use]
    pub fn holding(mut self, scope: Scope) -> Self {
        if !self.held.contains(&scope) {
            self.held.push(scope);
        }
        self
    }

    /// This reliance on where the branch `name` stands — and on where HEAD
    /// stands where it is HEAD's branch (`head`), since writes that move
    /// whatever branch is out name it only by the relation ([`Scope::Head`]).
    /// An empty name adds nothing.
    #[must_use]
    pub fn branch(self, name: &str, head: Option<&str>) -> Self {
        self.named(Scope::BranchTip, Scope::Head, name, head)
    }

    /// The same for what the branch `name` is set to — which upstream,
    /// where it pushes —, through [`Scope::Head`] where it is HEAD's: which
    /// branch's settings are HEAD's moves with HEAD. The setting alone: where
    /// that upstream stands — gone, ahead, behind — is its anchor's, which a
    /// reading of it names beside (`menu::UpstreamRead::relies`, the one
    /// place an upstream's anchor is named).
    #[must_use]
    pub fn branch_config(self, name: &str, head: Option<&str>) -> Self {
        self.named(Scope::BranchConfig, Scope::Head, name, head)
    }

    /// `name`'s scope (`of`), and HEAD's (`head_scope`) where `name` is the
    /// branch HEAD stands on (`head`); nothing for an empty name.
    fn named(
        self,
        of: fn(String) -> Scope,
        head_scope: Scope,
        name: &str,
        head: Option<&str>,
    ) -> Self {
        if name.is_empty() {
            return self;
        }
        let on = self.on(of(name.to_string()));
        if head == Some(name) {
            on.on(head_scope)
        } else {
            on
        }
    }

    /// This reliance on where HEAD stands — and on where the branch it
    /// stands on is (`branch`; empty while it stands on none), which a write
    /// may name by its name alone ([`Scope::Head`]).
    #[must_use]
    pub fn head(self, branch: &str) -> Self {
        self.on(Scope::Head).branch(branch, None)
    }

    /// The same for what the branch HEAD stands on is set to: where HEAD
    /// stands — a switch takes another branch's settings — and that branch's
    /// configuration by its name.
    #[must_use]
    pub fn head_config(self, branch: &str) -> Self {
        self.on(Scope::Head).branch_config(branch, None)
    }

    /// This reliance and `other` together.
    #[must_use]
    pub fn and(mut self, other: Reliance) -> Self {
        self.everything |= other.everything;
        for scope in other.scopes {
            self = self.on(scope);
        }
        for scope in other.held {
            self = self.holding(scope);
        }
        self
    }

    /// Relies on nothing a write can change ([`Self::nothing`]).
    #[must_use]
    pub fn is_nothing(&self) -> bool {
        !self.everything && self.scopes.is_empty() && self.held.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn branch(name: &str) -> Scope {
        Scope::BranchTip(name.to_string())
    }

    fn config(name: &str) -> Scope {
        Scope::BranchConfig(name.to_string())
    }

    fn tracking(name: &str) -> Scope {
        Scope::Tracking(TrackingRef::listed(name))
    }

    #[test]
    fn a_remote_branch_delete_holds_back_what_reads_that_branch_alone() {
        let delete = Footprint::of([tracking("origin/x")]);
        assert!(delete.meets(&Reliance::nothing().on(tracking("origin/x"))));
        assert!(!delete.meets(&Reliance::nothing().on(tracking("origin/y"))));
        assert!(!delete.meets(&Reliance::nothing().on(Scope::Tree).on(branch("main"))));
    }

    #[test]
    fn the_broad_scopes_meet_every_narrow_one_of_their_kind_either_way() {
        let fetch = Footprint::of([Scope::AllTracking, Scope::Tags, Scope::all_far_tags()]);
        for read in [
            tracking("origin/x"),
            Scope::Tag("v1".to_string()),
            Scope::far_tag("origin", "v1"),
            Scope::far_tag_anywhere("v1"),
        ] {
            assert!(
                fetch.meets(&Reliance::nothing().on(read.clone())),
                "{read:?}"
            );
            assert!(
                Footprint::of([read]).meets(
                    &Reliance::nothing()
                        .on(Scope::AllTracking)
                        .on(Scope::Tags)
                        .on(Scope::all_far_tags())
                )
            );
        }
        assert!(!fetch.meets(&Reliance::nothing().on(Scope::Tree)));
    }

    #[test]
    fn a_tag_delete_holds_back_only_that_tag() {
        let delete = Footprint::of([Scope::Tag("v1".to_string())]);
        assert!(delete.meets(&Reliance::nothing().on(Scope::Tag("v1".to_string()))));
        assert!(!delete.meets(&Reliance::nothing().on(Scope::Tag("v2".to_string()))));
        assert!(!delete.meets(&Reliance::nothing().on(Scope::far_tag("origin", "v1"))));
    }

    #[test]
    fn a_remote_tag_delete_holds_back_that_tag_wherever_it_is_read_alone() {
        let delete = Footprint::of([Scope::far_tag("origin", "v1")]);
        assert!(delete.meets(&Reliance::nothing().on(Scope::far_tag_anywhere("v1"))));
        assert!(delete.meets(&Reliance::nothing().on(Scope::far_tag("origin", "v1"))));
        assert!(!delete.meets(&Reliance::nothing().on(Scope::far_tag_anywhere("v2"))));
        assert!(!delete.meets(&Reliance::nothing().on(Scope::far_tag("upstream", "v1"))));
        assert!(!delete.meets(&Reliance::nothing().on(Scope::Tag("v1".to_string()))));
    }

    #[test]
    fn a_reliance_on_heads_branch_meets_a_write_that_names_head_alone() {
        let commit = Footprint::of([Scope::Tree, Scope::Head]);
        let on_head = Reliance::nothing().branch("main", Some("main"));
        let elsewhere = Reliance::nothing().branch("side", Some("main"));
        assert!(commit.meets(&on_head));
        assert!(!commit.meets(&elsewhere));
    }

    /// A write naming HEAD's branch by its name meets what reads HEAD, and
    /// only through that name: a fast-forward of it what reads where HEAD
    /// stands, `git branch -u` of it what reads what HEAD's branch is set
    /// to.
    #[test]
    fn a_reliance_on_head_meets_a_write_that_names_its_branch() {
        let fast_forward = Footprint::of([branch("main")]);
        assert!(fast_forward.meets(&Reliance::nothing().head("main")));
        assert!(!fast_forward.meets(&Reliance::nothing().head("side")));
        assert!(!fast_forward.meets(&Reliance::nothing().head("")));
        let set_upstream = Footprint::of([config("main")]);
        assert!(set_upstream.meets(&Reliance::nothing().head_config("main")));
        assert!(!set_upstream.meets(&Reliance::nothing().head_config("side")));
    }

    /// Where a branch stands and what it is set to are apart: the first
    /// push of HEAD's branch, which records its upstream, leaves what reads
    /// where HEAD stands be — a commit, a stage, a switch —, and a commit
    /// leaves what reads a branch's upstream by its name be. What reads
    /// HEAD's upstream reads where HEAD stands as well — a switch takes
    /// another branch's —, so a commit holds it.
    #[test]
    fn where_a_branch_stands_and_what_it_is_set_to_meet_apart() {
        let first_push = Footprint::of([config("main"), Scope::Published]);
        let commit = Footprint::of([Scope::Tree, Scope::Head]);
        let at_head = Reliance::nothing().head("main");
        let upstream = Reliance::nothing().branch_config("main", None);
        assert!(!first_push.meets(&at_head));
        assert!(first_push.meets(&upstream));
        assert!(first_push.meets(&Reliance::nothing().head_config("main")));
        assert!(commit.meets(&at_head));
        assert!(!commit.meets(&upstream));
        assert!(commit.meets(&Reliance::nothing().head_config("main")));
        assert!(
            Footprint::of([config("main")])
                .meets(&Reliance::nothing().branch_config("main", Some("main")))
        );
        assert!(
            !Footprint::of([config("main")])
                .meets(&Reliance::nothing().branch("main", Some("main")))
        );
    }

    /// Ending an operation moves nothing of where HEAD is, while moving HEAD
    /// may end one: the one way round the vocabulary is not symmetric.
    /// Neither reaches another worktree.
    #[test]
    fn an_operations_end_meets_what_reads_it_and_not_where_head_is() {
        let ends = Footprint::of([Scope::Tree, Scope::Operation]);
        let operation = Reliance::nothing().on(Scope::Operation);
        assert!(ends.meets(&operation));
        assert!(!ends.meets(&Reliance::nothing().head("main")));
        assert!(!ends.meets(&Reliance::nothing().on(Scope::Branches)));
        assert!(!ends.may_move_head());
        assert!(Footprint::of([Scope::Head]).meets(&operation));
        assert!(ends.elsewhere(HeadThere::On("main")).is_none());
        assert_eq!(
            Scope::from_word(&Scope::Operation.word()),
            Some(Scope::Operation)
        );
    }

    /// A stash entry is one of the list: a drop or a pop of one leaves a
    /// row on another be, and meets what reads the list whole; a push, which
    /// puts an entry on top, meets every row.
    #[test]
    fn a_stash_entry_meets_itself_and_the_list() {
        let entry = |byte: u8| {
            Scope::StashEntry(
                crate::Oid::from_hex(format!("{byte:02x}").repeat(20).as_bytes()).expect("hex"),
            )
        };
        let drop_one = Footprint::of([entry(1)]);
        assert!(drop_one.meets(&Reliance::nothing().on(entry(1))));
        assert!(!drop_one.meets(&Reliance::nothing().on(entry(2))));
        assert!(drop_one.meets(&Reliance::nothing().on(Scope::Stash)));
        assert!(Footprint::of([Scope::Stash]).meets(&Reliance::nothing().on(entry(2))));
        assert_eq!(Scope::from_word(&entry(1).word()), Some(entry(1)));
    }

    /// What a press names by the value its row showed waits for a write
    /// naming the same thing alone: the broad scope of its kind, which may
    /// reach it among others, leaves it be — and a write nobody described
    /// holds it as it holds every reliance. Read, the same scope waits for
    /// both.
    #[test]
    fn what_a_press_holds_to_waits_only_for_a_write_naming_it() {
        let v1 = || Scope::Tag("v1".to_string());
        let held = Reliance::nothing().holding(v1());
        assert!(!held.is_nothing());
        assert!(Footprint::of([v1()]).meets(&held));
        assert!(!Footprint::of([Scope::Tags]).meets(&held));
        assert!(!Footprint::of([Scope::Tag("v2".to_string())]).meets(&held));
        assert!(Footprint::everything().meets(&held));
        assert!(!Footprint::none().meets(&held));
        assert!(Footprint::of([Scope::Tags]).meets(&Reliance::nothing().on(v1())));

        let beside_a_read = Reliance::nothing().on(Scope::Tree).and(held);
        assert!(Footprint::of([Scope::Tree]).meets(&beside_a_read));
        assert!(Footprint::of([v1()]).meets(&beside_a_read));
        assert!(!Footprint::of([Scope::Tags]).meets(&beside_a_read));
    }

    /// Which branches hold a commit is read off all of them: any branch's
    /// write meets it, HEAD's by the relation; no other kind of ref does.
    #[test]
    fn a_reliance_on_every_branch_meets_any_branchs_write() {
        let every = Reliance::nothing().on(Scope::Branches);
        assert!(Footprint::of([branch("topic")]).meets(&every));
        assert!(Footprint::of([Scope::Head]).meets(&every));
        assert!(!Footprint::of([config("topic")]).meets(&every));
        assert!(!Footprint::of([tracking("origin/topic")]).meets(&every));
        assert!(!Footprint::of([Scope::Tag("v1".to_string())]).meets(&every));
    }

    /// A warning that a commit is on a remote waits for what may put one
    /// there — a fetch, a push — and not for a remote branch's delete, which
    /// only takes one away.
    #[test]
    fn a_published_warning_waits_for_what_may_add_to_the_remotes_alone() {
        let published = Reliance::nothing().on(Scope::Published);
        assert!(Footprint::of([Scope::AllTracking]).meets(&published));
        assert!(!Footprint::of([tracking("origin/x")]).meets(&published));
        assert!(
            !Footprint::of([Scope::Published]).meets(&Reliance::nothing().on(tracking("origin/x")))
        );
    }

    /// A reliance on everything waits for every write out, and for none
    /// while none is.
    #[test]
    fn a_reliance_on_everything_meets_any_write() {
        let every = Reliance::everything();
        assert!(Footprint::of([Scope::ToolConfig]).meets(&every));
        assert!(Footprint::everything().meets(&every));
        assert!(!Footprint::none().meets(&every));
        assert!(Footprint::of([Scope::Stash]).meets(&Reliance::nothing().and(every)));
    }

    #[test]
    fn everything_meets_every_reliance_but_one_on_nothing() {
        assert!(Footprint::everything().meets(&Reliance::nothing().on(Scope::ToolConfig)));
        assert!(!Footprint::everything().meets(&Reliance::nothing()));
        assert!(!Footprint::none().meets(&Reliance::nothing().on(Scope::Tree)));
    }

    #[test]
    fn words_go_across_and_back_and_a_misread_one_holds_everything() {
        let footprint = Footprint::of([
            Scope::Tree,
            Scope::Head,
            Scope::BranchOut,
            branch("feature/a"),
            config("feature/a"),
            Scope::Branches,
            tracking("origin/feature/a"),
            Scope::AllTracking,
            Scope::Published,
            Scope::Tag("v1".to_string()),
            Scope::Tags,
            Scope::far_tag("origin", "v1"),
            Scope::far_tag_anywhere("v1"),
            Scope::FarTags {
                remote: Some("origin".to_string()),
                tag: None,
            },
            Scope::all_far_tags(),
            Scope::Stash,
            Scope::Worktrees,
            Scope::WorktreeState,
            Scope::Remotes,
            Scope::ToolConfig,
        ]);
        assert_eq!(Footprint::from_words(&footprint.words()), footprint);
        assert_eq!(
            Footprint::from_words(&Footprint::everything().words()),
            Footprint::everything()
        );
        assert!(Footprint::from_words(&["no-such-scope"]).is_everything());
        assert!(Footprint::from_words(&["tracking:refs/heads/main"]).is_everything());
    }

    /// Another worktree reads a write's HEAD by the branch it stands on
    /// there, and none of that worktree's files: a commit there holds back
    /// what reads that branch here, not this worktree's tree or HEAD.
    #[test]
    fn another_worktree_reads_heads_relations_by_the_branch_there() {
        let commit = Footprint::of([Scope::Tree, Scope::Head]);
        let seen = commit.elsewhere(HeadThere::On("main"));
        assert_eq!(seen.words(), ["branch:main", "worktree-state"]);
        assert!(!seen.meets(&Reliance::nothing().on(Scope::Tree)));
        assert!(!seen.meets(&Reliance::nothing().head("side")));
        assert!(seen.meets(&Reliance::nothing().branch("main", Some("side"))));
        let first_push = Footprint::of([config("main"), Scope::Published, tracking("origin/main")]);
        assert_eq!(
            first_push.elsewhere(HeadThere::On("main")).words(),
            [
                "branch-config:main",
                "published",
                "tracking:refs/remotes/origin/main"
            ]
        );
    }

    /// What reads the worktrees waits for a write of another one's HEAD;
    /// a press that only goes to a worktree waits for the writes that may
    /// change which it is or where — another branch taken out there, from
    /// whatever HEAD stood on, a worktree written —, and for no commit. A
    /// switch here puts no other worktree on another branch.
    #[test]
    fn the_way_to_a_worktree_waits_for_what_may_change_which_it_is() {
        let commit = Footprint::of([Scope::Tree, Scope::Head]);
        let switch = commit.clone().with(Scope::BranchOut);
        let way = Reliance::going_to_worktree();
        let reads = Reliance::nothing().on(Scope::Worktrees);
        assert!(!commit.meets(&way) && !switch.meets(&way), "run here");
        for there in [HeadThere::On("main"), HeadThere::Unknown] {
            assert!(commit.elsewhere(there).meets(&reads), "{there:?}");
            assert!(!commit.elsewhere(there).meets(&way), "{there:?}");
        }
        for there in [
            HeadThere::On("main"),
            HeadThere::Unknown,
            HeadThere::Detached,
        ] {
            assert!(switch.elsewhere(there).meets(&way), "{there:?}");
        }
        assert!(Footprint::of([Scope::Worktrees]).meets(&way));
        assert!(Footprint::everything().meets(&way));
    }

    /// On no branch there, HEAD's relations reach nothing shared; with the
    /// branch not known, every branch's tip and what stands in that worktree
    /// — no branch's settings, which that HEAD changes none of.
    #[test]
    fn another_worktree_reads_an_unknown_head_on_the_safe_side() {
        let commit = Footprint::of([Scope::Tree, Scope::Head]);
        assert!(commit.elsewhere(HeadThere::Detached).is_none());
        assert!(commit.may_move_head());
        assert!(Footprint::everything().may_move_head());
        assert!(!Footprint::of([Scope::Tree, Scope::Stash]).may_move_head());
        let unknown = commit.elsewhere(HeadThere::Unknown);
        assert_eq!(unknown.words(), ["branches", "worktree-state"]);
        assert!(unknown.meets(&Reliance::nothing().branch("side", None)));
        assert!(
            Footprint::everything()
                .elsewhere(HeadThere::On("main"))
                .is_everything()
        );
        let shared = Footprint::of([Scope::Stash, Scope::Tag("v1".to_string()), branch("x")]);
        assert_eq!(shared.elsewhere(HeadThere::Unknown), shared);
    }

    #[test]
    fn a_union_carries_both_sides_and_everything_wins() {
        let a = Footprint::of([Scope::Tag("v1".to_string())]);
        let b = Footprint::of([tracking("origin/x")]);
        let both = a.clone().union(&b);
        assert!(both.meets(&Reliance::nothing().on(Scope::Tag("v1".to_string()))));
        assert!(both.meets(&Reliance::nothing().on(tracking("origin/x"))));
        assert!(a.union(&Footprint::everything()).is_everything());
    }
}
