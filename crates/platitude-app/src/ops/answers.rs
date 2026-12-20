//! The presses of one tab that wait for their own answer, by the id the
//! queue took each under: one table, so every kind is armed, answered and
//! let go of with the worktree by the same three steps ([`Answers::asked`],
//! [`Answers::answered`], [`Answers::stand_elsewhere`]) — but a branch's
//! push, whose answer is the branch's mark wherever the page stands.
//!
//! By id alone: one drain empties the whole queue and notifies once
//! (`RepoTab::write_answers`), so the fetch running behind a press can
//! answer in the same notify, and a remote branch's replace and delete
//! answer under the same label. A property every answer rewrites describes
//! whichever finished last, and the misses — an editor never emptied, a
//! card never closed, a refusal never reported — are all silent. The
//! answer a press is handed ([`Answered`]) rides with the write's answer on
//! the tab, the one list of the notify's answers; nothing here keeps it.
//!
//! **What a press is handed is what only it knows**: the page tells every
//! refusal and acts on every answer for what the write means, whoever
//! pressed it (`repo_tab::answer`), and a press adds what it asked — its
//! branch, its folder, its name box. Whether a second press of a [`Kind`]
//! takes the first's place (one out at a time or each its own) is one arm
//! of an exhaustive match on it ([`Kind::single`]): a kind added here does
//! not compile until it says it. What one kind's
//! answer carries beyond that is read off that kind alone, nothing for the
//! rest ([`Asked::carry`], [`Asked::follow`], [`Asked::popped`]); what an
//! answer leaves standing past the notify that carried it is a tree
//! press's landing ([`Answers::taken`]) and a plain delete's last word.
//!
//! What the page's doors and buttons wait on among the presses out is read
//! off the table too ([`Waits`]), each wait until its press's own answer.
//!
//! **A press the queue took nothing for changes nothing here**: what an
//! earlier press of the kind waits on is still out, and its answer is still
//! that press's. A name box alone is told: it now holds the name that went
//! nowhere, so no earlier press's answer is its own any more.

/// One press waiting for its own answer, with what it keeps until then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// The editor's commit, which may take every uncommitted change away,
    /// and the words it went out with: what its landing takes out of the
    /// boxes (`RepoTab.commitAnswer`), and what the page leaving before the
    /// answer files as them ([`Answers::commit_of`]).
    Commit {
        subject: String,
        body: String,
        amending: bool,
    },
    /// A stash push, which may as well.
    Stash,
    /// A branch's push — the toolbar's or a branch row's, the leased
    /// overwrite, the first push the question took — and the branch it
    /// sends: a refusal is remembered per branch (デザイン規約 §リモートへ送る).
    Push { branch: String },
    /// A plain `git branch --delete` of `name`, whose menu stays up for the
    /// answer (`BranchDeleteRow`).
    BranchDelete { name: String },
    /// A worktree added at `path`, which the tab goes and stands in.
    WorktreeAdd { path: String },
    /// A worktree moved from `from` to `to` from the name box `at`;
    /// `standing`, the tab stands in it and follows it
    /// (`TreeWrite::MoveWorktree`).
    WorktreeMove {
        from: String,
        to: String,
        standing: bool,
        at: NameBox,
    },
    /// A branch's, a tag's or a stash entry's rename from the name box
    /// `at`, and what its landing asks about over there.
    Rename { at: NameBox, carry: Carry },
    /// A plan's run (`RebasePlanModel.runPlan`): every door holds from the
    /// press to its answer (`RepoPage.doorsHeldWhy`) — `replaying` rises
    /// only when the queue starts the write, and may rise and fall inside
    /// one notify.
    PlanRun,
    /// A pop, and the name of the entry it brings back — read at the press,
    /// since by the answer the entry is off the list — for the commit box
    /// (`RepoPage.absorbPopLabel`). Every stash write answers under the same
    /// label: an `apply` pressed just before answers first.
    Pop { label: String },
    /// A restore off the discard log (`DiscardModel.restoreAt`), whose
    /// band's buttons wait for its answer: a second press would bring the
    /// same part back twice.
    Recover,
    /// A hunk's or a line's stage or discard off the diff on screen
    /// (`RepoPage.diffSettling`).
    Diff,
}

/// Which of the two name boxes a rename came from — the left menu's row
/// (`SidebarRowGestures`) or the graph's chip (`GraphPane`). Each box waits
/// on its own press and is told only its own answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameBox {
    Sidebar,
    Graph,
}

impl NameBox {
    /// The box a QML caller names by whether it is the graph's.
    #[must_use]
    pub fn of(graph: bool) -> Self {
        if graph { Self::Graph } else { Self::Sidebar }
    }
}

/// The press each name box waits on: the last one asked from it. A box is
/// one editor that moves from row to row, so a second rename typed into it
/// while the first is out takes the box over — the first still answers,
/// and what it carries over there is still asked, but the box is not told.
#[derive(Debug, Default)]
struct BoxClaims {
    sidebar: Option<u64>,
    graph: Option<u64>,
}

impl BoxClaims {
    fn of(&mut self, at: NameBox) -> &mut Option<u64> {
        match at {
            NameBox::Sidebar => &mut self.sidebar,
            NameBox::Graph => &mut self.graph,
        }
    }
}

/// What a rename's landing asks about over there (デザイン規約
/// §手元の改名の後のリモート), read before the rename: afterwards the rows
/// answer to the new name — but where a write ahead of it may change the
/// reading ([`Self::Unread`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Carry {
    /// Nothing over there to ask about.
    Nothing,
    /// The remote branch the renamed local one spoke for, `remote` as its
    /// row lists it (`origin/topic`), to take the name `to`.
    Branch { remote: String, to: String },
    /// The pair over there a renamed tag carries.
    Tag(TagPair),
    /// Renamed behind a write that may change what there is to ask about —
    /// the branch's first push, an upstream set, the remote branch's delete;
    /// the tag's push, a fetch —, so the press could not say. Read off the
    /// listing the rename leaves, once its own reads are in it
    /// (`RepoPage.absorbUnreadCarries`).
    Unread(Renamed),
}

/// A branch or a tag (`tag`) renamed here, by both its names: what
/// [`Carry::Unread`] is read by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renamed {
    pub tag: bool,
    pub from: String,
    pub to: String,
}

/// A renamed tag's copy over there (`RepoPage.renameTagRemote`): the remote
/// carrying it, the two names, and the commit the bar marks — taken before
/// the write.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagPair {
    pub remote: String,
    pub from: String,
    pub to: String,
    pub oid: String,
}

/// The press here a write's answer belongs to, as [`Answers::answered`]
/// hands it back with that answer: what was asked, and whether the name box
/// it came from still waited on it — no later press was typed into it
/// ([`BoxClaims`]); false for a press no box sent. The answer itself is the
/// write's, beside it (`repo_tab::WriteAnswer`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    pub asked: Asked,
    pub told: bool,
}

/// What the page's doors and buttons wait on among the presses out, each
/// until its own answer (`RepoTab.pressesOut`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Waits {
    /// A plan's run ([`Asked::PlanRun`]).
    pub plan_run: bool,
    /// A worktree's rename, whichever worktree it renames: the tab's own may
    /// be the one moving, its session standing down for it, so nothing else
    /// may be written meanwhile.
    pub worktree_move: bool,
    /// A diff part's stage or discard ([`Asked::Diff`]).
    pub diff: bool,
    /// A restore off the discard log ([`Asked::Recover`]).
    pub recover: bool,
}

/// What the page reads of its presses out (`RepoTab.pressesOut`): the
/// [`Waits`], and whether every door is held — a replay, a plan's run or a
/// worktree's rename out, which the tab answers (`RepoTab::doors_held`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PressesOut {
    pub waits: Waits,
    pub doors_held: bool,
}

/// The kind of an [`Asked`]: what the table keys a press's place on
/// ([`Kind::single`]), a tree press's landing on ([`Answers::taken`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Commit,
    Stash,
    Push,
    BranchDelete,
    WorktreeAdd,
    WorktreeMove,
    Rename,
    PlanRun,
    Pop,
    Recover,
    Diff,
}

impl Asked {
    #[must_use]
    pub fn kind(&self) -> Kind {
        match self {
            Self::Commit { .. } => Kind::Commit,
            Self::Stash => Kind::Stash,
            Self::Push { .. } => Kind::Push,
            Self::BranchDelete { .. } => Kind::BranchDelete,
            Self::WorktreeAdd { .. } => Kind::WorktreeAdd,
            Self::WorktreeMove { .. } => Kind::WorktreeMove,
            Self::Rename { .. } => Kind::Rename,
            Self::PlanRun => Kind::PlanRun,
            Self::Pop { .. } => Kind::Pop,
            Self::Recover => Kind::Recover,
            Self::Diff => Kind::Diff,
        }
    }

    /// What a rename's answer asks about over there: the carry it was
    /// asked with where it `landed`, nothing for a refusal or another kind.
    #[must_use]
    pub fn carry(&self, landed: bool) -> &Carry {
        static NOTHING: Carry = Carry::Nothing;
        match self {
            Self::Rename { carry, .. } if landed => carry,
            _ => &NOTHING,
        }
    }

    /// Where the tab stands after a worktree's rename where it stood in
    /// that worktree — the new folder where it `landed`, the old one
    /// refused —; `None` for a worktree it did not stand in, or another
    /// kind.
    #[must_use]
    pub fn follow(&self, landed: bool) -> Option<&str> {
        match self {
            Self::WorktreeMove {
                from,
                to,
                standing: true,
                ..
            } => Some(if landed { to } else { from }),
            _ => None,
        }
    }

    /// The name a pop that `landed` brings back for the commit box;
    /// `None` refused — the entry keeps it — or another kind.
    #[must_use]
    pub fn popped(&self, landed: bool) -> Option<&str> {
        match self {
            Self::Pop { label } if landed => Some(label),
            _ => None,
        }
    }

    /// The name box the press came from, for the kinds typed into one.
    #[must_use]
    pub(super) fn name_box(&self) -> Option<NameBox> {
        match self {
            Self::WorktreeMove { at, .. } | Self::Rename { at, .. } => Some(*at),
            Self::Commit { .. }
            | Self::Stash
            | Self::Push { .. }
            | Self::BranchDelete { .. }
            | Self::WorktreeAdd { .. }
            | Self::PlanRun
            | Self::Pop { .. }
            | Self::Recover
            | Self::Diff => None,
        }
    }
}

impl Kind {
    /// One out at a time: the press asked last is the one waited for, and
    /// an earlier one's answer is nobody's. A tree press's — the tree
    /// emptying next is the work of the press asked for last —, a
    /// worktree's, a plan's run, a pop's, a restore's. The pushes and the
    /// deletes hold back only what they meet, so several go out at once and
    /// each answers its own; a rename answers its own too, and its box is
    /// told where it still waits on it ([`BoxClaims`]); the diff's parts join
    /// one burst.
    fn single(self) -> bool {
        match self {
            Self::Commit
            | Self::Stash
            | Self::WorktreeAdd
            | Self::WorktreeMove
            | Self::PlanRun
            | Self::Pop
            | Self::Recover => true,
            Self::Push | Self::BranchDelete | Self::Rename | Self::Diff => false,
        }
    }
}

/// How git answered one write, as the drain reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub failed: bool,
    /// The refusal carries a report for the notice bar
    /// (デザイン規約 §答えの要らない報せ).
    pub reported: bool,
    /// The smallest report of HEAD the counts that can speak for what the
    /// write left stand beside (`WorktreeModel.statusSeq`).
    pub head_seq: u64,
}

/// A tree press landed and nothing has read the tree it left yet: the
/// first status that can speak for it settles it ([`Answers::taken`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Landing {
    kind: Kind,
    after: u64,
}

/// The presses waiting, and what their answers left standing ([module
/// docs](self)).
#[derive(Debug, Default)]
pub struct Answers {
    out: Vec<(u64, Asked)>,
    /// The tree presses that landed, until a status settles each.
    landings: Vec<Landing>,
    /// git's last word on a plain delete: the branch it took, or the one
    /// it turned down — at most one set, standing until the next plain
    /// delete is asked: the card reads it as an edge and may not have been
    /// drawn yet.
    delete_landed: String,
    delete_refused: String,
    boxes: BoxClaims,
}

impl Answers {
    /// `asked` went to the queue under `accepted`. `None` (the session is
    /// closed, or the door turned it away) waits for nothing — an answer
    /// that never comes would hold the press open for good — and changes
    /// nothing an earlier press waits on ([module docs](self)).
    pub fn asked(&mut self, accepted: Option<u64>, asked: Asked) {
        let kind = asked.kind();
        let accepted = accepted.filter(|id| *id != 0);
        if let Some(at) = asked.name_box() {
            *self.boxes.of(at) = accepted;
        }
        let Some(id) = accepted else {
            tracing::debug!(
                ?kind,
                "press the queue took nothing for has no answer coming"
            );
            return;
        };
        match kind {
            // Whatever an earlier press left standing goes.
            Kind::Commit | Kind::Stash => self.landings.retain(|landing| landing.kind != kind),
            // So a delete of a re-made branch of the same name reads its own
            // answer as a change.
            Kind::BranchDelete => {
                self.delete_landed = String::new();
                self.delete_refused = String::new();
            }
            Kind::Push
            | Kind::WorktreeAdd
            | Kind::WorktreeMove
            | Kind::Rename
            | Kind::PlanRun
            | Kind::Pop
            | Kind::Recover
            | Kind::Diff => {}
        }
        if kind.single() {
            self.out.retain(|(_, out)| out.kind() != kind);
        }
        self.out.push((id, asked));
    }

    /// git answered the write `id`: the press here it answers, handed back
    /// once — `None` where none waits on it.
    pub fn answered(&mut self, id: u64, outcome: Outcome) -> Option<Answered> {
        let found = self.out.iter().position(|(out, _)| *out == id)?;
        let (_, asked) = self.out.remove(found);
        match &asked {
            // Only a landed answer claims the tree: a refusal took nothing.
            Asked::Commit { .. } | Asked::Stash => {
                let kind = asked.kind();
                self.landings.retain(|landing| landing.kind != kind);
                if !outcome.failed {
                    self.landings.push(Landing {
                        kind,
                        after: outcome.head_seq,
                    });
                }
            }
            // A reported refusal (the far side keeping the branch) sets
            // neither name: it goes to the notice bar and the row stays.
            Asked::BranchDelete { name } => {
                let (took, turned_down) = match (outcome.failed, outcome.reported) {
                    (false, _) => (name.clone(), String::new()),
                    (true, false) => (String::new(), name.clone()),
                    (true, true) => (String::new(), String::new()),
                };
                self.delete_landed = took;
                self.delete_refused = turned_down;
            }
            Asked::Push { .. }
            | Asked::WorktreeAdd { .. }
            | Asked::WorktreeMove { .. }
            | Asked::Rename { .. }
            | Asked::PlanRun
            | Asked::Pop { .. }
            | Asked::Recover
            | Asked::Diff => {}
        }
        let told = asked.name_box().is_some_and(|at| {
            let claim = self.boxes.of(at);
            let told = *claim == Some(id);
            if told {
                *claim = None;
            }
            told
        });
        Some(Answered { asked, told })
    }

    /// What the page's doors and buttons wait on now ([`Waits`]).
    #[must_use]
    pub fn waits(&self) -> Waits {
        let out = |kind: Kind| self.out.iter().any(|(_, asked)| asked.kind() == kind);
        Waits {
            plan_run: out(Kind::PlanRun),
            worktree_move: out(Kind::WorktreeMove),
            diff: out(Kind::Diff),
            recover: out(Kind::Recover),
        }
    }

    /// Back to nothing asked as the tab stands in another worktree: the
    /// worktree being left took the presses' answers with it
    /// (`RepoTab::forget_the_worktree`) — but a branch's push, whose answer
    /// is the branch's mark on the page wherever it stands
    /// (`PublishFlow.pushFails`), heard as the left session's
    /// (`TabMsg::LeftAnswered`).
    pub fn stand_elsewhere(&mut self) {
        let pushes = self
            .out
            .drain(..)
            .filter(|(_, asked)| matches!(asked, Asked::Push { .. }))
            .collect();
        *self = Self {
            out: pushes,
            ..Self::default()
        };
    }

    /// The editor's commit still waiting for its answer, by its write, where
    /// `subject`, `body` and `amending` are what it went out with — `None`
    /// with words typed since.
    #[must_use]
    pub fn commit_of(&self, subject: &str, body: &str, amending: bool) -> Option<u64> {
        let words = Asked::Commit {
            subject: subject.to_string(),
            body: body.to_string(),
            amending,
        };
        self.out
            .iter()
            .find(|(_, asked)| *asked == words)
            .map(|(id, _)| *id)
    }

    /// Whether a press here still waits on the write `id`'s answer.
    #[must_use]
    pub fn waits_on(&self, id: u64) -> bool {
        self.out.iter().any(|(out, _)| *out == id)
    }

    /// The branch git took on the last plain delete, for the menu to go on.
    #[must_use]
    pub fn delete_landed(&self) -> &str {
        &self.delete_landed
    }

    /// The branch git would not take on its own on the last plain delete,
    /// for the row to turn on.
    #[must_use]
    pub fn delete_refused(&self) -> &str {
        &self.delete_refused
    }

    /// Whether `id` is a plain delete waiting for its answer: one git turns
    /// down without a report changed nothing (`Outs::turned_down_untouched`).
    #[must_use]
    pub fn asks_branch_delete(&self, id: u64) -> bool {
        self.out
            .iter()
            .any(|(out, asked)| *out == id && matches!(asked, Asked::BranchDelete { .. }))
    }

    /// The page is acting on the worktree as it last read it: the counts
    /// stood beside the report numbered `seen`, and `emptied` is whether
    /// they left nothing in it. Says whether the tree press of `kind` is
    /// what emptied it, and with which fence: the first report of HEAD
    /// after the write, which is where a landing on what the write left
    /// reads HEAD from. The first status that can speak for the press
    /// settles it either way: a tree still dirty was not emptied by the
    /// press, and a later emptying is somebody else's — somebody committing
    /// the same changes in a terminal empties the tree the same way, over
    /// the message the reader is still writing.
    ///
    /// For a commit that status may be the one worked out at git's answer
    /// (`session::foretold`). A read behind it that finds the tree filled
    /// again — a hook of the commit's touched it — takes no landing back:
    /// the page stays on the commit, the uncommitted row back beside it.
    ///
    /// Either half may arrive first (the two feeds are drained apart): the
    /// page asks from both sides of the pair.
    pub fn taken(&mut self, kind: Kind, seen: u64, emptied: bool) -> Option<u64> {
        let at = self.landings.iter().position(|landing| {
            landing.kind == kind && landing.after != 0 && seen >= landing.after
        })?;
        let landing = self.landings.remove(at);
        emptied.then_some(landing.after)
    }

    /// Whether a landing of the tree press of `kind` is still standing.
    #[cfg(test)]
    pub fn landing(&self, kind: Kind) -> bool {
        self.landings.iter().any(|landing| landing.kind == kind)
    }
}
