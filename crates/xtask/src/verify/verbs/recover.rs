//! The discard log (`platitude_core::discards`): its seat, the list, an entry on the
//! graph under the band, the row a rest opens, what the band's `Restore`
//! leaves, and what the rows answer a hand with while the entry is on the graph.

use super::{Arg, Verb};

pub(super) const TABLE: &[Verb] = &[
    // The seat lit as after a discard, the list shut.
    Verb {
        name: "recover",
        when: &[
            // Blinked as a discard blinks it: twice, and out.
            (Arg::Has("blink"), "lit=false blinks=2"),
            (Arg::Has("lit"), "lit=true"),
        ],
        plain: "open=false",
    },
    Verb {
        name: "recover-open",
        when: &[
            // An entry picked on the first answer, then the whole read let
            // go: the rest is read, and the entry is still the one picked.
            (Arg::Has("whole"), "unread=false unreadWas=true kept=true"),
            // The first answer alone, the whole read held: the folds past
            // the first stand unread.
            (Arg::Has("first"), "unread=true"),
            // Something taken away above the entry picked: the list read
            // again, the entry found one further down and still the one
            // picked.
            (Arg::Is("11,reread"), "picked=11->12 kept=true"),
            // A right-click and a double-click on a row the entry leaves dim,
            // from the row and from its chip's list, and on a tip drawn as a
            // stash or as uncommitted work: nothing opens, nothing moves.
            (
                Arg::Has("menu:passed"),
                "named=true menu=false rows=0 offered= dbl=false box=false ask=false stayed=true moved=false",
            ),
            (
                Arg::Is("0,menu:tip"),
                "menu=false rows=0 offered= dbl=false box=false ask=false stayed=true moved=false",
            ),
            (
                Arg::Is("3,menu:tip"),
                "menu=false rows=0 offered= dbl=false box=false ask=false stayed=true moved=false",
            ),
            // On a commit it draws, a name on the row all the same: the menu,
            // with only what adds and none of the name's rows.
            (
                Arg::Has("menu:tip"),
                "named=true menu=true rows=4 offered=Create branch here|cherry-pick|WORKTREE|TAG",
            ),
            // The question a double-click raises in the bar over the graph
            // taking the band's place, and the band the question's once it is
            // walked away from; then a report and the band the same.
            (
                Arg::Has("away"),
                "named=true dbl=true box=false ask=false swapped=true,true,true,true",
            ),
            // A double-click on the named row `menu:tip` stands on asks for a
            // new branch there, in that bar (`CommitBranchFlow`); it moves to
            // none.
            (
                Arg::Has("dbl:tip"),
                "named=true dbl=true box=false ask=true",
            ),
            // …and the same from its chip's list.
            (Arg::Has("dbl:list"), "named=true dbl=- box=false ask=true"),
            // Two spaced clicks wait for no rename, and a quick click on
            // another row is still read.
            (
                Arg::Has("again:tip"),
                "named=true armed=false quick=true box=false ask=false",
            ),
            // Brought back whole: the entry put down and gone from the
            // list — the band's press, answered.
            (Arg::Is("11,restore"), "restores=1 how=whole refused=false"),
            // A remote removed, back under its name — pressed with nothing on
            // the graph to wait for — and fetched: what it carries comes in.
            (
                Arg::Is("19,restore"),
                "restores=1 how=whole refused=false fetchFails=0",
            ),
            // One whose repository has gone since: back all the same — the
            // restore itself not refused — and its fetch says it reached
            // nothing.
            (
                Arg::Is("20,restore"),
                "restores=1 how=whole refused=false fetchFails=1",
            ),
            // Work that would have conflicted, waiting as a stash.
            (Arg::Is("16,part:1"), "restores=1 how=stash refused=false"),
            // A filter that leaves nothing: every fold's heading counts
            // `(0)`.
            (Arg::Has("filter:zzz"), "entries=21 listed=0"),
            // The picked entry stays in the list however it stands: its stand-in takes
            // a seat of its own under a filter that leaves its row out, and rides the
            // edge its row went out of (`RecoverPane.FoldSection.pinPlace`).
            (Arg::Has("filter:Deleted"), "pin=seat row=false pick=3"),
            (Arg::Has("scroll:"), "pin=top row=false pick=7"),
            // The tip's row whole too: the band stands a layout pass after the
            // pick landed the view (`GraphList.keepToSpan`).
            (
                Arg::Has("short"),
                "tipShown=true pin=bottom row=false pick=18",
            ),
            // A rest on the first entry the list shows: its row open, nothing picked.
            (Arg::Has("open"), "row=true pick=-1"),
            // The window at its floor: the graph keeps its rows under the one
            // bar standing, read off the view. A report or a question raised
            // over the entry stands alone, the band waiting behind it.
            (
                Arg::Has("askform"),
                "graphKept=true atFloor=true band=false",
            ),
            (Arg::Has("notice"), "graphKept=true atFloor=true band=false"),
            (Arg::Has("floor"), "graphKept=true atFloor=true band=true"),
            // Past the graph's window: the press waits for the graph to
            // walk there.
            (Arg::WithPreset("discards-deep"), "reach=false restores=0"),
            // An entry of two parts, both on the graph, each of which comes back
            // alone too.
            (Arg::Is("11"), "pick=11 shown=true byPart=true"),
            // The branches one rebase moved: they come back together.
            (Arg::Is("12"), "pick=12 shown=true byPart=false"),
            // A remote removed: nothing of the remote's kept, so nothing on
            // the graph — the band and its press alone.
            (Arg::Is("19"), "pick=19 shown=false byPart=false"),
            // The list folded by hand, the log opened over it and closed by its
            // `✕`: the fold the log unfolded the list from comes back.
            (Arg::Is("none,fold,close"), "recover open=false folded=true"),
            // Nothing picked, whatever else the run looks at.
            (Arg::Starts("none"), "pick=-1 shown=false"),
        ],
        plain: "shown=true",
    },
    // Esc on the entry on the graph: down, under a read too, the keyboard back
    // on the list, and no word that its commits are not loaded while the graph
    // walked again under it.
    Verb {
        name: "recover-escape",
        when: &[],
        plain: "recover_escape hand=true took=true list=true reading=true tookReading=true \
                again=false pick=-1 shown=false open=true listKeys=true graphKeys=false notLoaded=0",
    },
];
