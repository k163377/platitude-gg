//! Presets at the size and shape the panes have to survive: the walls a
//! ref and a path stop at, and repositories too large to show whole.

use super::repo::{DemoRepo, file_url};

/// Bytes a ref's last component may have: a loose ref is written as
/// `<name>.lock` against a 255-byte filename, so Linux stops at 250. NTFS
/// allows more, but a ref only Windows can spell is one Linux cannot check
/// out, so the smaller wall is the shared one.
const REF_WALL: usize = 250;
/// Bytes a file name here may have: the component limit is 255 on both,
/// but a file's whole path, worktree and all, has to fit Windows'
/// MAX_PATH under the throwaway folder (`crate::temp::root`).
const PATH_ROOM: usize = 120;

/// `head`, then kanji until the whole is exactly `bytes` long, so the last
/// character ends on the wall and anything that slices by byte index cuts
/// it in half (rules-refs/core.md「`&str` をバイト長で切らない」).
fn to_the_byte(head: &str, bytes: usize) -> String {
    const FILL: [char; 5] = ['長', 'い', '名', '前', 'の'];
    let mut s = String::from(head);
    let mut i = 0;
    while s.len() + 3 <= bytes {
        s.push(FILL[i % FILL.len()]);
        i += 1;
    }
    while s.len() < bytes {
        s.push('x');
    }
    s
}

/// A paragraph somebody pasted, in both scripts, at least `bytes` long.
/// git puts no wall in front of a subject, a body, an author name or a
/// URL, so "the limit" here is the worst thing a person plausibly does.
pub(crate) fn pasted(bytes: usize) -> String {
    let unit = "この行は長い日本語の文章で、折り返しと省略の両方を試すために置いてある。 \
                And an English clause rides along so the run of Latin text is measured too. ";
    let mut s = String::new();
    while s.len() < bytes {
        s.push_str(unit);
    }
    s.push_str("終端");
    s
}

/// A release message long enough that no pane shows it whole (the app's
/// `MessageEditor` / `DescriptionBox`). Written out, not
/// repeated: a repeated sentence says nothing about how a real message
/// wraps, and real ones arrive both wrapped at 72 columns and as one long
/// line.
const LONG_MESSAGE: &str = "\
refactor: move the whole store behind one interface

Every reader of the store used to reach into it its own way: some took a
lock and walked the map, some asked the index and then went back for the
row, and two of them cached what they found. That was fine while there
was one writer and nothing to invalidate, and it stopped being fine the
moment the background walk started landing rows while a pane was reading
them.

So the store has an interface now, and nothing outside it knows how the rows are held. What that costs is a hop through a trait object on every read; what it buys is that invalidation happens in one place, and that the next change to how rows are stored touches one file rather than eleven — this paragraph is one long line on purpose, the way a pasted one arrives, so the box is seen wrapping text that nobody wrapped for it.

The parts worth knowing about:

- Readers take a snapshot, not a lock. A snapshot is cheap (it clones a
  handle, not the rows) and it never blocks the writer, so a pane that
  is halfway through drawing cannot stall the walk that feeds it.
- Writes go through one method, which is also where the notification is
  raised. There is no way left to change a row without saying so.
- The two caches are gone. Both existed to skip a lookup that is now a
  vector index, and both had a way to go stale that nobody had noticed
  because the tests seeded them in order.
- The index is built once per batch instead of once per row. On the
  reference repository that is the difference between 40ms and 3ms, and
  it is the only reason this is worth doing at all rather than leaving
  the interface for later.

読み手が増えるたびに同じ罠を踏み直していたので、入口を 1 つにまとめた。
ここから先の変更は、行の持ち方を変えても呼ぶ側に出ない。逆に言えば、
この 1 ファイルの外に置き場所を作った時点で同じ話が戻ってくる。

What is deliberately not in here: the on-disk format is untouched, the
walk still produces rows in the same order, and nothing about how the
panes ask for a range has changed. Those are three separate arguments
and this commit is already the wrong size for having any of them in it.
";

/// Where the bulk of one commit lands, and how many files each place
/// takes — several directories, since a tree of one folder is not a tree.
const SPRAWL: [(&str, usize, &str); 6] = [
    ("src/core", 18, "rs"),
    ("src/ui", 14, "rs"),
    ("src/net", 9, "rs"),
    ("tests", 16, "rs"),
    ("docs", 12, "md"),
    ("assets/icons", 11, "svg"),
];

const SPREAD_COMMITS: usize = 40;
const SPREAD_FILES: usize = 3;

/// A history where every commit touches its own handful of files: the one
/// shape in which a choice overflows both of the lists sharing its pane,
/// commits and files (`DetailsPane.qml`). `deep` cannot
/// stand in (it writes the same blob every time, so its commits change
/// nothing), nor can `long` (its files are in one commit).
pub(super) fn spread(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit("README.md", "# spread\n", "docs: start the readme")?;
    for n in 0..SPREAD_COMMITS {
        for f in 0..SPREAD_FILES {
            repo.write(
                &format!("src/part_{n:02}/file_{f}.rs"),
                &format!("// part {n:02}, file {f}\n"),
            )?;
        }
        repo.git(&["add", "--all"])?;
        repo.git(&["commit", "-m", &format!("feat: the work of part {n:02}")])?;
    }
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    Ok(())
}

/// One commit whose message and file list both run past any pane, and a
/// working tree with dozens of changes of its own: the state the
/// description box's grip, the CHANGES list and the WIP list are read in.
pub(super) fn long(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA repository with more in every commit than fits on screen.\n",
        "docs: start the readme",
    )?;
    repo.commit("src/core/store.rs", "// the store\n", "feat: add the store")?;
    repo.commit(
        "src/ui/pane.rs",
        "// a pane that reads the store\n",
        "feat: add a pane that reads it",
    )?;

    // Pushed before the big commit goes on top, so a remote answers and
    // sending the big commit can still be tried here.
    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;

    for (dir, count, ext) in SPRAWL {
        for i in 0..count {
            repo.write(
                &format!("{dir}/part_{i:02}.{ext}"),
                &format!("// {dir} part {i:02}, before the rewrite\n"),
            )?;
        }
    }
    repo.git(&["add", "--all"])?;
    repo.git(&["commit", "-m", LONG_MESSAGE])?;

    for (dir, count, ext) in SPRAWL {
        for i in (0..count).step_by(4).flat_map(|s| [s, s + 1, s + 2]) {
            if i >= count {
                continue;
            }
            repo.write(
                &format!("{dir}/part_{i:02}.{ext}"),
                &format!("// {dir} part {i:02}, after the rewrite\n\n// and a second thought\n"),
            )?;
        }
    }
    for i in 0..8 {
        repo.write(
            &format!("src/core/sketch_{i:02}.rs"),
            &format!("// sketch {i:02}, not added yet\n"),
        )?;
    }
    std::fs::remove_file(repo.work.join("src/net/part_08.rs"))
        .map_err(|e| format!("removing src/net/part_08.rs: {e}"))?;
    repo.git(&["mv", "docs/part_00.md", "docs/renamed.md"])?;
    Ok(())
}

/// Lines the file carries, and how far apart its changes sit: git keeps
/// three lines of context either side, so changes fewer than eight lines
/// apart merge into one hunk.
const HUNK_LINES: usize = 320;
const HUNK_STEP: usize = 16;

fn notes(changed: bool) -> String {
    let mut s = String::new();
    for i in 0..HUNK_LINES {
        if changed && i % HUNK_STEP == HUNK_STEP / 2 {
            s.push_str(&format!("{i:03}: reworded while reading down the file\n"));
        } else {
            s.push_str(&format!("{i:03}: a line of notes nobody has touched\n"));
        }
    }
    s
}

/// One unstaged file with twenty hunks: more diff than window, so a reader
/// has a place in it, and enough left after a partial write to come back
/// to (`keep-place`).
///
/// Plain text on purpose: colours would swap the rows a second time and
/// take the view back to the top after the restore — that is
/// `colour-place`'s own fixture (`coloured`).
pub(super) fn manyhunks(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nA file too long to read at one sitting.\n",
        "docs: start the readme",
    )?;
    repo.commit("notes.txt", &notes(false), "docs: write the notes down")?;
    repo.write("notes.txt", &notes(true))?;
    Ok(())
}

/// How long `gaps`' file is, and the two lines it changes: git's three
/// lines of context leave 37 hidden over the first hunk, 43 between the
/// two and 26 after the last — more than one press opens (the app's
/// `reveal::STEP`, 20) in each, so every opener a gap can show stands.
const GAPS_LINES: usize = 120;
const GAPS_CHANGED: [usize; 2] = [41, 91];

/// One unstaged `.rs` file changed in two places far apart, so its diff
/// has a gap over, between and after its hunks (`gap-up`, `gap-down`), and
/// the lines opened in them take colours.
pub(super) fn gaps(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nTwo changes far apart in one file.\n",
        "docs: start the readme",
    )?;
    repo.commit("src/flow.rs", &flow(false), "feat: write the flow down")?;
    repo.write("src/flow.rs", &flow(true))?;
    Ok(())
}

/// `digits`' files: each one's last line and the lines it changes, so its
/// diff's line numbers run 1, 2, 3 and 4 digits wide. Past one digit, the
/// shape is `gaps`' — hidden lines over, between and after the hunks, more
/// than one press opens in each (27 / 23 / 35): one digit holds two lines
/// hidden at most, either side of one hunk.
const DIGITS_FILES: [(&str, usize, [usize; 2]); 4] = [
    ("src/d1.rs", 9, [5, 5]),
    ("src/d2.rs", 99, [31, 61]),
    ("src/d3.rs", 199, [131, 161]),
    ("src/d4.rs", 1099, [1031, 1061]),
];

/// Four unstaged `.rs` files whose diffs' line numbers run 1, 2, 3 and 4
/// digits wide, each with gaps to open: the gutter, the gap openers in it
/// and the hunk heading after them, at every width a number takes.
pub(super) fn digits(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nOne change set at four widths of line number.\n",
        "docs: start the readme",
    )?;
    for (path, last, changed) in DIGITS_FILES {
        repo.commit(
            path,
            &numbered_steps(last, &changed, false),
            "feat: write the steps down",
        )?;
    }
    for (path, last, changed) in DIGITS_FILES {
        repo.write(path, &numbered_steps(last, &changed, true))?;
    }
    Ok(())
}

/// Lines 1 to `last`, one step a line, the `changed` ones rewritten when
/// `changed_now`.
fn numbered_steps(last: usize, changed: &[usize], changed_now: bool) -> String {
    let mut out = String::new();
    for no in 1..=last {
        let op = if changed_now && changed.contains(&no) {
            "*"
        } else {
            "+"
        };
        out.push_str(&format!(
            "pub fn step_{no:04}(load: u32) -> u32 {{ load {op} {no} }}\n"
        ));
    }
    out
}

fn flow(changed: bool) -> String {
    let mut out = String::from("//! The flow, one step a line.\n\n");
    for no in 3..=GAPS_LINES {
        let op = if changed && GAPS_CHANGED.contains(&no) {
            "*"
        } else {
            "+"
        };
        out.push_str(&format!(
            "pub fn step_{no:03}(load: u32) -> u32 {{ load {op} {no} }}\n"
        ));
    }
    out
}

/// How wide the lines of `widelines` run: past any pane at any window
/// size.
const WIDE_COLUMNS: usize = 400;

/// One unstaged file whose lines run far past the pane, so the diff has
/// somewhere sideways to go (`code-send`). Both sides are wide: a short
/// old side would leave its row half empty once the new one is sent out
/// of frame.
pub(super) fn widelines(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nLines nobody meant to be read at one sitting.\n",
        "docs: start the readme",
    )?;
    repo.commit("wide.txt", &wide("kept"), "docs: write the wide lines down")?;
    repo.write("wide.txt", &wide("torn"))?;
    Ok(())
}

/// The changed word sits at the front, so the diff is readable without
/// being sent sideways. ASCII throughout, so a column is a character.
/// As long as it is wide: the hand that sends the code sideways also
/// carries the rows up and down.
fn wide(word: &str) -> String {
    let mut out = String::new();
    for i in 0..HUNK_LINES {
        let said = if i % HUNK_STEP == HUNK_STEP / 2 {
            word
        } else {
            "kept"
        };
        let mut line = format!("{i:03}: {said} ");
        while line.len() < WIDE_COLUMNS {
            line.push_str("the line goes on ");
        }
        line.truncate(WIDE_COLUMNS);
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Two unstaged files of lines a column is not a character in.
///
/// `columns.txt` carries full-width glyphs: the row counts one as two
/// columns (`encode::columns::step_of`), but a Latin-only mono family
/// hands it to a fallback that advances one em (Windows: charW 8px against
/// 13px). Three short lines place the wash — nothing wide, a change behind
/// wide glyphs, a wide change behind more — then a block past the pane on
/// wide glyphs alone, for how far the diff reaches
/// (`encode::widest_lines`), which ASCII-only `widelines` cannot ask.
///
/// `marks.txt` carries the other kinds, on lines short enough that the
/// blank right of each is inside the pane (`diff-blank`).
pub(super) fn widechars(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nLines a column is not a character in.\n",
        "docs: start the readme",
    )?;
    repo.commit(
        "columns.txt",
        &format!(
            "plain kept plain\n日本語 kept 日本語\n日本語の中の日本語 kept\n{}",
            wide_run("kept")
        ),
        "docs: write the wide lines down",
    )?;
    repo.commit("marks.txt", &marks("kept"), "docs: write the marks down")?;
    repo.write(
        "columns.txt",
        &format!(
            "plain torn plain\n日本語 torn 日本語\n日本語の中の英単語 kept\n{}",
            wide_run("torn")
        ),
    )?;
    repo.write("marks.txt", &marks("torn"))?;
    Ok(())
}

/// Each line ends where a walk of columns misplaces it: a tab is four
/// columns and one character, a combining mark a character with no
/// advance, an astral glyph one character and two of the units a place is
/// counted in, a full-width glyph two columns and whatever the fallback
/// advances. The last line runs past the pane, so one run can ask the
/// same questions after a send.
fn marks(word: &str) -> String {
    format!(
        "plain {word} plain\n\
         \tindented {word} after a tab\n\
         {word} and then spaces   \n\
         日本語 {word} 日本語\n\
         e\u{301}e\u{301}e\u{301}e\u{301} {word} e\u{301}e\u{301}\n\
         \u{1f600} {word} \u{1f600}\u{1f600}\n\
         \t日本語\te\u{301} {word} \u{1f600}\t全角\n\
         {word} far: {}\n",
        "日本語の中の日本語".repeat(30)
    )
}

/// Glyphs per wide line of `widechars`, and how many lines: past any pane
/// even at one em a glyph, and deep enough that the rows have somewhere
/// down to go (`code-send`).
const WIDE_GLYPHS: usize = 300;
const WIDE_ROWS: usize = 40;
/// One line in every this many changed — often enough that the hunks run
/// together into one block taller than the pane.
const WIDE_TORN: usize = 4;

/// The changed word at the front, as in `wide`. Both sides carry the same
/// glyphs, so neither reaches further than the other.
fn wide_run(word: &str) -> String {
    let mut out = String::new();
    for i in 0..WIDE_ROWS {
        let said = if i % WIDE_TORN == WIDE_TORN / 2 {
            word
        } else {
            "kept"
        };
        let mut line = format!("{i:03}:{said}:");
        while line.chars().count() < WIDE_GLYPHS {
            line.push_str("日本語の中の日本語");
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// How long the coloured file is and how often it changes: long enough
/// that the colours land a read behind the rows (the gap `colour-place`
/// is about), with more diff than window.
const COLOURED_LINES: usize = 1200;
const COLOURED_STEP: usize = 20;

/// One unstaged file the highlighter has rules for, so the colours arrive
/// after the rows and rewrite every one (`DiffModel::repaint_rows`) — what
/// `colour-place` reads a place and a width across. It has to stay `.rs`:
/// text with no rules is never repainted. Every line carries a keyword, a
/// string and a number, so the repainted rows are markup, not the same
/// characters.
pub(super) fn coloured(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nColours land a read behind the rows they are for.\n",
        "docs: start the readme",
    )?;
    repo.commit("src/steps.rs", &steps("kept"), "feat: write the steps down")?;
    repo.write("src/steps.rs", &steps("torn"))?;
    Ok(())
}

fn steps(word: &str) -> String {
    let mut out = String::from("//! Steps, one per line, for the colours to be laid over.\n\n");
    for i in 0..COLOURED_LINES {
        let said = if i % COLOURED_STEP == COLOURED_STEP / 2 {
            word
        } else {
            "kept"
        };
        out.push_str(&format!(
            "pub fn step_{i:04}(name: &str) -> usize {{ let {said} = \"step {i:04}\"; \
             name.len() + {i} }}\n"
        ));
    }
    out
}

/// A letter and a combining mark: two columns to a walk of the text, one
/// advance to the font — a disagreement between the column ranking and
/// the drawn width that survives a headless run (offscreen draws a wide
/// glyph at exactly the two advances the walk counts).
const OVER_COUNTED: &str = "e\u{0301}";

/// The shape of `late.txt`: marked lines and marks per line, the width of
/// the one line nothing picks, the file's length and where that line sits.
///
/// Eight marked lines fill the pick: the model hands over the longest
/// eight lines by column count (`encode::columns`), and each changed line
/// enters both of its sides, so the deep line is never among them.
const LATE_MARKED_LINES: usize = 8;
const LATE_MARKS: usize = 400;
const LATE_COLUMNS: usize = 700;
const LATE_LINES: usize = 180;
const LATE_DEEP: usize = 176;
/// One line in every this many of the rest changed: enough hunks that the
/// deep line is well past the foot of the pane when the file opens.
const LATE_STEP: usize = 8;

/// Three unstaged files about where a diff's width comes from.
///
/// `late.txt` is the one the pick gets wrong: its eight widest lines by
/// column count are combining pairs, drawn at half what the walk counted,
/// and the line really drawn furthest is plain ASCII at the foot of the
/// file — laid out by no row until the reader goes down to it
/// (`code-grow`).
///
/// `top.txt` adds one very wide line at the head, where a partial write
/// reaches it without a pointer (`DiffPane.firstChangedLine`), over lines
/// wide enough that taking it away leaves somewhere to go (`code-shrink`).
///
/// `plain.txt` is narrower than both and still past the pane, so a reader
/// moved over to it from the middle of another is put back at its left
/// edge with somewhere still to go (`code-swap`).
pub(super) fn widelate(repo: &mut DemoRepo) -> Result<(), String> {
    repo.commit(
        "README.md",
        "# demo\n\nThe line drawn furthest is not the one a column count picks.\n",
        "docs: start the readme",
    )?;
    repo.commit("late.txt", &late("kept"), "docs: write the late lines down")?;
    repo.commit(
        "plain.txt",
        &plain("kept"),
        "docs: write the plain lines down",
    )?;
    repo.commit("top.txt", &top(false), "docs: write the top lines down")?;
    repo.write("late.txt", &late("torn"))?;
    repo.write("plain.txt", &plain("torn"))?;
    repo.write("top.txt", &top(true))?;
    Ok(())
}

fn late(word: &str) -> String {
    let mut out = String::new();
    for i in 0..LATE_LINES {
        let marked = i < LATE_MARKED_LINES;
        let deep = i == LATE_DEEP;
        let said = if marked || deep || i % LATE_STEP == LATE_STEP / 2 {
            word
        } else {
            "kept"
        };
        let line = if marked {
            format!("{i:03}: {said} {}", OVER_COUNTED.repeat(LATE_MARKS))
        } else if deep {
            format!("{i:03}: {said} {}", "0".repeat(LATE_COLUMNS))
        } else {
            format!("{i:03}: {said} a line of notes nobody sends anywhere")
        };
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Widths of `top.txt`'s lines and of the one added over them, and its
/// length. The added line is several times the rest, so removing it is a
/// visible change; the rest still runs past the pane, so "the place was
/// kept" is a claim.
const TOP_COLUMNS: usize = 600;
const TOP_ADDED: usize = 1600;
const TOP_LINES: usize = 60;
const TOP_STEP: usize = 8;

/// Written as an insertion, not a rewrite: a rewrite puts the removal
/// first, and a partial write without a pointer aims at the first changed
/// row of the first hunk.
fn top(changed: bool) -> String {
    let mut out = String::new();
    if changed {
        out.push_str(&format!(
            "the widest line here: {}\n",
            "0".repeat(TOP_ADDED)
        ));
    }
    for i in 0..TOP_LINES {
        let said = if changed && i % TOP_STEP == TOP_STEP / 2 {
            "torn"
        } else {
            "kept"
        };
        out.push_str(&format!("{i:03}: {said} {}\n", "0".repeat(TOP_COLUMNS)));
    }
    out
}

/// How wide `plain.txt` runs and how long it is: far short of the other
/// two, yet past the pane even at the container mono font's narrower
/// advance (at 200 columns `code-swap` left 746px spare on Windows but 427
/// in the container; 280 puts the difference back).
const PLAIN_COLUMNS: usize = 280;
const PLAIN_LINES: usize = 40;
const PLAIN_STEP: usize = 4;

fn plain(word: &str) -> String {
    let mut out = String::new();
    for i in 0..PLAIN_LINES {
        let said = if i % PLAIN_STEP == PLAIN_STEP / 2 {
            word
        } else {
            "kept"
        };
        out.push_str(&format!("{i:03}: {said} {}\n", "0".repeat(PLAIN_COLUMNS)));
    }
    out
}

/// One file under a path wider than any pane, committed and then changed:
/// the flat views middle-elide its row and the tree views elide the
/// compacted folder chain — both states the row's hover answers
/// (`path-tip`, with and without `-tree`). The dirty tree fixes the graph
/// shape: row 0 is WIP, row 1 the commit holding the file.
pub(super) fn longpaths(repo: &mut DemoRepo) -> Result<(), String> {
    // Made up: no such path exists in this repository.
    const FAR: &str =
        "crates/platitude-core/src/session/integration/support/fixtures/refs_join_snapshot.rs";
    repo.commit(
        FAR,
        "// kept far down the tree\n",
        "feat: keep a fixture far down the tree",
    )?;
    repo.write(FAR, "// kept far down the tree\n// and changed\n")?;
    Ok(())
}

/// Every string the UI shows at both ends of what git allows, all with
/// Japanese: one character everywhere, and the long end on the walls
/// above.
pub(super) fn edges(repo: &mut DemoRepo) -> Result<(), String> {
    let wall_branch = to_the_byte("b", REF_WALL);
    let wall_tag = to_the_byte("t", REF_WALL);
    let wall_file = to_the_byte("f", PATH_ROOM);
    let long_author = format!("{} <{}@example.com>", pasted(200), to_the_byte("m", 60));

    repo.commit(
        "README.md",
        "# 端\n\nちょうど端の値だけを集めたリポジトリ。\n",
        "docs: 端の値を集める",
    )?;

    repo.commit("q", "x\n", "日")?;
    // git takes a commit with no message at all and reads it back empty.
    repo.git(&["commit", "--allow-empty", "--allow-empty-message", "-m", ""])?;
    repo.git(&["commit", "--allow-empty", "--author=日 <あ>", "-m", "一"])?;

    // Longer than any pane is tall, so pulling the description box open
    // reaches the bound the pull stops at (the app's `DescriptionBox`).
    let long_subject = pasted(2000);
    let long_body = format!(
        "{}\n\n{}\n\nCo-authored-by: {} <{}@example.com>\n",
        pasted(2000),
        pasted(3000),
        pasted(120),
        to_the_byte("c", 40)
    );
    repo.write(&wall_file, "端の名前のファイル\n")?;
    repo.git(&["add", "--", &wall_file])?;
    repo.git(&["commit", "-m", &long_subject, "-m", &long_body])?;

    repo.commit(
        "第一階層/第二階層/第三階層/第四階層/深い場所のファイル.txt",
        "deep\n",
        "feat: 深い階層にファイルを置く",
    )?;
    repo.commit("名前に 空白 が入る.txt", "space\n", "feat: 空白入りの名前")?;

    repo.git(&[
        "commit",
        "--allow-empty",
        &format!("--author={long_author}"),
        "-m",
        "chore: 著者名が段落のコミット",
    ])?;

    // The one-character branch is non-ASCII on purpose.
    repo.git(&["branch", "あ"])?;
    repo.git(&["branch", &wall_branch])?;
    repo.git(&["tag", "x"])?;
    repo.git(&["tag", "-a", &wall_tag, "-m", &pasted(300)])?;

    repo.add_origin()?;
    repo.git(&["push", "--set-upstream", "origin", "main"])?;
    repo.git(&["push", "origin", "あ", "x"])?;

    // The wall-length tag drifts from the long-named remote's copy: pushed,
    // then moved here. A drift, because a remote-only tag is either
    // brought down by auto-follow or on no row
    // (デザイン規約 §グラフ行のダブルクリック「タグの在処もブランチと同じ 2 軸で読ませる」).
    // The remote has to answer: `fetch --prune --all` walks every remote,
    // so one unreachable URL fails every fetch verb here. Its name sits at
    // the wall because a remote's name is a ref component too.
    let long_remote = to_the_byte("r", REF_WALL);
    let bare = repo.root.join("long.git");
    std::fs::create_dir_all(&bare).map_err(|e| e.to_string())?;
    repo.git_at(&bare.clone(), &["init", "--bare", "-b", "main"])?;
    let long_remote_url = file_url(&bare);
    repo.git(&["remote", "add", &long_remote, &long_remote_url])?;
    repo.git(&["push", &long_remote, "main", &wall_tag])?;
    repo.git(&[
        "commit",
        "--allow-empty",
        "-m",
        "chore: タグを動かす前の一手",
    ])?;
    repo.git(&["tag", "--force", &wall_tag])?;

    repo.write("q", "x\nstashed\n")?;
    repo.git(&["stash", "push", "-m", "日"])?;
    repo.write("q", "x\nstashed again\n")?;
    repo.git(&["stash", "push", "-m", &pasted(400)])?;

    repo.write(&wall_file, "端の名前のファイル\n編集した行\n")?;
    repo.git(&["add", "--", &wall_file])?;
    repo.write("名前に 空白 が入る.txt", "space\n編集\n")?;
    repo.write(&to_the_byte("u", PATH_ROOM), "untracked\n")?;
    repo.write("z", "")?;
    Ok(())
}
