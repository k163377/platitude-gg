//! The presses of one tab that wait for their own answer, by the id the
//! queue took each under: one table, so every kind is armed, answered, put
//! down with the notify and let go of with the worktree by the same four
//! steps ([`Answers::asked`], [`Answers::answered`], [`Answers::new_notify`],
//! [`Answers::stand_elsewhere`]) — but a branch's push, whose answer is the
//! branch's mark wherever the page stands.
//!
//! By id alone: one drain empties the whole queue and notifies once
//! (`RepoTab::write_answers`), so the fetch running behind a press can
//! answer in the same notify, and a remote branch's replace and delete
//! answer under the same label. A property every answer rewrites describes
//! whichever finished last, and the misses — an editor never emptied, a
//! card never closed, a refusal never reported — are all silent.
//!
//! **What each kind keeps and leaves is one arm of an exhaustive match**
//! ([`Asked`]): whether a second press of the kind takes the first's place,
//! what its answer leaves standing past the notify that carried it (a tree
//! press's landing — [`Answers::taken`]; a plain delete's last word), and
//! what the page reads off it, and whether the page says the answer itself
//! or only waits on it while the group says it ([`Kind::answered_here`]). A
//! kind added here does not compile until it says each.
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
    /// The editor's commit, which may take every uncommitted change away.
    Commit,
    /// A stash push, which may as well.
    Stash,
    /// A branch's push — the toolbar's or a branch row's, the leased
    /// overwrite, the first push the question took — and the branch it
    /// sends: a refusal is remembered per branch (デザイン規約 §リモートへ送る).
    Push { branch: String },
    /// A ref row's push: a `push --delete`, a replace, a pair that does
    /// something here as well as over there.
    RefPush,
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
/// answer to the new name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Carry {
    /// Nothing over there to ask about.
    Nothing,
    /// The remote branch the renamed local one spoke for, on `remote`, to
    /// take the name `to`.
    Branch { remote: String, to: String },
    /// The pair over there a renamed tag carries.
    Tag(TagPair),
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

/// This notify's answer to one name box's press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Renamed<'a> {
    /// Where the answer stands in this notify's answers.
    pub at: usize,
    /// The box it was asked from.
    pub from: NameBox,
    /// That box still waits on it: no later press was typed into it.
    pub told: bool,
    /// Whether git refused it.
    pub failed: bool,
    /// What it asks about over there, landed; [`Carry::Nothing`] refused.
    pub carry: &'a Carry,
    /// A worktree's folder renamed, not a ref.
    pub worktree: bool,
    /// Where this tab stands after a worktree's rename — the new folder, or
    /// the old one refused — where it stood in that worktree.
    pub follow: Option<&'a str>,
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

/// The kind of an [`Asked`], what the page asks for the answers by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Commit,
    Stash,
    Push,
    RefPush,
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
            Self::Commit => Kind::Commit,
            Self::Stash => Kind::Stash,
            Self::Push { .. } => Kind::Push,
            Self::RefPush => Kind::RefPush,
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

    /// The name box the press came from, for the kinds typed into one.
    fn name_box(&self) -> Option<NameBox> {
        match self {
            Self::WorktreeMove { at, .. } | Self::Rename { at, .. } => Some(*at),
            Self::Commit
            | Self::Stash
            | Self::Push { .. }
            | Self::RefPush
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
            Self::Push | Self::RefPush | Self::BranchDelete | Self::Rename | Self::Diff => false,
        }
    }

    /// Whether the page says this kind's answer itself — its refusal
    /// included —, so the group the page reads for any answer does not
    /// carry it. The rest only wait on their answer: the group says what it
    /// did, as for any write.
    #[must_use]
    pub fn answered_here(self) -> bool {
        match self {
            Self::Commit
            | Self::Stash
            | Self::Push
            | Self::RefPush
            | Self::BranchDelete
            | Self::WorktreeAdd
            | Self::WorktreeMove => true,
            Self::Rename | Self::PlanRun | Self::Pop | Self::Recover | Self::Diff => false,
        }
    }
}

/// One of this notify's answers to a press here.
#[derive(Debug)]
struct Answer {
    at: usize,
    asked: Asked,
    failed: bool,
    /// The name box it came from still waited on it ([`BoxClaims`]).
    told: bool,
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

/// The presses waiting, this notify's answers to them, and what earlier
/// answers left standing ([module docs](self)).
#[derive(Debug, Default)]
pub struct Answers {
    out: Vec<(u64, Asked)>,
    /// This notify's answers to presses, in the order they came.
    answered: Vec<Answer>,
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
            | Kind::RefPush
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

    /// Puts down where the last notify's answers stood; what they left
    /// standing stays.
    pub fn new_notify(&mut self) {
        self.answered.clear();
    }

    /// git answered the write `id`, standing at `at` in this notify's
    /// answers. Says whether it was a press's here that the page says
    /// itself ([`Kind::answered_here`]) — the group does not carry it.
    pub fn answered(&mut self, id: u64, at: usize, outcome: Outcome) -> bool {
        let Some(found) = self.out.iter().position(|(out, _)| *out == id) else {
            return false;
        };
        let (_, asked) = self.out.remove(found);
        match &asked {
            // Only a landed answer claims the tree: a refusal took nothing.
            Asked::Commit | Asked::Stash => {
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
            | Asked::RefPush
            | Asked::WorktreeAdd { .. }
            | Asked::WorktreeMove { .. }
            | Asked::Rename { .. }
            | Asked::PlanRun
            | Asked::Pop { .. }
            | Asked::Recover
            | Asked::Diff => {}
        }
        let here = asked.kind().answered_here();
        let told = asked.name_box().is_some_and(|at| {
            let claim = self.boxes.of(at);
            let told = *claim == Some(id);
            if told {
                *claim = None;
            }
            told
        });
        self.answered.push(Answer {
            at,
            asked,
            failed: outcome.failed,
            told,
        });
        here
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

    /// Whether a press here still waits on the write `id`'s answer.
    #[must_use]
    pub fn waits_on(&self, id: u64) -> bool {
        self.out.iter().any(|(out, _)| *out == id)
    }

    /// Where this notify's answers to the presses of `kind` stood, in the
    /// order they came.
    pub fn answers(&self, kind: Kind) -> impl Iterator<Item = usize> + '_ {
        self.answered
            .iter()
            .filter(move |answer| answer.asked.kind() == kind)
            .map(|answer| answer.at)
    }

    /// Where this notify's answer to the press of `kind` stood — the first,
    /// for a kind one press at a time waits as; `None` where this notify
    /// carried none.
    #[must_use]
    pub fn answer(&self, kind: Kind) -> Option<usize> {
        self.answers(kind).next()
    }

    /// The branch the push answered at `at` sent; `None` where that answer
    /// is no push's here.
    #[must_use]
    pub fn push_branch_at(&self, at: usize) -> Option<&str> {
        self.answered.iter().find_map(|answer| match &answer.asked {
            Asked::Push { branch } if answer.at == at => Some(branch.as_str()),
            _ => None,
        })
    }

    /// Where the worktree this notify's answer added stands; empty where
    /// this notify answered none.
    #[must_use]
    pub fn worktree_path(&self) -> &str {
        self.answered
            .iter()
            .find_map(|answer| match &answer.asked {
                Asked::WorktreeAdd { path } => Some(path.as_str()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// This notify's answers to the name boxes' presses — the renames and
    /// the worktree's — in the order they came.
    pub fn renamed(&self) -> impl Iterator<Item = Renamed<'_>> + '_ {
        static NOTHING: Carry = Carry::Nothing;
        self.answered.iter().filter_map(|answer| {
            let (from, carry, follow) = match &answer.asked {
                Asked::Rename { at, carry } => (*at, Some(carry), None),
                Asked::WorktreeMove {
                    from,
                    to,
                    standing,
                    at,
                } => {
                    let follow = match (standing, answer.failed) {
                        (false, _) => None,
                        (true, false) => Some(to.as_str()),
                        (true, true) => Some(from.as_str()),
                    };
                    (*at, None, follow)
                }
                _ => return None,
            };
            Some(Renamed {
                at: answer.at,
                from,
                told: answer.told,
                failed: answer.failed,
                carry: carry.filter(|_| !answer.failed).unwrap_or(&NOTHING),
                worktree: carry.is_none(),
                follow,
            })
        })
    }

    /// The name the pop this notify answered brings back, where it landed;
    /// empty where it was refused, or this notify answered none.
    #[must_use]
    pub fn popped(&self) -> &str {
        self.answered
            .iter()
            .find_map(|answer| match &answer.asked {
                Asked::Pop { label } if !answer.failed => Some(label.as_str()),
                _ => None,
            })
            .unwrap_or_default()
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
