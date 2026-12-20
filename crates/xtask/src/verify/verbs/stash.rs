//! The working tree taken out of the way and put back, and the button
//! that reads whether it can be.

use super::{Arg, Verb};

pub(super) const TABLE: &[Verb] = &[
    Verb {
        name: "stash-tip",
        when: &[],
        plain: "stash_tip blocked=true tip=true",
    },
    // The mark the leading row wears once the write's rebuild has landed —
    // an archive box for a stash just made, the dashed ring for one just
    // popped. `gone=` is the row the write took away, and the run waits on
    // it; without it the shot is the graph at the write barrier, as it was.
    //
    // `label=` is the name the new entry wears, read off the sidebar's
    // model: the summary `stash named` typed first, and none where the
    // commit box was empty — a button that named every entry alike would
    // pass either run alone.
    Verb {
        name: "stash",
        when: &[(
            Arg::Is("named"),
            "graph_settled gone=true top=stash label=feat: write the summary",
        )],
        plain: "graph_settled gone=true top=stash label=",
    },
    // The same press from the working tree's own row with its pane open,
    // so the row taken away is the one the reader stands on; where they
    // are put instead is the claim. The highlight left on the vacated
    // index lights the new entry, a row like any other at this width. The
    // box held the stopped merge's own words, which name no entry
    // (`label=`).
    Verb {
        name: "stash-lands",
        when: &[],
        plain: "stash_landed wip=false follows=true onscreen=true label=",
    },
    // A stash rename git turned down, as a branch's is: before the new
    // entry went in (another git's lock — the box stays open, the gesture
    // going on), and after it, with the old one left beside it (half
    // done). Both `warning` (デザイン規約 §状態「何に当てるか」). Bare, the
    // write's own boundary.
    Verb {
        name: "rename-stash",
        when: &[
            (
                Arg::WithPreset("stash-lock"),
                "write_notice open=true clears=true why=true tone=warning log=false wrong=false \
                 said=The stash was not renamed place=GIT COMMANDS \
                 says=Another git process seems to be running — see GIT COMMANDS",
            ),
            // The drop git turned down after the new entry was made — a
            // reftable store's lock (git 2.48+, the host's line alone:
            // verb-tiers.txt), which names no lock.
            (
                Arg::WithPreset("reftable-droplock"),
                "write_notice open=true clears=true why=true tone=warning log=false wrong=false \
                 said=The rename did not finish place=GIT COMMANDS \
                 says=The new name was made, but the old one is still there — see GIT COMMANDS",
            ),
            // …and a files store's, named.
            (
                Arg::WithPreset("stash-droplock"),
                "write_notice open=true clears=true why=true tone=warning log=false wrong=false \
                 said=The rename did not finish place=GIT COMMANDS \
                 says=The new name was made, but the old one is still there — see GIT COMMANDS",
            ),
        ],
        plain: "write_barrier mine=true",
    },
    // `back=`: the popped entry's name is back in the commit box, read off
    // the box.
    Verb {
        name: "stash-pop-row",
        when: &[
            // A pop whose entry stays: still in the list after the answer, and
            // its name back in the box as a landed pop's.
            (
                Arg::Is("kept"),
                "stash_kept listed=1 back=true tone=warning \
                 said=config.md, notes.md and todo.md have conflicts says=The stash was kept.",
            ),
            // A pop that would conflict in files holding work here, turned
            // down with nothing written: still listed, no name in the box,
            // the files named.
            (
                Arg::Is("refused"),
                "stash_refused listed=1 back=false tone=danger said=Nothing was done to the stash \
                 says=Uncommitted changes in config.md, notes.md and todo.md would be overwritten \
                 — commit those changes first.",
            ),
        ],
        plain: "graph_settled gone=true top=wip back=true",
    },
    // The entry dropped from its row's menu, and only dropped: a pop takes
    // the same row off the graph and the same entry off the list, and
    // leaves its name in the commit box (`back=true`).
    Verb {
        name: "delete-stash-go",
        when: &[],
        plain: "graph_settled gone=true top=wip back=false",
    },
    // Bare, the write's own boundary; over work here it would conflict in,
    // the apply turned down with nothing written, the files named.
    Verb {
        name: "stash-apply-row",
        when: &[
            // An apply that landed with something to tell: the new file left
            // out where a file stands, the entry kept.
            (
                Arg::Is("told"),
                "stash_told listed=1 tone=warning said=The stash was applied, except one file \
                 says=notes.txt already exists and was not overwritten.",
            ),
            (
                Arg::WithPreset("stash-over-work"),
                "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
             said=Nothing was done to the stash place= says=Uncommitted changes in config.md, \
             notes.md and todo.md would be overwritten — commit those changes first.",
            ),
        ],
        plain: "write_barrier mine=true",
    },
    // One file put away through its row's menu, the other files left as
    // they stood: three staged, `c.txt` besides in the unstaged list, the
    // untracked one. The whole tree stashed leaves none of them; a discard
    // makes no entry.
    Verb {
        name: "stash-file",
        when: &[],
        plain: "stash_file staged=3 unstaged=2 stashes=1",
    },
    // The band's Stash button on each of the four states a working tree
    // can be in, read as a set: one alone passes a band that answers the
    // same to everything. `tip=` for the reason `fetch-tip` gives.
    Verb {
        name: "stash-state",
        when: &[
            (
                Arg::Is("ready"),
                "stash_state mode=ready enabled=true tip=true",
            ),
            (
                Arg::Is("clean"),
                "stash_state mode=clean enabled=false tip=true",
            ),
            (
                Arg::Is("conflicts"),
                "stash_state mode=conflicts enabled=false tip=true",
            ),
        ],
        plain: "stash_state mode=unborn enabled=false tip=true",
    },
];
