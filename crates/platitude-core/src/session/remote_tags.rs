//! What the remotes last advertised under `refs/tags/`, in the shape the
//! refs joins read it back out of.

use super::*;
use crate::remote::RemoteTagRef;

/// What the remotes last said they carry under `refs/tags/`: for each tag
/// name, every commit some remote has it on and what is known about it
/// there.
///
/// Two commits under one name means the remotes disagree, which reads on
/// screen like a tag that drifted from the one here — the name standing
/// on more than one row.
///
/// One sorted run, not a map per name: nearly every name has one
/// reading, and a `BTreeMap` node per name is an order of magnitude more
/// heap than the flat run (ci/baseline/code-costs-windows-x64.md
/// §メモリの形).
///
/// Public because the sidebar snapshot carries a pointer to it
/// ([`crate::session::RefsSnapshot::remote_tags`]) rather than a second
/// copy of every name. What is public is the reading
/// ([`Self::carriers_against`]); the run itself is this module's.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RemoteTagIndex {
    /// Sorted by name, then by commit; never mutated after `build`.
    entries: Vec<RemoteTagEntry>,
}

/// What the remotes have said of their tags since the session opened.
#[derive(Default)]
pub(super) struct HeardTags {
    /// Shared because every refs read wants it and none of them changes it.
    pub(super) index: Arc<RemoteTagIndex>,
    /// The remotes whose word that is. One that carries no tag leaves no
    /// reading in the index, and has said so all the same.
    pub(super) from: Vec<crate::Name>,
}

impl HeardTags {
    /// Whether every one of `remotes` has said: only then is a tag neither
    /// here nor in the index a tag nobody has.
    pub(super) fn whole(&self, remotes: &[crate::remote::Remote]) -> bool {
        remotes
            .iter()
            .all(|remote| self.from.iter().any(|said| *said == remote.name))
    }

    /// Takes in what `answered` said just now, `fresh`, beside the word of
    /// the remotes `kept` names, and says whether what they carry moved. What
    /// is kept comes out of the index itself, so the readings are held once
    /// ([`RemoteTagIndex::readings`]). `open` is asked under the lock: closed,
    /// nothing is taken in ([`RepoSession::keeps_what_it_reads`]).
    ///
    /// Sorted off the lock, which every refs read takes, and again where
    /// another answer got in meanwhile (the catch-up over every remote, the
    /// fetch of one): built on what stood before it, this one would take that
    /// remote's tags out and leave it among those that have said.
    pub(super) fn hear(
        heard: &Mutex<Self>,
        open: impl Fn() -> bool,
        kept: impl Fn(&str) -> bool,
        answered: &[crate::Name],
        fresh: &[Reading],
    ) -> bool {
        loop {
            let stood = Arc::clone(&relock(heard).index);
            let rest = stood.readings().filter(|(.., remote)| kept(remote));
            let index = RemoteTagIndex::build(rest.chain(fresh.iter().cloned()));
            let mut heard = relock(heard);
            if !open() {
                return false;
            }
            if !Arc::ptr_eq(&heard.index, &stood) {
                continue;
            }
            heard.from.retain(|said| kept(said));
            heard.from.extend_from_slice(answered);
            if *heard.index == index {
                return false;
            }
            heard.index = Arc::new(index);
            return true;
        }
    }
}

/// A tag as one remote carries it: its name, the commit it stands on,
/// whether it is an annotated one, and the remote.
pub type Reading = (crate::Name, Oid, bool, crate::Name);

/// One tag name standing on one commit, as the remotes told it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RemoteTagEntry {
    pub(crate) name: crate::Name,
    pub(crate) commit: Oid,
    /// Sorted; more than one when several remotes agree on the commit.
    /// Inline while there is one (nearly always) — a `Vec` would be an
    /// allocation per tag.
    pub(crate) remotes: smallvec::SmallVec<[Carrier; 1]>,
}

/// One remote's reading of one tag.
///
/// `annotated` is per remote: two remotes can carry one name on one
/// commit, one as a tag object and one pointing straight at the commit,
/// and a flag OR-ed for the pair could not be undone when one remote's
/// readings are taken back out (fetched on its own, or unconfigured).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Carrier {
    pub(crate) remote: crate::Name,
    pub(crate) annotated: bool,
}

/// The reading of one name every holder is weighed against
/// ([`RemoteTagIndex::truth`]).
enum Truth<'a> {
    /// No remote carries the name: there is nothing to weigh against.
    Unheard,
    /// This commit is the right one, by the word of these remotes.
    At { commit: Oid, by: Vec<&'a str> },
    /// The remotes disagree and none of them decides: every holder stands
    /// apart.
    Disputed,
}

impl Truth<'_> {
    fn apart_at(&self, commit: Oid) -> bool {
        match self {
            Self::Unheard => false,
            Self::At { commit: right, .. } => *right != commit,
            Self::Disputed => true,
        }
    }
}

impl RemoteTagEntry {
    /// Whether any remote holds this as a tag object.
    pub(crate) fn annotated(&self) -> bool {
        self.remotes.iter().any(|c| c.annotated)
    }
}

impl RemoteTagIndex {
    /// Collects readings into the sorted run: one entry per
    /// `(name, commit)`, with the remotes carrying it gathered on it.
    ///
    /// The only constructor; public so a snapshot can be built on nothing
    /// but this index (`models::nav::testkit`).
    pub fn build(readings: impl Iterator<Item = Reading>) -> Self {
        let mut entries: Vec<RemoteTagEntry> = Vec::new();
        for (name, commit, annotated, remote) in readings {
            entries.push(RemoteTagEntry {
                name,
                commit,
                remotes: smallvec::smallvec![Carrier { remote, annotated }],
            });
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name).then(a.commit.cmp(&b.commit)));
        let mut folded: Vec<RemoteTagEntry> = Vec::with_capacity(entries.len());
        for entry in entries {
            match folded.last_mut() {
                Some(last) if last.name == entry.name && last.commit == entry.commit => {
                    last.remotes.extend(entry.remotes);
                }
                _ => folded.push(entry),
            }
        }
        for entry in &mut folded {
            entry.remotes.sort();
            entry.remotes.dedup_by(|a, b| a.remote == b.remote);
        }
        folded.shrink_to_fit();
        Self { entries: folded }
    }

    /// Every reading held, in the shape [`Self::build`] takes them back —
    /// what lets the index be the only copy: replacing one remote's
    /// readings rebuilds from this instead of keeping a per-remote copy of
    /// every name beside it (ci/baseline/code-costs-windows-x64.md
    /// §メモリの形).
    pub(crate) fn readings(&self) -> impl Iterator<Item = Reading> + '_ {
        self.entries.iter().flat_map(|e| {
            e.remotes
                .iter()
                .map(move |c| (e.name.clone(), e.commit, c.annotated, c.remote.clone()))
        })
    }

    /// Whether any remote carries this name at all.
    pub(crate) fn carries(&self, name: &str) -> bool {
        self.entries
            .binary_search_by(|e| e.name.as_str().cmp(name))
            .is_ok()
    }

    /// The remotes carrying this name, each said once and in name order,
    /// with whether it stands apart from the reading every holder is
    /// weighed against ([`Self::truth`]) — what a tag's row opens under
    /// itself (デザイン規約 §左メニューの所作).
    pub fn carriers_against(&self, name: &str, against: &str) -> Vec<(&str, bool)> {
        let truth = self.truth(name, against);
        let mut out: Vec<(&str, bool)> = self
            .run_of(name)
            .iter()
            .flat_map(|e| {
                let apart = truth.apart_at(e.commit);
                e.remotes.iter().map(move |c| (c.remote.as_str(), apart))
            })
            .collect();
        out.sort_unstable();
        out.dedup_by(|a, b| a.0 == b.0);
        out
    }

    /// Whether a reading of this name standing on `commit` — this
    /// repository's own, or a remote's — stands apart from the reading
    /// every holder is weighed against ([`Self::truth`]): the one test
    /// behind every holder of a tag that wears the warning
    /// (デザイン規約 §左メニューの所作).
    pub fn apart_at(&self, name: &str, commit: Oid, against: &str) -> bool {
        self.truth(name, against).apart_at(commit)
    }

    /// Who the reading every holder is weighed against belongs to, as the
    /// sentence names it: `against` where it carries the name, else every
    /// remote carrying it, in name order. Empty where there is no such
    /// reading — nobody carries the name, or the remotes disagree without
    /// `against` among them.
    pub fn weighed_against(&self, name: &str, against: &str) -> Vec<&str> {
        match self.truth(name, against) {
            Truth::At { by, .. } => by,
            Truth::Unheard | Truth::Disputed => Vec::new(),
        }
    }

    /// Which reading of this name is the right one, in three steps (user
    /// decision — ask before changing; shown by the app's `NavFacts.qml`).
    /// `against` — the remote this
    /// repository's tag rows act on — decides wherever it carries the name.
    /// Where it does not, the remotes decide only by agreeing: one commit
    /// among them is the right one, two are no answer. The copy here never
    /// decides: it is one opinion among the readings, and as the reference
    /// it would put the warning on whichever remote disagrees with a local
    /// tag that may itself be the odd one out.
    fn truth(&self, name: &str, against: &str) -> Truth<'_> {
        let run = self.run_of(name);
        if let Some((commit, carrier)) = run.iter().find_map(|e| {
            e.remotes
                .iter()
                .find(|c| c.remote.as_str() == against)
                .map(|c| (e.commit, c))
        }) {
            return Truth::At {
                commit,
                by: vec![carrier.remote.as_str()],
            };
        }
        match run {
            [] => Truth::Unheard,
            [only] => Truth::At {
                commit: only.commit,
                by: only.remotes.iter().map(|c| c.remote.as_str()).collect(),
            },
            _ => Truth::Disputed,
        }
    }

    /// The remote a menu's rows that delete this name over there reach,
    /// unasked: `against` where it carries the name, else the one remote
    /// that does. `None` where no remote carries it, or several do without
    /// `against` — then only a holder named on its own can be reached
    /// (user decision — ask before changing; デザイン規約 §左メニューの所作 の
    /// 削除の表). git does not refuse deleting a name the remote lacks, so
    /// no row aims at a remote without it.
    pub fn delete_target(&self, name: &str, against: &str) -> Option<&str> {
        let carriers = || self.run_of(name).iter().flat_map(|e| e.remotes.iter());
        if let Some(reference) = carriers().find(|c| c.remote.as_str() == against) {
            return Some(reference.remote.as_str());
        }
        let mut carriers = carriers();
        match (carriers.next(), carriers.next()) {
            (Some(only), None) => Some(only.remote.as_str()),
            _ => None,
        }
    }

    /// Where the remote has the tag; `None` where it does not carry it.
    pub(crate) fn commit_on(&self, target: RemoteTagRef<'_>) -> Option<Oid> {
        self.run_of(target.tag)
            .iter()
            .find(|e| e.remotes.iter().any(|c| c.remote.as_str() == target.remote))
            .map(|e| e.commit)
    }

    /// The remotes carrying this name on `commit`, in name order.
    pub fn carriers_at(&self, name: &str, commit: Oid) -> Vec<&str> {
        self.run_of(name)
            .iter()
            .find(|e| e.commit == commit)
            .map(|e| e.remotes.iter().map(|c| c.remote.as_str()).collect())
            .unwrap_or_default()
    }

    /// This name's entries, one per commit it stands on.
    fn run_of(&self, name: &str) -> &[RemoteTagEntry] {
        let start = self.entries.partition_point(|e| e.name.as_str() < name);
        let len = self.entries[start..].partition_point(|e| e.name.as_str() == name);
        &self.entries[start..start + len]
    }

    /// Whether the graph's cloud belongs on this repository's copy of the
    /// name: some remote carries it, and every remote that does has it on
    /// the commit it is on here (デザイン規約 §ref の種別). A drift stands
    /// the name on two rows, and neither of them wears the badge.
    ///
    /// One walk of the run: this is asked for every tag on every refs read
    /// (`RefJoins`).
    pub(crate) fn agrees_at(&self, name: &str, here: Oid) -> bool {
        let start = self.entries.partition_point(|e| e.name.as_str() < name);
        let mut carried = false;
        for entry in self.entries[start..]
            .iter()
            .take_while(|e| e.name.as_str() == name)
        {
            if entry.commit != here {
                return false;
            }
            carried = true;
        }
        carried
    }

    /// The names in order, each with every reading of it.
    pub(crate) fn names(&self) -> impl Iterator<Item = (&str, &[RemoteTagEntry])> {
        let mut rest = self.entries.as_slice();
        std::iter::from_fn(move || {
            let (first, _) = rest.split_first()?;
            let name = first.name.as_str();
            let end = rest.partition_point(|e| e.name == name);
            let (run, tail) = rest.split_at(end);
            rest = tail;
            Some((name, run))
        })
    }

    /// Entries held — one per `(name, commit)`.
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

impl crate::mem::Footprint for RemoteTagIndex {
    fn heap_bytes(&self) -> usize {
        self.entries.heap_bytes()
    }
}

impl crate::mem::Footprint for RemoteTagEntry {
    fn heap_bytes(&self) -> usize {
        self.name.heap_bytes() + self.remotes.heap_bytes()
    }
}

impl crate::mem::Footprint for Carrier {
    fn heap_bytes(&self) -> usize {
        self.remote.heap_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oid(byte: u8) -> Oid {
        Oid::from_hex_str(&format!("{byte:02x}").repeat(20)).expect("valid sha")
    }

    /// An answer that gets in while another is being sorted keeps its place
    /// in the index, as among those that have said.
    #[test]
    fn an_answer_got_in_while_another_was_sorted_is_kept() {
        let heard = Mutex::new(HeardTags::default());
        let from = |remote: &str| crate::Name::from(remote);
        let hear = |remote: &str, meanwhile: &dyn Fn()| {
            let fresh = [(from("v1"), oid(7), false, from(remote))];
            // Asked of the readings as they are sorted.
            let kept = |said: &str| {
                meanwhile();
                said != remote
            };
            HeardTags::hear(&heard, || true, kept, &[from(remote)], &fresh)
        };
        assert!(hear("up", &|| {}));
        let once = std::cell::Cell::new(true);
        let overlapped = || {
            if once.replace(false) {
                assert!(hear("mirror", &|| {}));
            }
        };
        hear("up", &overlapped);
        let heard = heard.into_inner().expect("the tags");
        let mut said: Vec<_> = heard.index.readings().map(|(.., remote)| remote).collect();
        said.sort();
        assert_eq!(said, ["mirror", "up"]);
        assert_eq!(heard.from.len(), 2);
    }

    /// Pins the per-remote `annotated` (`Carrier`): with one flag per
    /// entry, dropping the annotated side would leave the lightweight one
    /// still calling itself annotated.
    #[test]
    fn a_remotes_readings_come_back_out_the_way_they_went_in() {
        let commit = oid(7);
        let both = RemoteTagIndex::build(
            [
                (
                    crate::Name::from("v1"),
                    commit,
                    true,
                    crate::Name::from("up"),
                ),
                (
                    crate::Name::from("v1"),
                    commit,
                    false,
                    crate::Name::from("mirror"),
                ),
            ]
            .into_iter(),
        );
        assert_eq!(both.len(), 1, "one name on one commit is one entry");
        assert!(
            both.entries[0].annotated(),
            "one of the two holds an object"
        );

        // `up` stops being configured: rebuild from what the index hands
        // back, minus its readings.
        let without_up = RemoteTagIndex::build(
            both.readings()
                .filter(|(_, _, _, remote)| remote.as_str() != "up"),
        );
        assert_eq!(without_up.len(), 1);
        assert!(
            !without_up.entries[0].annotated(),
            "what is left is the lightweight reading, and says so"
        );

        let without_mirror = RemoteTagIndex::build(
            both.readings()
                .filter(|(_, _, _, remote)| remote.as_str() != "mirror"),
        );
        assert!(without_mirror.entries[0].annotated());
    }

    /// A name the remotes hold apart has one answer per remote, and the
    /// pair's two halves are not interchangeable: with a tag named like a
    /// remote on a remote named like a tag, the swapped pair is another
    /// question with an answer of its own.
    #[test]
    fn a_commit_is_asked_of_the_remote_and_the_tag_together() {
        let reading = |tag: &str, commit: u8, remote: &str| {
            (
                crate::Name::from(tag),
                oid(commit),
                false,
                crate::Name::from(remote),
            )
        };
        let index = RemoteTagIndex::build(
            [
                reading("v1", 2, "origin"),
                reading("v1", 3, "fork"),
                reading("fork", 4, "v1"),
            ]
            .into_iter(),
        );
        // The pair a write is queued with, lent to the read.
        let far = crate::remote::RemoteTag {
            remote: "fork".to_string(),
            tag: "v1".to_string(),
        };
        assert_eq!(index.commit_on(far.as_ref()), Some(oid(3)));
        let on = |remote, tag| index.commit_on(RemoteTagRef { remote, tag });
        assert_eq!(on("origin", "v1"), Some(oid(2)));
        assert_eq!(on("v1", "fork"), Some(oid(4)), "the halves swapped");
        assert_eq!(on("mirror", "v1"), None, "a remote without the name");
        assert_eq!(on("origin", "fork"), None, "a name that remote lacks");
    }
}
