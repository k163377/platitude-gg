//! A placement one part works out is not written again by the parts that
//! use it (.claude/rules-refs/app-ui.md「部品が決める置き方を呼び手が書き直さ
//! ない」): written twice, the two part the day either changes, and the
//! slip shows only where they meet.
//!
//! * A `CodeGround` declaration binds none of `x`, `y`, `width`, `height`
//!   or `anchors` of its own: the ground works its box out from the word it
//!   is handed (`CodeGround.qml`).
//! * A list's fold step and inset are `NavColumns`' (`nav/NavColumns.qml`):
//!   no other file multiplies a fold depth ([`DEPTHS`]), or writes the
//!   inset's sum ([`INSETS`]) — nor a row's seat with its gap, or a mark box
//!   less the seat ([`SEAT_SUMS`]), from the tokens or from the columns' own
//!   names — nor reads the inset or the step past `rowAt`.
//! * A ground is drawn by the parts `CodeGround.qml` names
//!   ([`GROUND_HOLDERS`]): no other file declares one.
//! * A baseline is turned into the capitals' or the `+`'s middle by the
//!   word face (`WordFace.drawnCapitalTop`, `signTop`) or by a mark handed
//!   the words' size and baseline: no other file reads the middles
//!   ([`MIDDLES`]), the `+`'s box they are worked from or the font table's
//!   capitals, or halves the capitals as drawn, but the marks that place
//!   themselves ([`MIDDLE_READERS`]).
//! * A drawn mark's line is a token's or the words' stem: no canvas sets
//!   its `lineWidth` to a number.
//! * A command's closed word spacing is `WordFace.commandSpacing`
//!   (`face/WordFace.qml`): no other file binds a `wordSpacing` to a token
//!   or to a number past 0.
//!
//! Read as tokens, comments and string literals taken out first, never line
//! by line: a member can follow a `{` or a `;` on its line, and a value runs
//! on over a line break where its line ends on an operator or the next one
//! opens with one, and stops at a `;` — QML's own parser also runs a line on
//! before a `(` or a `[`, which no binding here opens a line with. What the
//! reading cannot tell for sure passes: a call's result multiplied
//! (`NavColumns.rowAt(depth) * 2`), a height that is named a depth
//! (`fanDepth`), a depth a condition reads.

use std::path::Path;

/// The product's QML.
const PRODUCT: &str = "crates/platitude-app/src/ui";
/// The one file that writes a list's columns, from the product's root.
const COLUMNS: &str = "nav/NavColumns.qml";
/// The one file that writes a command's word spacing.
const FACE: &str = "face/WordFace.qml";
/// The part that works its own box out.
const GROUND: &str = "CodeGround";
/// What that part works out, which no declaration of it binds.
const WORKED_OUT: [&str; 5] = ["x", "y", "width", "height", "anchors"];
/// The names a list's fold depth goes by: a row's, and the one a model gives
/// the row the head stands on. Other names that end in `Depth` are heights
/// (`ActionButton.foldedDepth`, `stackDepth`, `fanDepth`). A menu's loop over
/// its folders counts a `depth` too (`OpsBranchMenu`), which nothing
/// multiplies: multiplied, it would read as a fold step.
const DEPTHS: [&str; 2] = ["depth", "headDepth"];
/// The inset's sum, written from the tokens or from the columns' names.
const INSETS: [&str; 2] = [
    "Theme.spaceXs + Theme.iconSm - Theme.iconXs",
    "NavColumns.headAt + NavColumns.headSeat - NavColumns.seat",
];
/// A row's seat with its gap — where its words begin — and a mark box less
/// the seat — what centres the box on it — written from the tokens or from
/// the columns' names: `NavColumns.toWords` and `markHang` say them.
const SEAT_SUMS: [&str; 6] = [
    "Theme.iconXs + Theme.spaceXs",
    "Theme.spaceXs + Theme.iconXs",
    "Theme.iconSm - Theme.iconXs",
    "NavColumns.seat + NavColumns.seatGap",
    "NavColumns.seatGap + NavColumns.seat",
    "NavColumns.markBox - NavColumns.seat",
];
/// What a list's rows read only through `NavColumns.rowAt`.
const ROW_PARTS: [&str; 2] = ["NavColumns.inset", "NavColumns.step"];
/// The files that draw a code ground, from the product's root: the parts
/// `CodeGround.qml`'s head names.
const GROUND_HOLDERS: [&str; 6] = [
    "ActionButtonLabel.qml",
    "AppMenuItem.qml",
    "CardText.qml",
    "CodeChip.qml",
    "NameRun.qml",
    "OpExitRow.qml",
];
/// The middles a baseline is turned into: the capitals', measured and as
/// drawn, and the face's own `+`'s.
const MIDDLES: [&str; 3] = [
    "WordFace.capitalMiddle",
    "WordFace.drawnCapitalMiddle",
    "WordFace.signMiddle",
];
/// The marks that place themselves from the words' size and baseline, and
/// read a middle to do it, from the product's root.
const MIDDLE_READERS: [&str; 3] = ["DotMark.qml", "NavIcon.qml", "RecoverMark.qml"];
/// The `+`'s box the sign's middle is worked from.
const PLUS: &str = "WordFace.plus";
/// The capitals as drawn, which halved are their middle.
const CAPITALS: &str = "WordFace.capitalsAt";
/// The word face's own directory, which defines the middles.
const FACE_DIR: &str = "face/";
/// Where a failing line sends its reader.
pub(super) const RULE: &str =
    ".claude/rules-refs/app-ui.md「部品が決める置き方を呼び手が書き直さない」";

/// One failure per placement written again, and how many product files
/// were read.
pub(super) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let product = root.join(PRODUCT);
    let mut files = Vec::new();
    super::collect(&product, &mut files)?;
    files.sort();
    files.retain(|path| path.extension().is_some_and(|e| e == "qml"));
    let mut failures = Vec::new();
    for path in &files {
        let shown = super::relative(&product, path);
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let code = super::without_comments_and_strings(&text);
        let read = tokens(&code);
        for (line, member) in grounds_placed(&read) {
            failures.push(format!(
                "{PRODUCT}/{shown}:{line}: a `{GROUND}` given its `{member}` — the ground works its \
                 box out from the word it is handed (`wordStart` / `wordEnd` / `seatStart`, \
                 `wordBaseline`, `use`), and placed again here the two part when either changes \
                 ({RULE})"
            ));
        }
        if shown != COLUMNS {
            for line in steps_written(&read) {
                failures.push(format!(
                    "{PRODUCT}/{shown}:{line}: a list's fold step or inset written again — read \
                     `NavColumns.rowAt(depth)`, where every list's columns are decided once ({RULE})"
                ));
            }
        }
        if shown != FACE {
            for line in spacings_written(&read) {
                failures.push(format!(
                    "{PRODUCT}/{shown}:{line}: a word spacing bound to a token or a number — a \
                     command's closed spacing is `WordFace.commandSpacing` ({RULE})"
                ));
            }
        }
        if shown != COLUMNS {
            for line in seats_written(&read) {
                failures.push(format!(
                    "{PRODUCT}/{shown}:{line}: a list's seat with its gap, or its mark box less the \
                     seat, written out, or its inset or fold step read past `rowAt` — read \
                     `NavColumns` (`toWords`, `markHang`, `rowAt(depth)`), where every list's columns \
                     are decided once ({RULE})"
                ));
            }
        }
        if !GROUND_HOLDERS.contains(&shown.as_str()) {
            for line in grounds_declared(&read) {
                failures.push(format!(
                    "{PRODUCT}/{shown}:{line}: a `{GROUND}` declared by a part that is none of its \
                     holders — a code word wears its ground through `CodeChip` (or `NameRun`, \
                     `CardText`), which works out where the word starts, ends and stands ({RULE})"
                ));
            }
        }
        if !shown.starts_with(FACE_DIR) && !MIDDLE_READERS.contains(&shown.as_str()) {
            for line in middles_read(&read) {
                failures.push(format!(
                    "{PRODUCT}/{shown}:{line}: a baseline turned into the capitals' or the `+`'s middle \
                     by hand — hand the baseline, the size and the box to \
                     `WordFace.drawnCapitalTop` / `signTop`, or a mark its `size` and `wordBase` \
                     ({RULE})"
                ));
            }
        }
        for line in strokes_written(&read) {
            failures.push(format!(
                "{PRODUCT}/{shown}:{line}: a drawn mark's line set to a number — draw at \
                 `Metrics.iconStroke`, or the words' stem a set mark takes (`NavIcon.pen`) ({RULE})"
            ));
        }
    }
    Ok((failures, files.len()))
}

/// What a piece of code is, read off text with its comments and string
/// literals taken out.
#[derive(Debug, Clone, PartialEq)]
enum Kind {
    /// A name with its members, the dots joining them: `row.depth`,
    /// `NavColumns.rowAt`.
    Name(String),
    /// A number literal's value; NaN for a spelling this does not read.
    Number(f64),
    /// A string literal, its contents gone.
    Text,
    /// A line break.
    Break,
    /// Any other character: a bracket, a `:`, an operator's.
    Mark(char),
}

/// A piece of code and the line it stands on.
#[derive(Debug, Clone, PartialEq)]
struct Token {
    kind: Kind,
    line: usize,
}

/// The code as tokens.
fn tokens(code: &str) -> Vec<Token> {
    let chars: Vec<char> = code.chars().collect();
    let mut out = Vec::new();
    let mut line = 1;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let start = i;
        let kind = if c == '\n' {
            i += 1;
            Kind::Break
        } else if c.is_whitespace() {
            i += 1;
            continue;
        } else if matches!(c, '"' | '\'' | '`') {
            i += 1;
            let at = line;
            while i < chars.len() && chars[i] != c {
                line += usize::from(chars[i] == '\n');
                i += 1;
            }
            i += 1;
            out.push(Token {
                kind: Kind::Text,
                line: at,
            });
            continue;
        } else if c.is_ascii_digit()
            || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
        {
            let radix = c == '0' && chars.get(i + 1).is_some_and(|x| "xXoObB".contains(*x));
            while i < chars.len()
                && (chars[i].is_alphanumeric()
                    || matches!(chars[i], '.' | '_')
                    || (!radix
                        && matches!(chars[i], '+' | '-')
                        && matches!(chars[i - 1], 'e' | 'E')))
            {
                i += 1;
            }
            Kind::Number(number(&chars[start..i].iter().collect::<String>()))
        } else if starts_name(c) {
            while i < chars.len()
                && (is_name(chars[i])
                    || (chars[i] == '.' && chars.get(i + 1).copied().is_some_and(starts_name)))
            {
                i += 1;
            }
            Kind::Name(chars[start..i].iter().collect())
        } else {
            i += 1;
            Kind::Mark(c)
        };
        out.push(Token { kind, line });
        if c == '\n' {
            line += 1;
        }
    }
    out
}

fn starts_name(c: char) -> bool {
    c.is_alphabetic() || matches!(c, '_' | '$')
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$')
}

/// A name's last member: `depth` of `row.depth`.
fn last(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// The nearest token before `at` that is not a line break.
fn before(tokens: &[Token], at: usize) -> Option<usize> {
    (0..at).rev().find(|&i| tokens[i].kind != Kind::Break)
}

/// The nearest token after `at` that is not a line break.
fn after(tokens: &[Token], at: usize) -> Option<usize> {
    (at + 1..tokens.len()).find(|&i| tokens[i].kind != Kind::Break)
}

/// Whether the code runs on over the line break at `at`: its line ends on an
/// operator (a value not begun yet ends on its `:`), or the next line opens
/// with one — or with the `{` of the declaration its line began.
fn runs_on(tokens: &[Token], at: usize) -> bool {
    let ends = before(tokens, at)
        .is_some_and(|i| matches!(tokens[i].kind, Kind::Mark(c) if "+-*/%?:&|^<>=.,".contains(c)));
    let opens = after(tokens, at)
        .is_some_and(|i| matches!(tokens[i].kind, Kind::Mark(c) if "+-*/%?:&|^<>=.{".contains(c)));
    ends || opens
}

/// Where the value that starts at `from` ends: at a `;` or `,` of its own
/// depth, at the bracket that closes the one it stands in, or at the first
/// line break past its first token that it does not run on over.
fn value_end(tokens: &[Token], from: usize) -> usize {
    let mut depth = 0usize;
    let mut started = false;
    for (i, token) in tokens.iter().enumerate().skip(from) {
        match token.kind {
            Kind::Mark('(' | '[' | '{') => depth += 1,
            Kind::Mark(')' | ']' | '}') => {
                if depth == 0 {
                    return i;
                }
                depth -= 1;
            }
            Kind::Mark(';' | ',') if depth == 0 => return i,
            Kind::Break if depth == 0 && started && !runs_on(tokens, i) => return i,
            _ => {}
        }
        started |= token.kind != Kind::Break;
    }
    tokens.len()
}

/// The bracket that closes the one opened at `open`.
fn closing(tokens: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, token) in tokens.iter().enumerate().skip(open) {
        match token.kind {
            Kind::Mark('(' | '[' | '{') => depth += 1,
            Kind::Mark(')' | ']' | '}') => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The bracket that opens the one closed at `close`.
fn opening(tokens: &[Token], close: usize) -> Option<usize> {
    let mut depth = 0usize;
    for i in (0..=close).rev() {
        match tokens[i].kind {
            Kind::Mark(')' | ']' | '}') => depth += 1,
            Kind::Mark('(' | '[' | '{') => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// What a `{` opened: an object, and whether it is a ground; or a group, a
/// block or a literal, whose insides are no object's statements. A `(` and
/// a `[` count as the second.
#[derive(Clone, Copy, PartialEq)]
enum Opened {
    Object { ground: bool },
    Other,
}

/// The line and the member of each `x` / `y` / `width` / `height` /
/// `anchors` a `CodeGround` declaration binds of its own: the head of one of
/// its statements, after its `{`, a `;` or a line break its statement ends
/// at. What an object, a group or a block inside it holds is not the ground.
fn grounds_placed(tokens: &[Token]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut open: Vec<Opened> = Vec::new();
    // Whether the next token heads a statement of the innermost object (the
    // file's top level is one).
    let mut heads = true;
    // The type the statement in hand declares, for its `{`: `Behavior on x {`.
    let mut declares: Option<String> = None;
    for (i, token) in tokens.iter().enumerate() {
        let in_object = matches!(open.last(), None | Some(Opened::Object { .. }));
        match &token.kind {
            Kind::Break if in_object && !runs_on(tokens, i) => {
                heads = true;
                declares = None;
            }
            Kind::Mark(';') if in_object => {
                heads = true;
                declares = None;
            }
            Kind::Name(name) if heads && in_object => {
                heads = false;
                let next = tokens.get(i + 1).map(|t| &t.kind);
                let typed = last(name).starts_with(char::is_uppercase);
                let member = matches!(next, Some(Kind::Mark(':')))
                    || (matches!(next, Some(Kind::Mark('{'))) && !typed);
                if member {
                    let head = name.split('.').next().unwrap_or(name);
                    if open.last() == Some(&Opened::Object { ground: true })
                        && WORKED_OUT.contains(&head)
                    {
                        found.push((token.line, name.clone()));
                    }
                } else if typed {
                    declares = Some(name.clone());
                }
            }
            Kind::Mark('{') => {
                let typed = declares.take().or_else(|| {
                    before(tokens, i).and_then(|at| match &tokens[at].kind {
                        Kind::Name(name) if last(name).starts_with(char::is_uppercase) => {
                            Some(name.clone())
                        }
                        _ => None,
                    })
                });
                let opened = match typed {
                    Some(name) => Opened::Object {
                        ground: last(&name) == GROUND,
                    },
                    None => Opened::Other,
                };
                heads = matches!(opened, Opened::Object { .. });
                open.push(opened);
            }
            Kind::Mark('(' | '[') => {
                heads = false;
                open.push(Opened::Other);
            }
            Kind::Mark(')' | ']' | '}') => {
                open.pop();
            }
            _ => heads = false,
        }
    }
    found
}

/// The lines that multiply a list's fold depth ([`DEPTHS`]), or write the
/// inset's sum ([`INSETS`]).
fn steps_written(tokens: &[Token]) -> Vec<usize> {
    let mut found: Vec<usize> = tokens
        .iter()
        .enumerate()
        .filter(|(at, token)| {
            token.kind == Kind::Mark('*') && (depth_before(tokens, *at) || depth_after(tokens, *at))
        })
        .map(|(_, token)| token.line)
        .collect();
    found.extend(sums_found(tokens, &INSETS));
    found.sort_unstable();
    found.dedup();
    found
}

/// Whether `name` is a list's fold depth.
fn names_depth(name: &str) -> bool {
    DEPTHS.contains(&last(name))
}

/// Words that stand before a bracket without calling it.
const KEYWORDS: [&str; 6] = ["return", "typeof", "void", "in", "of", "case"];

/// Whether the operand that ends before the `*` at `at` is a fold depth: a
/// name, or a bracketed group that holds one as its own operand. A call's
/// result is what the callee made of its arguments.
fn depth_before(tokens: &[Token], at: usize) -> bool {
    let Some(end) = before(tokens, at) else {
        return false;
    };
    match &tokens[end].kind {
        Kind::Name(name) => names_depth(name),
        Kind::Mark(')') => opening(tokens, end).is_some_and(|open| {
            let called = open > 0
                && matches!(&tokens[open - 1].kind, Kind::Name(name) if !KEYWORDS.contains(&name.as_str()));
            !called && group_holds_depth(&tokens[open + 1..end])
        }),
        _ => false,
    }
}

/// Whether the operand that starts past the `*` at `at` is a fold depth —
/// past an assignment's `=` (`*=`) and a sign.
fn depth_after(tokens: &[Token], at: usize) -> bool {
    let Some(start) = (at + 1..tokens.len())
        .find(|&i| !matches!(tokens[i].kind, Kind::Break | Kind::Mark('=' | '-' | '+')))
    else {
        return false;
    };
    match &tokens[start].kind {
        Kind::Name(name) => {
            names_depth(name)
                && !matches!(
                    tokens.get(start + 1).map(|t| &t.kind),
                    Some(Kind::Mark('(' | '['))
                )
        }
        Kind::Mark('(') => {
            closing(tokens, start).is_some_and(|end| group_holds_depth(&tokens[start + 1..end]))
        }
        _ => false,
    }
}

/// Whether a group's insides hold a fold depth as an operand of their own:
/// not inside a bracket of their own, not called, and not read by a
/// condition — a ternary's group is its answers ([`answers`]), and one that
/// compares answers a truth (`(row.depth > 0) * 2`).
fn group_holds_depth(inside: &[Token]) -> bool {
    let answered = answers(inside);
    if answered.len() > 1 {
        return answered.into_iter().any(group_holds_depth);
    }
    if compares(inside) {
        return false;
    }
    let mut level = 0usize;
    for (i, token) in inside.iter().enumerate() {
        match &token.kind {
            Kind::Mark('(' | '[' | '{') => level += 1,
            Kind::Mark(')' | ']' | '}') => level = level.saturating_sub(1),
            Kind::Name(name)
                if level == 0
                    && names_depth(name)
                    && !matches!(
                        inside.get(i + 1).map(|t| &t.kind),
                        Some(Kind::Mark('(' | '['))
                    ) =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Whether a group's insides compare at their own level (`<`, `>`, `==`,
/// `!=` and their kin): their value is a truth. An arrow's `=>` is no
/// comparison.
fn compares(inside: &[Token]) -> bool {
    let mut level = 0usize;
    for (i, token) in inside.iter().enumerate() {
        let prior = i.checked_sub(1).map(|p| &inside[p].kind);
        match token.kind {
            Kind::Mark('(' | '[' | '{') => level += 1,
            Kind::Mark(')' | ']' | '}') => level = level.saturating_sub(1),
            Kind::Mark('<') if level == 0 => return true,
            Kind::Mark('>') if level == 0 && prior != Some(&Kind::Mark('=')) => return true,
            Kind::Mark('=') if level == 0 && matches!(prior, Some(Kind::Mark('=' | '!'))) => {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// The lines one of `sums` starts on, read token by token over line breaks:
/// a name matched whole, so a longer one never passes for it.
fn sums_found(tokens: &[Token], sums: &[&str]) -> Vec<usize> {
    let code: Vec<&Token> = tokens
        .iter()
        .filter(|token| token.kind != Kind::Break)
        .collect();
    let mut found: Vec<usize> = sums
        .iter()
        .flat_map(|sum| {
            let wanted: Vec<Kind> = self::tokens(sum)
                .into_iter()
                .map(|token| token.kind)
                .collect();
            code.windows(wanted.len())
                .filter(|run| {
                    run.iter()
                        .zip(&wanted)
                        .all(|(token, kind)| token.kind == *kind)
                })
                .map(|run| run[0].line)
                .collect::<Vec<_>>()
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// The lines that write a row's seat with its gap or a mark box less the
/// seat ([`SEAT_SUMS`]), or read the inset or the fold step themselves
/// ([`ROW_PARTS`]).
fn seats_written(tokens: &[Token]) -> Vec<usize> {
    let mut found = sums_found(tokens, &SEAT_SUMS);
    found.extend(tokens.iter().filter_map(|token| match &token.kind {
        Kind::Name(name) if ROW_PARTS.contains(&name.as_str()) => Some(token.line),
        _ => None,
    }));
    found.sort_unstable();
    found.dedup();
    found
}

/// The lines a `CodeGround` is declared on: the type's name before a `{`.
fn grounds_declared(tokens: &[Token]) -> Vec<usize> {
    tokens
        .iter()
        .enumerate()
        .filter(|(at, token)| {
            matches!(&token.kind, Kind::Name(name) if last(name) == GROUND)
                && after(tokens, *at).is_some_and(|next| tokens[next].kind == Kind::Mark('{'))
        })
        .map(|(_, token)| token.line)
        .collect()
}

/// The lines that read a middle a baseline is turned into ([`MIDDLES`]), the
/// `+`'s box it is worked from ([`PLUS`]) or the font table's capitals
/// (`capitalHeight`), or halve the capitals as drawn ([`CAPITALS`]).
fn middles_read(tokens: &[Token]) -> Vec<usize> {
    let mut found: Vec<usize> = tokens
        .iter()
        .enumerate()
        .filter(|(at, token)| match &token.kind {
            Kind::Name(name) => {
                MIDDLES.contains(&name.as_str())
                    || last(name) == "capitalHeight"
                    || name == PLUS
                    || name.starts_with(&format!("{PLUS}."))
                    || (name == CAPITALS && halved(tokens, *at))
            }
            _ => false,
        })
        .map(|(_, token)| token.line)
        .collect();
    found.dedup();
    found
}

/// Whether the call named at `at` is divided by 2: `capitalsAt(s) / 2`.
fn halved(tokens: &[Token], at: usize) -> bool {
    let Some(open) = after(tokens, at).filter(|&i| tokens[i].kind == Kind::Mark('(')) else {
        return false;
    };
    let Some(slash) = closing(tokens, open).and_then(|close| after(tokens, close)) else {
        return false;
    };
    tokens[slash].kind == Kind::Mark('/')
        && after(tokens, slash).is_some_and(|two| tokens[two].kind == Kind::Number(2.0))
}

/// The lines that set a canvas's `lineWidth` to a number and nothing else.
fn strokes_written(tokens: &[Token]) -> Vec<usize> {
    tokens
        .iter()
        .enumerate()
        .filter(|(at, token)| {
            matches!(&token.kind, Kind::Name(name) if last(name) == "lineWidth")
                && matches!(tokens.get(at + 1).map(|t| &t.kind), Some(Kind::Mark('=')))
                && matches!(tokens.get(at + 2).map(|t| &t.kind), Some(Kind::Number(_)))
                && tokens
                    .get(at + 3)
                    .is_none_or(|t| matches!(t.kind, Kind::Break | Kind::Mark(';' | '}' | ')')))
        })
        .map(|(_, token)| token.line)
        .collect()
}

/// A JavaScript number as spelled: decimal with its exponent, or hex,
/// octal or binary after its `0x` / `0o` / `0b`, `_` between digits. NaN
/// for what is none of those.
fn number(spelled: &str) -> f64 {
    let digits = spelled.replace('_', "");
    let radix = match digits.get(..2) {
        Some("0x" | "0X") => 16,
        Some("0o" | "0O") => 8,
        Some("0b" | "0B") => 2,
        _ => return digits.parse().unwrap_or(f64::NAN),
    };
    u64::from_str_radix(&digits[2..], radix).map_or(f64::NAN, |n| n as f64)
}

/// The lines of each `wordSpacing` bound — an object's member, a group's, a
/// literal's key — or assigned in a function's body to a value that writes a
/// `Theme` token or a number past 0. A read of one standing before a
/// ternary's `:` binds nothing, and one compared (`==`, `!=`, `<=`) assigns
/// nothing. What a value writes is what it answers ([`answers`]): a
/// ternary's condition answers nothing, however it reads the size or counts
/// the words (`size === Theme.fontMd ? WordFace.commandSpacing : 0`), and an
/// answer is a spelled spacing only where it is made of numbers and `Theme`
/// tokens alone ([`spelled_spacing`]) — anything else read in it (a face's
/// spacing, a call, another value) is not certain, and passes.
fn spacings_written(tokens: &[Token]) -> Vec<usize> {
    let mut found = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        let Kind::Name(name) = &token.kind else {
            continue;
        };
        // A name opening a line is a key, unless the line before ends on an
        // operator its value runs on past (`wide ?`).
        let keyed = i == 0
            || matches!(
                tokens[i - 1].kind,
                Kind::Name(_) | Kind::Mark('{' | ';' | ',')
            )
            || (tokens[i - 1].kind == Kind::Break
                && !before(tokens, i - 1).is_some_and(
                    |b| matches!(tokens[b].kind, Kind::Mark(c) if "+-*/%?:&|^<>=.".contains(c)),
                ));
        let next = |k: usize| tokens.get(i + k).map(|t| &t.kind);
        let bound = keyed && next(1) == Some(&Kind::Mark(':'));
        let assigned = next(1) == Some(&Kind::Mark('=')) && next(2) != Some(&Kind::Mark('='));
        if last(name) != "wordSpacing" || !(bound || assigned) {
            continue;
        }
        let value = &tokens[i + 2..value_end(tokens, i + 2)];
        if answers(value).into_iter().any(spelled_spacing) {
            found.push(token.line);
        }
    }
    found
}

/// What `value` can answer: itself, or each answer of a ternary's two
/// branches, nested ternaries taken apart — in brackets too — never its
/// condition. A `?` beside another `?` or a `.` is `??` or `?.`, no
/// ternary's.
fn answers(value: &[Token]) -> Vec<&[Token]> {
    let start = value.iter().position(|t| t.kind != Kind::Break);
    let end = value.iter().rposition(|t| t.kind != Kind::Break);
    let (Some(start), Some(end)) = (start, end) else {
        return vec![value];
    };
    let value = &value[start..=end];
    if value[0].kind == Kind::Mark('(') && closing(value, 0) == Some(value.len() - 1) {
        return answers(&value[1..value.len() - 1]);
    }
    let ternary = |at: usize| {
        value[at].kind == Kind::Mark('?')
            && !matches!(
                value.get(at + 1).map(|t| &t.kind),
                Some(Kind::Mark('?' | '.'))
            )
            && (at == 0 || value[at - 1].kind != Kind::Mark('?'))
    };
    let mut depth = 0usize;
    let mut asked = None;
    for (at, token) in value.iter().enumerate() {
        match token.kind {
            Kind::Mark('(' | '[' | '{') => depth += 1,
            Kind::Mark(')' | ']' | '}') => depth = depth.saturating_sub(1),
            _ if depth == 0 && ternary(at) => {
                asked = Some(at);
                break;
            }
            _ => {}
        }
    }
    let Some(asked) = asked else {
        return vec![value];
    };
    // The `:` that closes this `?`: past the `?`s of the ternaries nested in
    // the first branch, each closed by a `:` of its own.
    let mut open = 0usize;
    depth = 0;
    for at in asked + 1..value.len() {
        match value[at].kind {
            Kind::Mark('(' | '[' | '{') => depth += 1,
            Kind::Mark(')' | ']' | '}') => depth = depth.saturating_sub(1),
            _ if depth == 0 && ternary(at) => open += 1,
            Kind::Mark(':') if depth == 0 && open > 0 => open -= 1,
            Kind::Mark(':') if depth == 0 => {
                let mut found = answers(&value[asked + 1..at]);
                found.extend(answers(&value[at + 1..]));
                return found;
            }
            _ => {}
        }
    }
    vec![&value[asked + 1..]]
}

/// Whether `answer` spells a spacing of its own: numbers and tokens (`Theme`,
/// `Metrics`) and the arithmetic between them, nothing else, with a token or
/// a number past 0 among them.
fn spelled_spacing(answer: &[Token]) -> bool {
    let mut spells = false;
    for token in answer {
        match &token.kind {
            Kind::Name(name) if matches!(name.split('.').next(), Some("Theme" | "Metrics")) => {
                spells = true;
            }
            Kind::Number(number) if number.is_nan() => return false,
            Kind::Number(number) => spells |= *number != 0.0,
            Kind::Mark('+' | '-' | '*' | '/' | '(' | ')') | Kind::Break => {}
            _ => return false,
        }
    }
    spells
}

#[cfg(test)]
mod tests {
    use super::{
        Token, grounds_declared, grounds_placed, middles_read, seats_written, spacings_written,
        steps_written, strokes_written, tokens,
    };

    fn read(text: &str) -> (String, Vec<Token>) {
        let code = super::super::without_comments_and_strings(text);
        let read = tokens(&code);
        (code, read)
    }

    fn placed(text: &str) -> Vec<(usize, String)> {
        grounds_placed(&read(text).1)
    }

    fn stepped(text: &str) -> Vec<usize> {
        steps_written(&read(text).1)
    }

    fn spaced(text: &str) -> Vec<usize> {
        spacings_written(&read(text).1)
    }

    fn seated(text: &str) -> Vec<usize> {
        seats_written(&read(text).1)
    }

    #[test]
    fn a_seat_with_its_gap_or_a_box_less_the_seat_or_the_inset_read_is_found() {
        let written = "Item {\n    x: Theme.spaceXs + Theme.iconXs + Theme.spaceXs\n    \
                       y: m.seatX - (Theme.iconSm\n        - Theme.iconXs) / 2\n    \
                       z: NavColumns.inset + 2\n    width: NavColumns.step * 3\n}\n";
        assert_eq!(seated(written), [2, 3, 5, 6]);
    }

    #[test]
    fn a_seat_sum_ending_its_line_or_spelled_in_the_columns_names_is_found() {
        let written = "Item {\n    x: Theme.iconXs + Theme.spaceXs\n    y: 0\n    \
                       z: NavColumns.rowAt(0) + NavColumns.seat\n        + NavColumns.seatGap\n    \
                       width: m.seatX - (NavColumns.markBox - NavColumns.seat) / 2\n}\n";
        assert_eq!(seated(written), [2, 4, 6]);
    }

    #[test]
    fn the_columns_read_through_their_own_names_pass() {
        let read = "Item {\n    x: NavColumns.rowAt(0) + NavColumns.toWords\n    \
                    y: m.seatX - NavColumns.markHang\n    width: NavColumns.markBox\n    \
                    height: Theme.iconXsTall + Theme.spaceXs\n    \
                    z: Theme.spaceXs + Theme.iconXsTall\n    \
                    // Theme.iconXs + Theme.spaceXs\n}\n";
        assert_eq!(seated(read), Vec::<usize>::new());
    }

    #[test]
    fn a_ground_declared_is_found_wherever_it_stands() {
        let declared = "Item {\n    CodeGround {\n        wordStart: 0\n    }\n    Loader {\n        \
                        sourceComponent: CodeGround { wordStart: 0 }\n    }\n    \
                        property Item g: null\n    // CodeGround {}\n}\n";
        assert_eq!(grounds_declared(&read(declared).1), [2, 6]);
    }

    #[test]
    fn a_middle_or_the_font_table_s_capitals_read_is_found_and_the_conversions_pass() {
        let text = "Item {\n    y: Math.round(b - WordFace.capitalMiddle(s) - h / 2)\n    \
                    z: b - WordFace.signMiddle(s)\n    width: metrics.capitalHeight\n    \
                    height: WordFace.drawnCapitalTop(b, s, h) + WordFace.signTop(b, s, h)\n    \
                    x: (WordFace.plus.y + WordFace.plus.height / 2) * s\n    \
                    m: a - WordFace.capitalsAt(f.pixelSize)\n        / 2\n    \
                    n: WordFace.capitalsAt(s) + 2 * air\n}\n";
        assert_eq!(middles_read(&read(text).1), [2, 3, 4, 6, 7]);
    }

    #[test]
    fn a_line_set_to_a_number_is_found_and_one_set_to_a_token_or_compared_passes() {
        let text = "Canvas {\n    onPaint: {\n        c.lineWidth = 1.5\n        c.lineWidth = 2; \
                    c.stroke()\n        c.lineWidth = Metrics.iconStroke\n        \
                    c.lineWidth = 1.5 * k\n        if (c.lineWidth == 1) c.stroke()\n    }\n}\n";
        assert_eq!(strokes_written(&read(text).1), [3, 4]);
    }

    #[test]
    fn a_ground_given_its_box_is_found() {
        let found = placed(
            "Item {\n    CodeGround {\n        x: 2\n        width: 10\n        anchors.fill: parent\n        \
             anchors { left: parent.left }\n        y: 1\n        height: 3\n    }\n}\n",
        );
        let members: Vec<&str> = found.iter().map(|(_, member)| member.as_str()).collect();
        assert_eq!(
            members,
            ["x", "width", "anchors.fill", "anchors", "y", "height"]
        );
        assert_eq!(found[0].0, 3);
    }

    #[test]
    fn a_ground_given_its_box_beside_its_brace_or_after_another_member_is_found() {
        assert_eq!(
            placed("Item {\n    CodeGround { x: 2; wordStart: a }\n}\n"),
            [(2, "x".to_owned())]
        );
        assert_eq!(
            placed("Item {\n    CodeGround {\n        wordStart: a; width: 10\n    }\n}\n"),
            [(3, "width".to_owned())]
        );
        assert_eq!(
            placed("Loader {\n    sourceComponent: CodeGround { wordStart: 0; y: 1 }\n}\n"),
            [(2, "y".to_owned())]
        );
    }

    #[test]
    fn a_ground_handed_its_word_passes_and_its_insides_are_not_the_ground() {
        let handed = "Item {\n    CodeGround {\n        z: -1\n        wordStart: label.x\n        \
                      wordEnd: label.x\n            + label.width\n        visible: true\n        \
                      cutRuler: TextMetrics {\n            x: 4\n        }\n        \
                      onUseChanged: { const box = { x: 1 }; width = 2 }\n        \
                      Behavior on x { NumberAnimation {} }\n    }\n    Rectangle {\n        x: 3\n    }\n}\n";
        assert_eq!(placed(handed), Vec::<(usize, String)>::new());
        let named = "Item {\n    // CodeGround { x: 1 }\n    property string s: \"CodeGround {\\n x: 1\"\n}\n";
        assert_eq!(placed(named), Vec::<(usize, String)>::new());
    }

    #[test]
    fn a_depth_multiplied_or_the_inset_written_is_found() {
        let written = "Item {\n    x: row.depth * Theme.iconSm / 2\n    y: (m.depth ?? 0) * 6\n    \
                       z: 6 * pin.branchesModel.headDepth\n    \
                       width: Theme.spaceXs + Theme.iconSm - Theme.iconXs\n}\n";
        assert_eq!(stepped(written), [2, 3, 4, 5]);
    }

    #[test]
    fn a_depth_multiplied_or_the_inset_written_over_a_line_break_is_found() {
        let written = "Item {\n    x: row.depth\n       * Theme.iconSm / 2\n    y: 6 *\n       model.depth\n    \
                       width: Theme.spaceXs + Theme.iconSm\n           - Theme.iconXs\n    \
                       height: NavColumns.headAt + NavColumns.headSeat - NavColumns.seat\n    \
                       z: Theme.spaceXs + Theme.iconSm - Theme.iconXsTall\n}\n";
        assert_eq!(stepped(written), [3, 4, 6, 8]);
    }

    #[test]
    fn a_height_named_a_depth_and_a_call_s_result_multiplied_pass() {
        let other = "Item {\n    readonly property real fanDepth: stack.sheets.length * stack.drop\n    \
                     readonly property real fanDepthMax: 2 * stack.fanRoom\n    \
                     height: stack.fanDepth * 2\n    \
                     x: NavColumns.rowAt(item.depth) * 2\n    y: 2 * NavColumns.rowAt(row.depth)\n    \
                     z: (NavColumns.rowAt(row.depth) - 1) * 2\n    \
                     width: (Theme.iconSm - Theme.iconXs) / 2\n}\n";
        assert_eq!(stepped(other), Vec::<usize>::new());
    }

    #[test]
    fn a_spacing_bound_to_a_token_or_a_number_is_found() {
        let written = "Item {\n    font.wordSpacing: -Theme.spaceXs\n    wordSpacing: -4\n    \
                       f: Qt.font({ family: x, wordSpacing: 2 })\n    font.wordSpacing:\n        -Theme.spaceXs\n    \
                       font { wordSpacing: 3 }\n    font.wordSpacing: code\n        ? -Theme.spaceXs : 0\n}\n";
        assert_eq!(spaced(written), [2, 3, 4, 5, 7, 8]);
    }

    #[test]
    fn a_number_is_read_however_it_is_spelled() {
        for (spelled, value) in [
            ("4", 4.0),
            ("0x4", 4.0),
            ("0b100", 4.0),
            ("0o4", 4.0),
            ("1e-3", 0.001),
            ("2E+1", 20.0),
            ("1_000", 1000.0),
            (".5", 0.5),
            ("0x0", 0.0),
        ] {
            assert_eq!(super::number(spelled), value, "{spelled}");
        }
        let written = "Item {\n    font.wordSpacing: 0x4\n    wordSpacing: 1e-3\n    font.wordSpacing: 0x0\n}\n";
        assert_eq!(spaced(written), [2, 3]);
    }

    #[test]
    fn a_depth_a_condition_reads_passes_and_one_it_answers_is_found() {
        let read = "Item {\n    x: (row.depth > 0 ? Theme.spaceXs : 0) * 2\n    \
                    y: 2 * (row.depth === 0 ? Theme.iconSm : Theme.iconXs)\n    \
                    z: (row.depth > 0) * Theme.iconSm\n    width: (rows.map(r => r.depth)) * 2\n}\n";
        assert_eq!(stepped(read), Vec::<usize>::new());
        let written = "Item {\n    x: (wide ? row.depth : 0) * 2\n    y: 2 * (row.depth > 0 ? row.depth : 1)\n}\n";
        assert_eq!(stepped(written), [2, 3]);
    }

    #[test]
    fn a_spacing_spelled_in_metrics_is_found_and_a_value_run_on_past_a_question_passes() {
        assert_eq!(
            spaced("Item {\n    font.wordSpacing: -Metrics.shakeReach\n}\n"),
            [2]
        );
        assert_eq!(
            spaced("Item {\n    width: wide ?\n        wordSpacing : 4\n}\n"),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn a_spacing_assigned_a_token_or_a_number_is_found() {
        let written = "Item {\n    function cut() {\n        label.font.wordSpacing = -Theme.spaceXs\n        \
                       font.wordSpacing = 2; font.pixelSize = 12\n        wordSpacing =\n            \
                       Theme.spaceXs\n    }\n}\n";
        assert_eq!(spaced(written), [3, 4, 5]);
    }

    #[test]
    fn a_spacing_compared_or_given_the_face_s_passes() {
        let read = "Item {\n    function cut() {\n        if (label.font.wordSpacing == 0) return\n        \
                    if (font.wordSpacing === Theme.spaceXs || font.wordSpacing != 2) return\n        \
                    ok = label.wordSpacing <= 3\n        label.font.wordSpacing = WordFace.commandSpacing\n    \
                    }\n}\n";
        assert_eq!(spaced(read), Vec::<usize>::new());
    }

    #[test]
    fn a_spacing_chosen_by_a_condition_on_the_size_or_the_words_passes() {
        let read = "Item {\n    font.wordSpacing: words.length > 1 ? WordFace.commandSpacing : 0\n    \
                    font.wordSpacing: size === Theme.fontMd ? WordFace.commandSpacing : 0\n    \
                    font.wordSpacing: (a.length > 2 && size < Theme.fontLg) ? WordFace.commandSpacing : 0\n    \
                    font.wordSpacing: wide ? (size > 12 ? WordFace.commandSpacing : 0) : 0\n    \
                    font.wordSpacing: Theme.spaceXs + label.extra\n    font.wordSpacing: space(Theme.spaceXs)\n    \
                    font.wordSpacing: given ?? 2\n    font.wordSpacing: label?.wordSpacing\n}\n";
        assert_eq!(spaced(read), Vec::<usize>::new());
    }

    #[test]
    fn a_spacing_a_condition_answers_with_a_token_or_a_number_is_found() {
        let written = "Item {\n    font.wordSpacing: a > 1 ? Theme.spaceXs : 0\n    \
                       font.wordSpacing: wide ? (code ? -2 : 0) : WordFace.commandSpacing\n    \
                       font.wordSpacing: wide ? 0 : code ? Theme.spaceXs * 2 : 0\n    \
                       font.wordSpacing: size === Theme.fontMd ? WordFace.commandSpacing : -(Theme.spaceXs / 2)\n}\n";
        assert_eq!(spaced(written), [2, 3, 4, 5]);
    }

    #[test]
    fn the_face_s_spacing_and_a_spacing_passed_on_pass() {
        let read = "Item {\n    property real wordSpacing: 0\n    font.wordSpacing: cut.wordSpacing\n    \
                    font.wordSpacing: code ? WordFace.commandSpacing : 0\n    \
                    wordSpacing: WordFace.commandSpacing\n    \
                    font.wordSpacing: WordFace.commandSpacing; font.pixelSize: 12\n    \
                    width: wide ? label.wordSpacing : 4\n}\n";
        assert_eq!(spaced(read), Vec::<usize>::new());
    }
}
