//! Everything that acts on a file or on one row of its diff — staging,
//! discarding, walking — and where the pane lands when the file under it
//! moves.

use super::{Arg, Verb};

pub(super) const TABLE: &[Verb] = &[
    // The find bar over the diff (the app's `DiffFindBar`), on
    // manyhunks' notes.txt: `reworded` stands on each of the 20 added
    // lines. `at=1` is the first from the top of the view, `spans=1` the
    // one row the standing hit covers, `focused=true` the caret in the box.
    Verb {
        name: "diff-find",
        when: &[],
        plain: "diff_find open=true matches=20 at=1 lines=1 spans=1 focused=true refused=false",
    },
    // Back from the first hit rounds to the last, which stands off screen:
    // the view moves for it.
    Verb {
        name: "diff-find-step",
        when: &[],
        plain: "diff_find_step at=20 of=20 moved=true wrapped=true",
    },
    // Two typed lines (`down the file` then `0`) run over a line end: the
    // added line into the context line after it, where its number starts
    // with 0 — six of them — and the standing hit covers two rows.
    Verb {
        name: "diff-find-lines",
        when: &[],
        plain: "diff_find_lines open=true matches=6 at=1 lines=2 spans=2",
    },
    // The options, each read off the count: `Reworded` with its case
    // finds nothing, `note` as a whole word finds nothing where `notes`
    // stand (and finds them without), `re\w+ded` as a pattern finds the 20,
    // and `(` is refused with regex's reason: the frame says so
    // (`refused=true`), and the tip saying why is up (`tip=true`) — on
    // the box's left edge, in `scene.png`. A press elsewhere then leaves
    // the refused line standing as it leaves a typed one (`kept=true`).
    Verb {
        name: "diff-find-options",
        when: &[],
        plain: "diff_find_options case=0 word=0 regex=20 bad=true badMatches=0 error=Unclosed group refused=true \
                tip=true kept=true",
    },
    // Two columns: the hits on added lines stand on the right side alone.
    Verb {
        name: "diff-find-split",
        when: &[],
        plain: "diff_find_split split=true matches=20 at=1 right=true left=false",
    },
    // A press elsewhere takes an empty box away and leaves a typed one
    // standing.
    Verb {
        name: "diff-find-drop",
        when: &[],
        plain: "diff_find_drop act=diff-find-drop open=false searching=false matches=0",
    },
    Verb {
        name: "diff-find-keep",
        when: &[],
        plain: "diff_find_drop act=diff-find-keep open=true searching=true matches=20",
    },
    // Escape: the marks come off and the rows take the keyboard back.
    Verb {
        name: "diff-find-close",
        when: &[],
        plain: "diff_find_close open=false searching=false matches=0 rowsFocus=true",
    },
    // Ctrl+F over a selection opens on the selected words.
    Verb {
        name: "diff-find-seed",
        when: &[],
        plain: "diff_find_seed open=true query=reworded seeded=true matches=20 focused=true",
    },
    // A line far wider than the box (a pattern, so it still finds the 20):
    // the lines run past the box (`overflows=true`) and the box is sent
    // sideways to keep the caret at their end in view (`scrolled=true`).
    Verb {
        name: "diff-find-long",
        when: &[],
        plain: "diff_find_long open=true matches=20 overflows=true scrolled=true focused=true",
    },
    // The file list's arrows. Nothing here pressed the diff, so
    // `focused=true` says the list kept the keyboard when the diff
    // opened; `lit=true` is the row painted as the one being read, and
    // `moved=true` the diff following it.
    Verb {
        name: "changes-step",
        when: &[],
        plain: "moved=true stopped=false lit=true focused=true",
    },
    Verb {
        name: "wip-step",
        when: &[],
        plain: "moved=true stopped=false lit=true focused=true",
    },
    // The second click on the row being read closes the diff, and the
    // light goes out with it in both lists (`FileRowDelegate.qml`).
    // Read as a pair: one alone frames like a list with no diff up.
    // `open=false` makes the dark list the list's own answer.
    Verb {
        name: "wip-shut",
        when: &[],
        plain: "pane=wip open=false lit=false",
    },
    // The line-ending card a file row asks for is the file's — for a file
    // named `commit` too (`WipPane.pointEol`: its own kind of target, apart
    // from the commit button's, whose card names no path).
    Verb {
        name: "eol-hover",
        when: &[
            (Arg::Is("commit"), "path=commit card=true"),
            // The same path in both buckets is two rows: the card is the
            // row's that asked, placed under it, worded for that side's
            // own change (the preset stages CRLF, then writes LF back).
            (
                Arg::Is("staged:src/twice.kt"),
                "bucket=staged path=src/twice.kt card=true text=Line endings change · LF → CRLF",
            ),
            (
                Arg::Is("unstaged:src/twice.kt"),
                "bucket=unstaged path=src/twice.kt card=true text=Line endings change · CRLF → LF",
            ),
        ],
        plain: "card=true",
    },
    // The card out with the hand inside it, and the warning gone with the
    // status read (the file staged away from under it; the staged count
    // fallen to nothing): the card goes, held hand or not.
    Verb {
        name: "eol-gone",
        when: &[
            (Arg::Is("button"), "card=false gone=true"),
            // Stopped before the write: the card out, the hand in it.
            (Arg::Is("inside"), "button=false stage=inside card=true"),
            (
                Arg::Is("button:inside"),
                "button=true stage=inside card=true",
            ),
        ],
        plain: "card=false gone=true",
    },
    // The rows moved under a still hand with the card out: the card goes,
    // and the light goes to the row that arrived under the hand at once;
    // a tremor brings that row's own card after the rest, not in its own
    // turn. Each stage reads the state as it stands, but for what the
    // tremor's turn read (`tremor=`, `tremor_card=`).
    Verb {
        name: "eol-walk",
        when: &[(
            Arg::Is("gone"),
            "eol_walk stage=gone gone=true slid_lit=false under_lit=true tremor=false \
             tremor_card=false back=false",
        )],
        plain: "eol_walk stage=back gone=false slid_lit=false under_lit=true tremor=true \
                tremor_card=false back=true path=src/fresh.kt",
    },
    // The same list sent a pixel under the still hand: the row the hand
    // stayed on keeps its light, and the tremor brings its card back after
    // the rest (the ask stood through the hold).
    Verb {
        name: "eol-stay",
        when: &[(
            Arg::Is("gone"),
            "eol_stay stage=gone gone=true slid_lit=true under_lit=true tremor=false \
             tremor_card=false back=false",
        )],
        plain: "eol_stay stage=back gone=false slid_lit=true under_lit=true tremor=true \
                tremor_card=false back=true path=src/flipped.kt",
    },
    Verb {
        name: "changes-shut",
        when: &[],
        plain: "pane=changes open=false lit=false",
    },
    // Escape over an open diff with the hand inside it. `took=true` is
    // the page's handler claiming the key (unclaimed, it goes on to
    // whatever asks next); `key=empty` tells a closed pane from one
    // hidden with its reading left behind it.
    //
    // `hand=true kept=true`: the pane that had the keyboard just went,
    // and the keyboard has to stay inside the page — out at the window
    // the next Escape reaches nothing. `graph=true` is where it landed,
    // so the arrows walk the history and the file list has let go.
    Verb {
        name: "diff-escape",
        when: &[],
        plain: "diff_escape took=true shown=false key=empty folded=false hand=true kept=true graph=true",
    },
    // The row of a nested repository. git does not cross into it, so
    // there is no patch: `embedded=true` is the pane answering about the
    // path at all, `rows=0` that the answer is not a diff. Which sentence
    // it is rides in `sha8=` (the commit a stage would point at, or empty).
    Verb {
        name: "wip-embedded",
        when: &[],
        plain: "embedded=true rows=0",
    },
    // The end of the walk, as `diff-step-edge` reads it.
    Verb {
        name: "changes-step-edge",
        when: &[],
        plain: "moved=true stopped=true lit=true focused=true",
    },
    // The list's folder rows. `turn=` is the rotation the arrow is drawn
    // at: the two file lists keep the fold flag in different fields, and
    // a cell reading only one of them draws the arrow open while `shut=`
    // answers true. Read as a pair — `-unfold` strikes the same row again.
    Verb {
        name: "changes-fold",
        when: &[],
        plain: "shut=true turn=0",
    },
    Verb {
        name: "changes-unfold",
        when: &[],
        plain: "shut=false turn=90",
    },
    // The diff's own arrows. `focused=true` is the hand's arrival taking
    // the keyboard — the pane does not take it by appearing, so false
    // means the presses went to the file list.
    Verb {
        name: "diff-step",
        when: &[],
        plain: "moved=true atEnd=false stopped=false focused=true",
    },
    // The end of the walk: `stopped=true` is the refusal at the bottom,
    // and `moved=true` tells it from a pane that refused from the start.
    Verb {
        name: "diff-step-edge",
        when: &[],
        plain: "moved=true atEnd=true stopped=true focused=true",
    },
    // Everything that acts on a row of a diff. A pane the rows never
    // reached (read still out, file not dirty) acts on nothing and writes
    // nothing, so `ready=` is the pane's answer to "were the rows here
    // when I acted". `act=` names the verb, so a run whose hook never
    // reached the diff cannot pass on another verb's report.
    Verb {
        name: "diff-file",
        // A gitlink and a file through Git LFS offer the whole file alone:
        // `git apply` cannot take a part of either without breaking what git
        // stores. Their hunk and line tools stand greyed, and the tip under a
        // hand on them says which (`why=`, デザイン規約 §diff の中のステージ) —
        // no line over the rows (`order=` empty). A mode change has its line,
        // the only one where no line of the file changed, and it stands over
        // the line-ending warning (the app's `DiffFileNotices`). The lines are
        // read as they stand.
        when: &[
            (
                Arg::WithPreset("gitlink"),
                "diff_pieces offered=true whole=true \
                 why=Whole file only · a submodule's commit mode= order=",
            ),
            (
                Arg::WithPreset("lfs"),
                "diff_pieces offered=true whole=true why=Whole file only · stored by Git LFS mode= \
                 order=",
            ),
            (
                Arg::Is("flip.sh"),
                "why= mode=File mode changed · 100755 (executable) → 100644 (not executable) \
                 order=mode,endings",
            ),
            (
                Arg::WithPreset("modes"),
                "why= mode=File mode changed · 100755 (executable) → 100644 (not executable) \
                 order=mode",
            ),
        ],
        plain: "diff_row act=diff-file ready=true",
    },
    // The three buckets a file can be previewed from. `ready=` is the
    // pane's settled form: the toggle only asks and the read is a git
    // subprocess away, so without it the shot is a black pane under the
    // header. A run given no path says `diff_arg named=false` and fails.
    // On the `pictures` preset, `pictures=` is how many sides decoded off
    // their `file:` URLs — two with both sides, one where a side is absent
    // (staged and never committed, deleted from the index, untracked).
    Verb {
        name: "preview",
        when: &[(
            Arg::Is("art/photo.png"),
            "preview_pane kind=image binary=true pictures=1",
        )],
        plain: "diff_row act=preview ready=true",
    },
    Verb {
        name: "preview-unstaged",
        when: &[
            (
                Arg::Is("art/logo.png"),
                "preview_pane kind=image binary=true pictures=2",
            ),
            (
                Arg::Is("art/mark.svg"),
                "preview_pane kind=image binary=false pictures=2",
            ),
        ],
        plain: "diff_row act=preview-unstaged ready=true",
    },
    Verb {
        name: "preview-staged",
        when: &[(
            Arg::OneOf(&["art/icon.png", "art/old.png"]),
            "preview_pane kind=image binary=true pictures=1",
        )],
        plain: "diff_row act=preview-staged ready=true",
    },
    // The same pane closed once its pictures were up: `was=image` says
    // they decoded before the close, `url=empty` that the pane let go of
    // both.
    Verb {
        name: "preview-close",
        when: &[],
        plain: "preview_close was=image kind= shown=false pictures=0 url=empty",
    },
    // Both sides have to be named on some row — on a file typed over,
    // both are removals, and dropping that half leaves the legend
    // explaining a distinction no row makes.
    Verb {
        name: "conflict-sides",
        when: &[],
        plain: "conflict_sides combined=true told=true both=true",
    },
    // Where the merge editor left the row. The shot waits for it to leave
    // the conflicts bucket (`AutoActDriver.treeBarrier`), which a row
    // taken anywhere else does too; `landed=staged` says the resolution
    // reached git (the seeded editor exits 0 and `trustExitCode` adds it).
    Verb {
        name: "open-mergetool",
        when: &[],
        plain: "tree_settled from=conflicts landed=staged",
    },
    // One side of a conflicted file taken: the row leaves the conflicts
    // bucket whichever side git was given, and where it lands tells them
    // apart — this branch's own side is HEAD's file, changed nowhere; the
    // other's is staged.
    Verb {
        name: "take-side-ours",
        when: &[],
        plain: "tree_settled from=conflicts landed= conflicts=3",
    },
    Verb {
        name: "take-side-theirs",
        when: &[],
        plain: "tree_settled from=conflicts landed=staged conflicts=3",
    },
    // Two rows chosen and one of them pressed: the run waits for the other
    // to leave its list, and the counts say what went with it — the two and
    // nothing else, out of two changed files and an untracked one with
    // three staged (`--preset dirty`; `c.txt` is in both lists, so it
    // lands staged either way).
    Verb {
        name: "stage-many-go",
        when: &[],
        plain: "tree_settled from=unstaged landed=staged conflicts=0 staged=4 unstaged=1",
    },
    Verb {
        name: "discard-many-go",
        when: &[],
        plain: "tree_settled from=unstaged landed=staged conflicts=0 staged=3 unstaged=1",
    },
    // The tick that re-asks the open file. Nothing moved during the run,
    // so the read answers with silence and `asked=true` (slot resolved,
    // pane owned the file, session took the read) is all this side can
    // claim. `loading=false`: a tick that put the pane into a click's
    // state would blank it once a poll (`RepoSession::refresh_diff`).
    Verb {
        name: "diff-tick",
        when: &[],
        plain: "diff_tick asked=true loading=false",
    },
    Verb {
        name: "line-tools",
        when: &[],
        plain: "diff_row act=line-tools ready=true",
    },
    // The first heading lit as under a pointer. `level=true`: its two
    // words stand on one baseline — one beside the hold mark, one alone,
    // each centred in the one seat both buttons are held to, and a row
    // sets its children by their tops. `caption=true`: so do the band's
    // caption and the path beside it, a label and a field, which a face
    // with leading (macOS) gives two boxes of different depths.
    // `stage=true`: and `Stage file`'s word beside them, a button set
    // by its middle in a band its words are lifted in.
    // `fits=true`: the two words' buttons stand inside their heading's
    // row — the hover wash covers the button, and no picture lights it.
    Verb {
        name: "hunk-tools",
        when: &[],
        plain: "hunk_tools level=true caption=true stage=true fits=true",
    },
    // A press on a gap's opener (the app's `DiffGapOpener`): the lines come
    // in outside the hunk pressed from, twenty a press where more are
    // hidden. Up, an empty heading stands over them and opens on
    // (`opened=` counts it); down, the footer goes on under them. On gaps'
    // `src/flow.rs`, 37 hidden over the first hunk open up to 17, and 43
    // between the two open down from the first hunk's footer to 23. On
    // manyhunks' `notes.txt` the five over the first hunk fit one press:
    // all of them, and no empty heading.
    Verb {
        name: "gap-up",
        when: &[(
            Arg::WithPreset("manyhunks"),
            "gap_open way=up pressed=true opened=5 left=0",
        )],
        plain: "gap_open way=up pressed=true opened=21 left=17",
    },
    Verb {
        name: "gap-down",
        when: &[],
        plain: "gap_open way=down pressed=true opened=20 left=23",
    },
    // A hand on the first heading's opener (`DiffGapOpener`) on gaps'
    // `src/flow.rs`: the wash is up and the heading's count awake, its field
    // a gap past the wash (`spaceXs`) and on the baseline of the heading's
    // `Discard hunk`, and a selection of it takes the two counts as they
    // read.
    Verb {
        name: "gap-hover",
        when: &[],
        plain: "gap_hover lit=true awake=true apart=4 level=0 copied=+1 -1",
    },
    // The text picked out of the rows. All four drag the same stretch,
    // from the head of the first line past the first removed one, so
    // `new=true removed=1` is the fixture saying the selection reached
    // both sides — without it the three below go green on an empty one.
    // `washed=` rides unjudged: it is what the picture is of.
    //
    // `door=`: the sheet the pane watches presses from must stand in
    // front of the list and the hand, which take every press on the pane
    // itself — behind them the diff gets the keyboard by wheel alone and
    // `Ctrl+C` has nothing to take. No run can press a key (verify-ui).
    Verb {
        name: "diff-select",
        when: &[],
        plain: "diff_pick door=true new=true removed=1",
    },
    // The plain copy leaves the removed line out. Read off the pad the
    // copy goes through (the clipboard does not answer a headless run),
    // as "does it hold the removed line" — a wrong four lines count to
    // four as well.
    Verb {
        name: "diff-copy",
        when: &[],
        plain: "diff_copy holdsRemoved=false",
    },
    // The card, for its words (the picture is overlay.png). `open=`: a
    // card that refused to open for having nothing in it frames like one
    // nobody asked for. `rows=3`: the two copy rows and the path card's
    // title — a selection that reached one side opens a card short of a
    // row that reads like a full one.
    Verb {
        name: "diff-menu",
        when: &[],
        plain: "diff_menu open=true rows=3",
    },
    // The path card off that menu (`CopyPathMenu`), over the same drag: the
    // diff's file, and the reference to the new file's lines the drag
    // holds — 6 to 9, the removed line's own number left out.
    Verb {
        name: "diff-path-card",
        when: &[],
        plain: "path_card opened=true rows=[Absolute path|File name=\"notes.txt\"\
                |Path from repository root=\"notes.txt\"|Reference=\"notes.txt:6-9\"]",
    },
    // The row named for the removed lines copies exactly them.
    Verb {
        name: "diff-copy-removed",
        when: &[],
        plain: "diff_copy_removed holdsRemoved=true",
    },
    // The blank right of a row's last character, entered through the
    // hand's own functions with pixels — the four above hand over byte
    // offsets and would pass whatever the pane made of a point.
    //
    //  - `quiet=true` — a drag that starts and ends out there selects
    //    nothing (a column walk counting past the line's end picks a
    //    place mid-line).
    //  - `clamped=true` — a drag from the row out there takes exactly the
    //    line, held against the row selected by number; without it
    //    `quiet=` passes a hand that stopped selecting.
    //  - `backwards=true` — the same drag from the blank onto the row
    //    (規約 §diff の中身をコピーする); refusing the press out there
    //    would pass `quiet=` by taking the gesture away.
    //  - `across=true` — from one row's head into the blank beside a
    //    later one, held against those rows read one at a time: the rows
    //    between are what a single-row drag cannot ask about.
    //  - `sent=true` — `quiet=` again with the code sent sideways, where
    //    an offset counted from the wrong place moves every press
    //    (`DiffCodeScroll.offset`).
    //
    // All are read off the pad the copy goes through
    // (`ClipboardHelper.lastCopied`). `rows=` rides beside them: lines
    // that all run past the pane leave no blank to press in.
    Verb {
        name: "diff-blank",
        when: &[],
        plain: "diff_blank quiet=true clamped=true backwards=true across=true sent=true",
    },
    // A double-click takes the word under the pointer, a drag behind it
    // grows word by word, and the blank past a line takes nothing — each
    // held against the words of the fixture's first added line, read off
    // the pad. Entered with pixels as `diff-blank` is, so a point is read
    // as the character it is over, not the nearest boundary.
    Verb {
        name: "diff-word",
        when: &[],
        plain: "diff_word word=true blank=true run=true",
    },
    // The diff read side by side (the app's `DiffRowDelegate`). `saved=` is
    // the choice read back off the store after the page reported its
    // layout; the tally after these two is the fixture's own shape.
    Verb {
        name: "diff-split",
        when: &[],
        plain: "diff_split split=true saved=true",
    },
    // A line named on each side puts out that side's mark only:
    // `crossed=false` catches a mark out on both.
    Verb {
        name: "split-tools",
        when: &[],
        plain: "split_tools left=true right=true crossed=false",
    },
    // A drag down each column copies that column's file: the old column's
    // copy already holds the removed line, the new column's offers it
    // across, and `agree=` says both mean the same line.
    Verb {
        name: "split-copy",
        when: &[],
        plain: "split_copy left=2 leftRemoved=0 right=2 rightRemoved=1 agree=true",
    },
    // The same text taken from the ground under the last row
    // (規約 §diff の中身をコピーする).
    //
    //  - `reach=9/9` — from every corner of that ground: pressing one
    //    point passes a hand that answers only there (as `details-sweep`).
    //  - `ground=true` — a file that fills the frame leaves no ground,
    //    and `reach=0/9` off it says nothing (`--preset dirty` の `b.txt`
    //    = 3 rows).
    //  - `ours=false` — a press on a hunk's heading stays the hunk's: it
    //    carries `Stage hunk` / `Discard hunk`.
    Verb {
        name: "diff-sweep",
        when: &[],
        plain: "diff_sweep reach=9/9 ground=true ours=false",
    },
    // The band above those rows, whose path is its one value. `all=` /
    // `hand=` as in verbs.md §面の掃き. `caret=`: `Ctrl+C` goes to whatever
    // holds the keyboard.
    Verb {
        name: "diff-band-sweep",
        when: &[],
        plain: "diff_band_sweep all=true caret=true hand=true cut=true",
    },
    // The bar down the list's side is drawn over the rows, so a hand
    // laid over them to the frame takes every press on the trough.
    //
    //  - `clear=true` — the hand ends where the bar begins, read off the
    //    two items; taking the strip out of `DiffTextSelect` turns it
    //    false.
    //  - `reach=true` — the hand still answers at its last pixel, so the
    //    strip came out of the bar's side and the code kept its width.
    //  - `out=true` — a diff that fits its frame has no bar, as for
    //    `diff-sweep` (`--preset manyhunks` の `notes.txt` = 320 rows).
    Verb {
        name: "diff-bar",
        when: &[],
        plain: "diff_bar out=true clear=true reach=true",
    },
    Verb {
        name: "stage-hunk",
        when: &[],
        plain: "diff_row act=stage-hunk ready=true",
    },
    // Over another git's index lock (`--preset stage-lock`): nothing staged,
    // and the bar says who stopped it and sends the reader to the log, as a
    // commit's does (デザイン規約 §答えの要らない報せ).
    Verb {
        name: "stage-line",
        when: &[(
            Arg::WithPreset("stage-lock"),
            "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
             said=Nothing was staged place=GIT COMMANDS \
             says=Another git process seems to be running — see GIT COMMANDS",
        )],
        plain: "diff_row act=stage-line ready=true",
    },
    // `at=` against `want=`: the place is kept only if the rebuilt list
    // came back to it. `room=` rides along because a diff that fits the
    // pane has no place to lose (`--preset manyhunks`).
    Verb {
        name: "keep-place",
        when: &[],
        plain: "diff_place at=400 want=400",
    },
    Verb {
        name: "discard-hunk",
        when: &[],
        plain: "diff_row act=discard-hunk ready=true",
    },
    Verb {
        name: "discard-hunk-go",
        when: &[],
        plain: "diff_row act=discard-hunk-go ready=true",
    },
    // The colours landing behind the rows, and the two things they leave
    // whole. `at=` is `scrollTo`'s number read back after the swap — 400
    // or the reader lost their place. `held=` is every row's width before
    // and after the colours: the rows are markup either way, so each must
    // agree, in the same reading (`DiffReach`).
    Verb {
        name: "colour-place",
        when: &[],
        plain: "colour_place coloured=true at=400 held=true",
    },
    // Judged on what only happens when there is somewhere to go: the bar
    // came out and the hand still carries the rows. A fixture whose lines
    // fit fails here (`--preset widelines` is the one that does not).
    Verb {
        name: "code-send",
        when: &[],
        plain: "code_send bar=true hand=true",
    },
    // Where that width comes from. `code-grow` is the pick corrected: a
    // line no record named, drawn further than those that were, reaches
    // the width once its row is laid out (`grew=`, `past=`), and keeps it
    // under the same row after a trip to the head and back — a reused
    // delegate would file it under the wrong row (`kept=`).
    //
    // `ends=`: sent to the far end with that row on screen, the frame's
    // right edge is the line's end. The other fields read a width against
    // a number worked out from it, so a reach running past every line
    // agrees with itself and shows only here.
    Verb {
        name: "code-grow",
        when: &[],
        plain: "code_grow grew=true past=true kept=true ends=true",
    },
    // The same file with its widest line written away: the place is kept
    // (`kept=`), the clamp width comes down (`shrank=`), and so does the
    // reach, where a latch would keep its largest (`narrower=`).
    Verb {
        name: "code-shrink",
        when: &[],
        plain: "code_shrink kept=true shrank=true narrower=true",
    },
    // Another file: the place goes (`dropped=`) and so does the width
    // (`narrower=`). `room=`: a file with nowhere sideways to go stands at
    // its left edge whatever the reach did.
    Verb {
        name: "code-swap",
        when: &[],
        plain: "code_swap dropped=true room=true narrower=true",
    },
    // A line staged from the diff, then the file moved from the list. The
    // picture is the last of three frames, so all three are read: the
    // rows shrank, came back, and the pane followed the file to the
    // staged side (`--preset manyhunks` has the one file).
    Verb {
        name: "line-back",
        when: &[],
        plain: "line_back back=true shrank=true followed=staged:notes.txt",
    },
    // Where the pane lands when the file under it is moved whole:
    // `shown=true` fails when the pane closes on the reader. The one
    // conflict marked resolved shows on no side until the status after the
    // press: the pane waits blank where it was, then lands on the staged
    // side.
    Verb {
        name: "diff-follow",
        when: &[(
            Arg::IsOn("conflicts:shared.txt", "conflict"),
            "diff_follow shown=true alone=true was=conflicts:shared.txt \
             pressed=conflicts:shared.txt/waiting landed=staged:shared.txt",
        )],
        plain: "diff_follow shown=true",
    },
    // Three lines staged one after another, each the moment the pane will
    // take it: the count catches a pane that stops after the first.
    Verb {
        name: "line-run",
        when: &[],
        plain: "line_run staged=3 want=3",
    },
    // Hunk after hunk staged until the file's side is empty, with no
    // neighbour to walk to: on the last press's own turn the pane is on the
    // file's staged side, never on the emptied side's `No changes to show`
    // — with the rows it had where the read on screen was the whole change
    // (`together`), blank and waiting where it holds the last hunk alone
    // (`apart`) — and the run ends on that side's own read, marks live.
    Verb {
        name: "hunk-run",
        when: &[
            (
                Arg::IsOn("together", "manyhunks"),
                "hunk_run form=together pressed_diff=staged:notes.txt pressed_same=true \
                 pressed_blank=false pressed_waiting=false pressed_nothing=false pressed_open=false \
                 landed=staged:notes.txt same=true open=true",
            ),
            (
                Arg::IsOn("apart", "manyhunks"),
                "hunk_run form=apart pressed_diff=staged:notes.txt pressed_same=false \
                 pressed_blank=true pressed_waiting=true pressed_nothing=false pressed_open=false \
                 landed=staged:notes.txt same=true open=true",
            ),
        ],
        plain: "hunk_run form=*",
    },
    // A bucket emptied from its own heading keeps that heading, both ways
    // round, so both headings are read back whichever way was pressed. On
    // `--preset dirty`, on the press's own turn (`pressed_*`), the rows the
    // row alone decides have moved — what is left is `c.txt`, changed on
    // both sides, and for the staged bucket a staged rename besides, by the
    // counts and by the bucket's own list alike — Commit waits on the
    // status (the app's `StageAhead::unseen`), which no longer holds it at
    // the end, and while the press is out both bands are down and silent
    // and every row's mark waits (`pressed_bands`, `pressed_marks_open`);
    // at the end the emptied band is down for having nothing to move, the
    // other live (`bands=`). With `b.txt`'s diff open, the pane goes on the
    // press's turn to where one status emptying the side takes it — its
    // neighbour `c.txt` is left to that status, and the press reaches it —
    // `b.txt`'s staged side, and stays there.
    Verb {
        name: "stage-all",
        when: &[
            (
                Arg::IsOn("b.txt", "dirty"),
                "wip_heads from=unstaged unstaged=true staged=true conflicts=false pressed_left=1 \
                 pressed_rows=1 pressed_unseen=true \
                 pressed_bands=unstaged:false/false,staged:false/false pressed_marks_open=false \
                 pressed_diff=staged:b.txt pressed_waiting=false unseen=false \
                 bands=unstaged:false/false,staged:true/true \
                 unstaged_count=0 staged_count=5 conflict_count=0 diff=staged:b.txt",
            ),
            (
                Arg::WithPreset("dirty"),
                "wip_heads from=unstaged unstaged=true staged=true conflicts=false pressed_left=1 \
                 pressed_rows=1 pressed_unseen=true \
                 pressed_bands=unstaged:false/false,staged:false/false pressed_marks_open=false \
                 unseen=false bands=unstaged:false/false,staged:true/true",
            ),
        ],
        plain: "wip_heads from=unstaged unstaged=true staged=true",
    },
    Verb {
        name: "unstage-all",
        when: &[(
            Arg::WithPreset("dirty"),
            "wip_heads from=staged unstaged=true staged=true conflicts=false pressed_left=2 \
             pressed_rows=2 pressed_unseen=true \
             pressed_bands=unstaged:false/false,staged:false/false pressed_marks_open=false \
             unseen=false bands=unstaged:true/true,staged:false/false",
        )],
        plain: "wip_heads from=staged unstaged=true staged=true",
    },
    // A row's `+` moves it at the press, ahead of git (the app's
    // `ops::StageAhead`), read in the lists themselves: on the press's own
    // turn, before any answer can be drained — the row staged, its own mark
    // and Commit waiting — and once the status after the write is drawn
    // (`shot_*`): still staged, its mark button and Commit live, nothing
    // out. On `b.txt` the file's open diff has gone on to the next file on
    // the press's own turn — the neighbour, which the press leaves alone —
    // and stays there (`RepoPage.followEmptySide`).
    Verb {
        name: "stage-ahead",
        when: &[(
            Arg::IsOn("b.txt", "dirty"),
            "stage_ahead pressed_staged=true pressed_unstaged=false pressed_out=true \
             pressed_mark_open=false pressed_commit_open=false shot_staged=true \
             shot_unstaged=false shot_out=false shot_mark_open=true shot_commit_open=true \
             shot_mark_button=true pressed_diff=unstaged:c.txt shot_diff=unstaged:c.txt \
             counts=3>4/4",
        )],
        plain: "stage_ahead pressed_staged=true pressed_unstaged=false pressed_out=true \
                pressed_mark_open=false pressed_commit_open=false shot_staged=true \
                shot_unstaged=false shot_out=false shot_mark_open=true shot_commit_open=true \
                shot_mark_button=true",
    },
    // Stage presses outrunning git land the open diff on each press's own
    // turn where the status after it will have it (`RepoPage.followEmptySide`,
    // `landAhead`). Every press is out at once (`out=`: pressed on one turn,
    // before any answer). Pressed one by one, the pane walks on at each press
    // — past `c.txt`, on both sides and left to the status — and the last
    // file's press takes it to that file's staged side; `b.txt` and its
    // neighbour pressed as one take it to `b.txt`'s staged side at the press.
    // Over another git's index lock (`--preset stage-lock`) every press is
    // refused: the rows come back, and the pane with the last one's, from
    // the staged side it went to back to the side it left (`followLanding`).
    Verb {
        name: "diff-walk",
        when: &[
            (
                Arg::IsOn("apart", "dirty"),
                "diff_walk form=apart out=3 \
                 walk=unstaged:c.txt>untracked:untracked.txt>staged:untracked.txt \
                 landed=staged:untracked.txt",
            ),
            (
                Arg::IsOn("apart", "stage-lock"),
                "diff_walk form=apart out=3 \
                 walk=unstaged:c.txt>untracked:untracked.txt>staged:untracked.txt \
                 landed=untracked:untracked.txt",
            ),
            (
                Arg::IsOn("together", "dirty"),
                "diff_walk form=together out=2 walk=staged:b.txt landed=staged:b.txt",
            ),
        ],
        plain: "diff_walk form=*",
    },
    // …with its `git add` held past the run (`verify-ui` gives this verb
    // `--slow-git`): the moved row's mark, out under the hand, down in the
    // muted ink with no tip, the band's `stash` down with a tip to give,
    // and Commit down saying why — the staging, though a summary is in the
    // box.
    Verb {
        name: "stage-held",
        when: &[],
        plain: "stage_held pressed_staged=true pressed_unstaged=false pressed_out=true \
                pressed_mark_open=false pressed_commit_open=false held_mark_button=false \
                held_mark_muted=true held_mark_tip=false \
                stash_live=false stash_tip=true commit_open=false why=Wait for the file list to update",
    },
    // …and HEAD's message edited in the details pane after the press: its
    // Save (`commit --amend`) waits the same way, in the same words.
    Verb {
        name: "stage-held-amend",
        when: &[],
        plain: "stage_held pressed_staged=true pressed_unstaged=false pressed_out=true \
                pressed_mark_open=false pressed_commit_open=false held_mark_button=false \
                held_mark_muted=true held_mark_tip=false \
                stash_live=false stash_tip=true save_enabled=false save_tip=true \
                why=Wait for the file list to update",
    },
    // …and refused by another git's lock, Commit pressed on the press's own
    // turn: it takes no press — the other rows' marks stay live — and once
    // the refusal is in, the row is back with its mark and Commit live, the
    // bar says nothing was staged, and no commit ran, read outside the tab's
    // books (the `git add` the lock turned down in the log, no `git commit`
    // there, HEAD where it stood).
    Verb {
        name: "stage-refused",
        when: &[],
        plain: "stage_refused pressed_staged=true pressed_unstaged=false pressed_out=true \
                pressed_mark_open=false pressed_commit_open=false commit_pressed=false \
                others_mark_open=true add_logged=true commit_ran=false head_kept=true \
                back_staged=false back_unstaged=true back_out=false back_mark_open=true \
                back_commit_open=true back_mark_button=true said=Nothing was staged",
    },
    // The conflicted heading stands only while git has something
    // unmerged, so resolving the whole bucket takes it away. `staged=`
    // says where the files went — `git add --all` would have emptied the
    // unstaged bucket with them. A resolve moves nothing ahead of git: no
    // press stands for it (`pressed_unseen=false`), and every conflict is
    // still there on the press's turn.
    Verb {
        name: "resolve-all",
        when: &[(
            Arg::WithPreset("conflict-kinds"),
            "wip_heads from=conflicts unstaged=true staged=true conflicts=false pressed_left=4 \
             pressed_rows=4 pressed_unseen=false",
        )],
        plain: "wip_heads from=conflicts unstaged=true staged=true conflicts=false",
    },
    // The line-ending card held by the hand inside it, and a line of its
    // file staged under it: the file stays marked in that bucket and its
    // mark says another count — the card says the new sentence.
    Verb {
        name: "eol-change",
        when: &[(
            Arg::Is("staged"),
            "eol_change bucket=staged card=true changed=true stale=false",
        )],
        plain: "eol_change bucket=unstaged card=true changed=true stale=false",
    },
    // The worktree's rows read again under the pane's hand by a status
    // read: the same row keeps the hand (lit, its card up with the new
    // count); another row brought there, or the bucket stepping down the
    // pane, past what the list can scroll back, is the rows moving under a
    // still hand as the read's — the card the hand is on the row of goes,
    // the hand is held, and the row under it lights at once, its card
    // waiting for the hand; the card the hand is inside stays where it
    // opened. How far the bucket steps is the pane's share-out, so whether
    // another row is under the hand after it is not this line's to say.
    Verb {
        name: "wip-reread",
        when: &[
            (
                Arg::Is("above"),
                "wip_reread how=above card=false still=true lit=true changed=false moved_lit=true after_card=true",
            ),
            (
                Arg::Is("inside"),
                "wip_reread how=inside card=true still=true lit=false changed=false placed=true",
            ),
            (
                Arg::Is("staged"),
                "wip_reread how=staged card=false still=true",
            ),
            (Arg::Is("gone"), "wip_reread how=gone card=false still=true"),
            (
                Arg::Is("fixed"),
                "wip_reread how=fixed card=false still=false lit=true",
            ),
        ],
        plain: "wip_reread how=same card=true still=false lit=true changed=true",
    },
];
