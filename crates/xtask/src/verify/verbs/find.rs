//! The search over the graph: what a typed line finds, the steps between
//! the matches, the note under the card, and the mark that opens it.

use super::{Arg, Verb};

pub(super) const TABLE: &[Verb] = &[
    // A jump to a match far down sends HEAD's row off, and its stand-in
    // must dim with the rows the search passed over — lit, it reads as a
    // match. `150` makes that jump on `deep` (HEAD row 0, first match row
    // 591); other runs still reach the line after the jump. No spaces in
    // the query: a registered line is replayed word by word.
    Verb {
        name: "find",
        when: &[(Arg::Is("150"), "pin=dim")],
        plain: "find_settled shift=*",
    },
    // A step off the first match, where the typing lands: down to the
    // second, and up around to the last. The count is the fixture's own:
    // `basic`'s subjects holding `feat`, and the numbers holding `102`
    // among `deep`'s (three digits are short of an id, so no id matches).
    Verb {
        name: "find-next",
        when: &[(Arg::Is("feat"), "find open=true query=feat matches=7 at=2")],
        plain: "find open=true",
    },
    Verb {
        name: "find-prev",
        when: &[
            (Arg::Is("feat"), "find open=true query=feat matches=7 at=7"),
            (Arg::Is("102"), "find open=true query=102 matches=12 at=12"),
        ],
        plain: "find open=true",
    },
    // The search drawn, then scrolled: the scroll waits for the frame that
    // drew the search, or the run is `find` again. On `deep`, `5` scrolls
    // HEAD's row (no 5 in it) off the top.
    Verb {
        name: "find-scroll",
        when: &[(Arg::Is("5"), "find_scroll grabbed=true moved=true pin=dim")],
        plain: "find_scroll grabbed=true moved=true",
    },
    // A press elsewhere on the graph takes an empty box away and leaves a
    // typed one standing; the picture holds one state, and `shown=` says
    // which end of the card's fade it caught.
    Verb {
        name: "find-drop",
        when: &[(Arg::Is(""), "find_drop open=false shown=false")],
        plain: "find_drop open=true shown=true",
    },
    // The note under the find card once the typing stops: hex under the
    // hash floor has one, and so has a line nothing answers (`zzz`); a line
    // that finds something, or four hex characters, none (`head:4` types
    // HEAD's first four).
    Verb {
        name: "find-hint",
        when: &[
            (
                Arg::Is("head:4"),
                "find_hint stopped=true shown=false matches=1",
            ),
            (
                Arg::Is("zzz"),
                "find_hint stopped=true shown=true matches=0 query=zzz \
                 note=No results in the whole history",
            ),
            (
                Arg::OneOf(&["", "fix", "feat"]),
                "find_hint stopped=true shown=false",
            ),
        ],
        plain: "find_hint stopped=true shown=true",
    },
    // The note's press on a cut window (`--preset deep`, 2,000 of 2,100
    // loaded), the caret left in the box: the next step lands and the
    // search runs again — `root` names only the oldest commit, so it goes
    // there; `zzz` names none, and the note says the whole history is read.
    Verb {
        name: "find-further",
        when: &[(
            Arg::Is("zzz"),
            "focus=true truncated=false matches=0 at=0 note=No results in the whole history",
        )],
        plain: "focus=true truncated=false matches=1 at=1",
    },
    // The keystroke after the stop takes the note down, though the line is
    // still short of a hash. The run holds the typing from stopping again
    // (`FindBar.holdTyping`), so the line, read as the card stands at the
    // completion, and the picture are both of the note taken down.
    Verb {
        name: "find-hint-key",
        when: &[],
        plain: "find_hint_key before=true after=false stopped=false",
    },
    // The panel's own mark opening the find bar; the key opens the same
    // picture, so the press reaching the page from the mark is the line.
    Verb {
        name: "band-find",
        when: &[],
        plain: "band_find open=true",
    },
];
