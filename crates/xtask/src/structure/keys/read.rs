//! One QML file as the check reads it, and what it tells of the types the
//! file names: which are controls, and how a key is written.

use std::collections::BTreeMap;

use super::super::labels::{continued, object_opener, property};

/// Qt's buttons — every type over `QQuickAbstractButton` —, and its action:
/// the `text` of each names a key.
pub(super) const BUTTONS: &[&str] = &[
    "AbstractButton",
    "Action",
    "Button",
    "CheckBox",
    "CheckDelegate",
    "DelayButton",
    "HorizontalHeaderViewDelegate",
    "ItemDelegate",
    "MenuBarItem",
    "MenuItem",
    "RadioButton",
    "RadioDelegate",
    "RoundButton",
    "SwipeDelegate",
    "Switch",
    "SwitchDelegate",
    "TabButton",
    "TableViewDelegate",
    "ToolButton",
    "TreeViewDelegate",
    "VerticalHeaderViewDelegate",
];

/// Qt's menu, whose `title` is its row's `text`.
pub(super) const MENUS: &[&str] = &["Menu"];

/// Qt's buttons that toggle as they are pressed. Qt hands a control's key to
/// `trigger()`, which clicks it without toggling it
/// (`QQuickAbstractButton::event`): one of these takes no key.
pub(super) const TOGGLES: &[&str] = &[
    "CheckBox",
    "CheckDelegate",
    "DelayButton",
    "RadioButton",
    "RadioDelegate",
    "Switch",
    "SwitchDelegate",
    "TabButton",
];

/// Qt's types, controls aside, with a `text` of their own: what an
/// unqualified `text` written in the body of one sets.
const TEXT_HOLDERS: &[&str] = &[
    "Label",
    "Text",
    "TextArea",
    "TextEdit",
    "TextField",
    "TextInput",
    "TextMetrics",
    "ToolTip",
];

/// The same for `title`.
const TITLE_HOLDERS: &[&str] = &["ApplicationWindow", "Dialog", "GroupBox", "Page", "Window"];

/// The words of script a block of its own follows (`else {`): no group of
/// properties.
const BLOCK_WORDS: &[&str] = &["do", "else", "finally", "return", "try"];

/// Where a failing line sends its reader.
pub(crate) const RULE: &str = ".claude/rules-refs/app-ui.md「名前の `&` はキーにならない」";

/// The product's QML and the harness's, from the tree's root.
const PRODUCT_AND_HARNESS: &[&str] = &[
    "crates/platitude-app/src/ui/",
    "crates/platitude-app/src/auto/",
];

/// A control's kind, by the string of it Qt reads keys in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Button,
    Menu,
}

impl Kind {
    /// The property Qt reads as markup: a button's `text`, a menu's `title`.
    pub(super) fn markup(self) -> &'static str {
        match self {
            Kind::Button => "text",
            Kind::Menu => "title",
        }
    }
}

/// The type a file declares: its name less the folders and the `.qml`.
fn stem(shown: &str) -> &str {
    let name = shown.rsplit(['/', '\\']).next().unwrap_or(shown);
    name.strip_suffix(".qml").unwrap_or(name)
}

/// A character of a name in script.
pub(super) fn ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// One QML file as this check reads it: its objects, each with the
/// properties its own body binds and declares, and its text twice over —
/// the code (comments and string contents blanked, character for character)
/// for its shape, the text as written for the strings.
pub(super) struct File {
    pub(super) shown: String,
    pub(super) objects: Vec<Object>,
    /// The inline components it declares (`component Row: AppMenuItem {`),
    /// each with the type it is rooted in.
    components: BTreeMap<String, String>,
    /// The lines part of which goes unread.
    pub(super) crowded: Vec<usize>,
    pub(super) code: Vec<char>,
    pub(super) raw: Vec<char>,
}

/// An object as its own body declares it.
pub(super) struct Object {
    pub(super) kind: String,
    pub(super) line: usize,
    pub(super) parent: Option<usize>,
    pub(super) id: Option<String>,
    /// The property of its parent it is a value source on (`Binding on text {`).
    pub(super) on: Option<String>,
    /// Its body, as characters of the text: from its opening brace to the end
    /// of the line that closes it.
    pub(super) body: (usize, usize),
    pub(super) bindings: Vec<Binding>,
}

/// A property an object's own body binds (`text: …`), declares
/// (`property string words: …`, `required text`) or hands an object
/// (`contentItem: Item {`); one of a group written as a block takes the
/// group's name before its own (`go { text: … }` binds `go.text`).
pub(super) struct Binding {
    pub(super) line: usize,
    pub(super) name: String,
    /// The whole expression, as code.
    pub(super) expr: String,
    /// The value as written, from its first character to the line's end.
    pub(super) raw: String,
    /// How the body declares it, where it does.
    pub(super) declared: Option<Declared>,
}

/// How a body declares a property (`readonly property string liveKey: …`,
/// `property alias key: go.accessKey`, `required text`).
#[derive(Clone, Copy, Default)]
pub(super) struct Declared {
    pub(super) alias: bool,
    pub(super) readonly: bool,
    pub(super) required: bool,
}

/// What the lines directly inside an open brace give their names to: an
/// object's body, or a group of its properties written as a block
/// (`font { … }`, a state's `go { text: … }`), whose names take its prefix.
struct Frame {
    object: usize,
    prefix: String,
    /// An object's own body, whose end is the object's.
    body: bool,
    /// The brace depth of the lines directly inside it.
    inside: usize,
    /// The parentheses and brackets open around it (`children: [` before an
    /// object).
    nest: usize,
}

/// A line of the file: its index, its code, and its text as written.
#[derive(Clone, Copy)]
struct Line<'a> {
    index: usize,
    code: &'a str,
    raw: &'a str,
}

/// What a run of a line reads (`words: row.name; accessKey: "R"`): its
/// members' bindings, the groups it leaves open at its end (`font {`),
/// outermost first, each by the prefix its names take, and whether a part of
/// it goes unread.
#[derive(Default)]
struct Run {
    bindings: Vec<Binding>,
    open: Vec<String>,
    unread: bool,
}

impl Run {
    fn add(&mut self, other: Run) {
        self.bindings.extend(other.bindings);
        self.open.extend(other.open);
        self.unread |= other.unread;
    }
}

impl File {
    pub(super) fn of(shown: &str, text: &str) -> Self {
        let code_text = super::super::without_comments_and_strings(text);
        let lines: Vec<&str> = code_text.lines().collect();
        let raws: Vec<&str> = text.lines().collect();
        let mut file = File {
            shown: shown.to_string(),
            objects: Vec::new(),
            components: BTreeMap::new(),
            crowded: Vec::new(),
            code: code_text.chars().collect(),
            raw: text.chars().collect(),
        };
        // Where each line starts, as a character of the text.
        let mut starts = vec![0];
        starts.extend(
            file.code
                .iter()
                .enumerate()
                .filter(|(_, c)| **c == '\n')
                .map(|(at, _)| at + 1),
        );
        let mut stack: Vec<Frame> = Vec::new();
        let mut depth: usize = 0;
        // The parentheses and brackets open at a line's start.
        let mut nest: usize = 0;
        // The last line a member's value goes on over.
        let mut value_ends = None;
        // The last line before this one holding code.
        let mut previous: Option<&str> = None;
        for (index, code) in lines.iter().enumerate() {
            let line = Line {
                index,
                code,
                raw: raws.get(index).copied().unwrap_or_default(),
            };
            let end = file.code.len();
            let before = depth;
            let around = nest;
            depth = (depth + code.matches('{').count()).saturating_sub(code.matches('}').count());
            nest = (nest + code.matches(['(', '[']).count())
                .saturating_sub(code.matches([')', ']']).count());
            let owner = stack
                .last()
                .filter(|frame| frame.inside == before)
                .map(|frame| (frame.object, frame.prefix.clone()));
            let goes_on = value_ends.is_some_and(|last| index <= last);
            if read_in_part(code, &stack, (before, around), goes_on, previous) {
                file.crowded.push(index + 1);
            }
            // Where the line's first brace stands, for what it opens.
            let opened_at = nest_at_brace(code, around);
            // The object whose groups the line leaves open, and those groups.
            let left_open = if let Some(opened) = opener(code) {
                let span = (starts.get(index).copied().unwrap_or(end), end);
                let parent = stack.last().map(|frame| frame.object);
                let (object, open) = file.open(line, opened, owner, parent, span);
                stack.push(Frame {
                    object,
                    prefix: String::new(),
                    body: true,
                    inside: before + 1,
                    nest: opened_at,
                });
                Some((object, open))
            } else if let Some((at, prefix)) = owner.filter(|_| !goes_on) {
                let read = run(line, (0, code.len()), &prefix);
                if read.unread {
                    file.crowded.push(index + 1);
                }
                value_ends = file.take((&lines, &raws), line, at, read.bindings);
                Some((at, read.open))
            } else {
                None
            };
            if let Some((object, open)) = left_open {
                let inside = stack.last().map_or(before, |frame| frame.inside);
                for (step, prefix) in open.into_iter().enumerate() {
                    stack.push(Frame {
                        object,
                        prefix,
                        body: false,
                        inside: inside + 1 + step,
                        nest: opened_at,
                    });
                }
            }
            let next = starts.get(index + 1).copied().unwrap_or(end);
            while stack.last().is_some_and(|frame| depth < frame.inside) {
                if let Some(frame) = stack.pop()
                    && frame.body
                {
                    file.objects[frame.object].body.1 = next;
                }
            }
            if !code.trim().is_empty() {
                previous = Some(code);
            }
        }
        file.crowded.sort_unstable();
        file.crowded.dedup();
        file
    }

    /// The object a line opens, handed to `owner` (the object or group whose
    /// body the line is directly in) and a child of `parent`: its index, and
    /// the groups the line leaves open in its body. `span` is the line's
    /// first character in the text and the text's end.
    fn open(
        &mut self,
        line: Line,
        opened: (String, Option<String>),
        owner: Option<(usize, String)>,
        parent: Option<usize>,
        span: (usize, usize),
    ) -> (usize, Vec<String>) {
        if let Some((name, _)) = line
            .code
            .trim_start()
            .strip_prefix("component ")
            .and_then(|rest| rest.split_once(':'))
        {
            self.components
                .insert(name.trim().to_string(), opened.0.clone());
        } else if let (Some((at, prefix)), Some((name, declared))) =
            (owner, opener_property(line.code))
        {
            self.objects[at].bindings.push(Binding {
                line: line.index + 1,
                name: format!("{prefix}{name}"),
                expr: String::new(),
                raw: String::new(),
                declared,
            });
        }
        let (object, read) = object_at(line, opened, parent, span);
        if read.unread {
            self.crowded.push(line.index + 1);
        }
        self.objects.push(object);
        (self.objects.len() - 1, read.open)
    }

    /// The members a line directly in a body gives its object — a lone
    /// member's value starting on the next line (`text:`, then `row.name`) or
    /// going on over the lines that continue it: the last of those lines,
    /// where it does. `lines` are the file's lines as code and as written.
    fn take(
        &mut self,
        (lines, raws): (&[&str], &[&str]),
        line: Line,
        object: usize,
        mut found: Vec<Binding>,
    ) -> Option<usize> {
        let mut last = None;
        if let [binding] = found.as_mut_slice() {
            let start = if binding.expr.is_empty() && line.code.trim_end().ends_with(':') {
                let next = line.index + 1;
                lines
                    .get(next)
                    .filter(|value| starts_a_value(value))
                    .map(|value| {
                        binding.expr = value.trim().to_string();
                        binding.raw = raws
                            .get(next)
                            .map_or(String::new(), |raw| raw.trim().to_string());
                        next
                    })
            } else {
                (!binding.expr.is_empty()).then_some(line.index)
            };
            if let Some(start) = start {
                let (expr, taken) = continued(lines, start, std::mem::take(&mut binding.expr));
                binding.expr = expr;
                last = (start > line.index || taken > 0).then_some(start + taken);
            }
        }
        for binding in found {
            if binding.name == "id" && binding.declared.is_none() {
                self.objects[object].id = Some(binding.expr.trim().to_string());
            }
            self.objects[object].bindings.push(binding);
        }
        last
    }

    /// Whether the file is the product's or the harness's: where a control's
    /// `text` / `title` is not read, no template literal builds words, and a
    /// map handed to the maker of a control is written in the call — a
    /// test's maps are its fixtures.
    pub(super) fn product_or_harness(&self) -> bool {
        PRODUCT_AND_HARNESS
            .iter()
            .any(|dir| self.shown.starts_with(dir))
    }

    /// The type a name stands for here: an inline component's root type,
    /// else the name itself.
    pub(super) fn resolve<'a>(&'a self, name: &'a str) -> &'a str {
        let mut at = name;
        // A component may be rooted in another: as many steps as there are components at most.
        for _ in 0..=self.components.len() {
            match self.components.get(at) {
                Some(root) => at = root,
                None => break,
            }
        }
        at
    }

    /// The type of the object an id of this file names.
    pub(super) fn kind_of_id(&self, id: &str) -> Option<&str> {
        self.objects
            .iter()
            .find(|object| object.id.as_deref() == Some(id))
            .map(|object| object.kind.as_str())
    }

    /// What the `Component` an id of this file names makes: the type of the
    /// object in it.
    pub(super) fn made(&self, id: &str) -> Option<&str> {
        let at = self
            .objects
            .iter()
            .position(|object| object.id.as_deref() == Some(id) && object.kind == "Component")?;
        self.objects
            .iter()
            .find(|object| object.parent == Some(at))
            .map(|object| object.kind.as_str())
    }

    /// The innermost object whose body holds the character `at`.
    pub(super) fn innermost(&self, at: usize) -> Option<usize> {
        self.objects
            .iter()
            .enumerate()
            .filter(|(_, object)| object.body.0 < at && at < object.body.1)
            .max_by_key(|(_, object)| object.body.0)
            .map(|(index, _)| index)
    }

    /// Whether the object at `at` stands inside the one at `outer`.
    pub(super) fn inside(&self, at: usize, outer: usize) -> bool {
        let mut parent = self.objects[at].parent;
        // As many steps as there are objects at most.
        for _ in 0..self.objects.len() {
            match parent {
                Some(step) if step == outer => return true,
                Some(step) => parent = self.objects[step].parent,
                None => return false,
            }
        }
        false
    }

    /// The line a character of the text stands on.
    pub(super) fn line_at(&self, at: usize) -> usize {
        1 + self.code[..at.min(self.code.len())]
            .iter()
            .filter(|c| **c == '\n')
            .count()
    }
}

/// The object a line opens, and what the line reads in a body written on it
/// (`AppMenuItem { words: row.name; accessKey: "R" }`) — anything before the
/// object or after its close goes unread. `span` is the line's first
/// character in the text and the text's end.
fn object_at(
    line: Line,
    (kind, on): (String, Option<String>),
    parent: Option<usize>,
    (start, end): (usize, usize),
) -> (Object, Run) {
    let code = line.code;
    let open = code.find('{').unwrap_or(code.len());
    let close = brace_closing(code, open);
    let mut read = run(
        line,
        ((open + 1).min(code.len()), close.unwrap_or(code.len())),
        "",
    );
    let after = close.map_or("", |close| &code[close + 1..]);
    read.unread |= code[..open].contains([';', '}'])
        || after.contains(|c: char| !(c.is_whitespace() || matches!(c, ',' | ']' | ')' | ';')));
    let bindings = std::mem::take(&mut read.bindings);
    let id = bindings
        .iter()
        .find(|binding| binding.name == "id")
        .map(|binding| binding.expr.trim().to_string());
    let object = Object {
        kind,
        line: line.index + 1,
        parent,
        id,
        on,
        body: (start + code[..open].chars().count(), end),
        bindings,
    };
    (object, read)
}

/// Whether the shape of a line leaves part of it unread, read with the frames
/// open at its start and the brace depth and the parentheses and brackets
/// open there (`start`): a line a member's value goes on over (`goes_on`)
/// going on with a member, a line directly in a body (or at the file's top)
/// opening a brace on a line of its own, or one closing back into a body.
fn read_in_part(
    code: &str,
    stack: &[Frame],
    start: (usize, usize),
    goes_on: bool,
    previous: Option<&str>,
) -> bool {
    let (before, around) = start;
    let in_part = if goes_on {
        let carried = stack.last().map_or(0, |frame| {
            before.saturating_sub(frame.inside) + around.saturating_sub(frame.nest)
        });
        goes_on_with_a_member(code, carried)
    } else {
        stack.last().is_none_or(|frame| frame.inside == before)
            && opens_on_its_own_line(code, previous)
    };
    let bodies: Vec<(usize, usize)> = stack
        .iter()
        .map(|frame| (frame.inside, frame.nest))
        .collect();
    in_part || back_in_a_body(code, start, &bodies)
}

/// Whether a line going on with a value goes on with a member after a `;`
/// (`? "a" : "b"; accessKey: row.key`), the brackets the value's lines before
/// it left open (`carried`) still around the line's own.
fn goes_on_with_a_member(code: &str, carried: usize) -> bool {
    let mut level = carried;
    for (at, c) in code.char_indices() {
        match c {
            '(' | '[' | '{' => level += 1,
            ')' | ']' | '}' => level = level.saturating_sub(1),
            ';' if level == 0 => return !code[at + 1..].trim().is_empty(),
            _ => {}
        }
    }
    false
}

/// Whether a line directly in a body opens a brace on a line of its own
/// after the line naming what it opens (`HoverToolButton`, then `{`), which
/// leaves the body with no type or group.
fn opens_on_its_own_line(code: &str, previous: Option<&str>) -> bool {
    code.trim_start().starts_with('{') && previous.is_some_and(names_an_object)
}

/// Whether a line names an object or a group and nothing else: a type
/// (`HoverToolButton`), a group (`font`), an object a property is handed
/// (`contentItem: Label`), an inline component (`component Row: AppMenuItem`)
/// — not script's `try` / `else` / `do` / `finally`, a function's signature
/// or an `enum`.
fn names_an_object(line: &str) -> bool {
    let line = line.trim();
    let line = line.strip_prefix("component ").unwrap_or(line);
    let name = |word: &str| {
        word.starts_with(|c: char| c.is_alphabetic() || c == '_')
            && word.chars().all(|c| ident(c) || c == '.')
    };
    match line.split_once(':') {
        Some((property, kind)) => {
            let kind = kind.trim();
            name(property.trim())
                && name(kind)
                && kind
                    .rsplit('.')
                    .next()
                    .is_some_and(|last| last.starts_with(char::is_uppercase))
        }
        None => name(line) && !matches!(line, "do" | "else" | "finally" | "try"),
    }
}

/// Whether a line comes back into a body past a brace a line before it
/// opened and goes on there with something of the body's own: a name after
/// the brace (`} text: row.name`, `go() } accessKey: row.key`), or — on a
/// line that starts inside a value or a block — a member after a `;` once
/// back (`}).a; text: row.name`). Not script's `} else {`, a list's next
/// element (`},`), a brace an open parenthesis keeps out of the body
/// (`}, pane)`), or one closing what the line itself opened, which the line's
/// own reading takes (`font { bold: true } anchors { … }`). `start` is the
/// brace depth and the parentheses and brackets open at the line's start;
/// `bodies` where each body open there stands.
fn back_in_a_body(code: &str, start: (usize, usize), bodies: &[(usize, usize)]) -> bool {
    let (mut depth, mut nest) = start;
    let inside_a_value = !bodies.contains(&start);
    // The braces this line opened that it has not closed yet.
    let mut opened = 0usize;
    for (at, c) in code.char_indices() {
        match c {
            '{' => {
                depth += 1;
                opened += 1;
            }
            '}' if opened > 0 => {
                depth = depth.saturating_sub(1);
                opened -= 1;
            }
            '}' => {
                depth = depth.saturating_sub(1);
                if bodies.contains(&(depth, nest)) && goes_on_after_a_close(&code[at + 1..]) {
                    return true;
                }
            }
            '(' | '[' => nest += 1,
            ')' | ']' => nest = nest.saturating_sub(1),
            ';' if inside_a_value
                && bodies.contains(&(depth, nest))
                && !code[at + 1..].trim().is_empty() =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Whether what follows a brace closing back into a body starts something of
/// the body's own: a name — not script's `else` / `catch` / `finally` /
/// `while`.
fn goes_on_after_a_close(rest: &str) -> bool {
    let rest = rest.trim_start();
    let word: String = rest.chars().take_while(|c| ident(*c)).collect();
    rest.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && !matches!(word.as_str(), "catch" | "else" | "finally" | "while")
}

/// The parentheses and brackets open at a line's first brace, `around` the
/// line's start.
fn nest_at_brace(code: &str, around: usize) -> usize {
    let head = &code[..code.find('{').unwrap_or(code.len())];
    (around + head.matches(['(', '[']).count()).saturating_sub(head.matches([')', ']']).count())
}

/// Whether a line can be the start of a value begun on the line before
/// (`text:`, then `row.name`): no member, object or closing brace of its own.
fn starts_a_value(line: &str) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty()
        && !trimmed.starts_with('}')
        && object_opener(line).is_none()
        && property(line).is_none()
        && declaration(line).is_none()
}

/// The brace closing the one at byte `open` of a line, where the line holds
/// it.
fn brace_closing(code: &str, open: usize) -> Option<usize> {
    let mut level = 0usize;
    for (at, c) in code.get(open..)?.char_indices() {
        match c {
            '{' => level += 1,
            '}' => {
                level = level.saturating_sub(1);
                if level == 0 {
                    return Some(open + at);
                }
            }
            _ => {}
        }
    }
    None
}

/// The bracket closing the one at character `open` of the code.
pub(super) fn closing(code: &[char], open: usize) -> Option<usize> {
    let opens = *code.get(open)?;
    let closes = match opens {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        _ => return None,
    };
    let mut level = 0usize;
    for (at, c) in code.iter().enumerate().skip(open) {
        if *c == opens {
            level += 1;
        } else if *c == closes {
            level -= 1;
            if level == 0 {
                return Some(at);
            }
        }
    }
    None
}

/// What the run `from..to` of a line reads, each name taking `prefix`:
/// member by member, split at each `;` outside every bracket, a group in it
/// read as a run of its own (`go { text: row.name }`) and the run going on
/// after it. An object opened in a run goes unread.
fn run(line: Line, (from, to): (usize, usize), prefix: &str) -> Run {
    let mut out = Run::default();
    for (start, part) in parts(line.code, from, to) {
        let Some(open) = part.find('{').map(|at| start + at) else {
            out.bindings.extend(member(line, (start, part), prefix));
            continue;
        };
        if let Some(name) = group_opener(part) {
            let inner = format!("{prefix}{name}.");
            let end = start + part.len();
            match brace_closing(line.code, open).filter(|close| *close < end) {
                Some(close) => {
                    out.add(run(line, (open + 1, close), &inner));
                    out.add(run(line, (close + 1, end), prefix));
                }
                None => {
                    out.open.push(inner.clone());
                    out.add(run(line, (open + 1, end), &inner));
                }
            }
        } else if opener(part).is_some() {
            out.unread = true;
        } else {
            out.bindings.extend(member(line, (start, part), prefix));
        }
    }
    out
}

/// The members of a run of code, split at each `;` outside every bracket:
/// each with its first byte.
pub(super) fn parts(code: &str, from: usize, to: usize) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let Some(run) = code.get(from..to) else {
        return out;
    };
    let mut level = 0usize;
    let mut start = from;
    for (at, c) in run.char_indices() {
        match c {
            '(' | '[' | '{' => level += 1,
            ')' | ']' | '}' => level = level.saturating_sub(1),
            ';' if level == 0 => {
                out.push((start, &code[start..from + at]));
                start = from + at + 1;
            }
            _ => {}
        }
    }
    out.push((start, &code[start..to]));
    out
}

/// The member a part of a line gives its object, if any: a binding
/// (`text: …`), a declaration (`property string words: …`), or a property it
/// makes required (`required text`), which a view's model fills.
fn member(line: Line, (from, part): (usize, &str), prefix: &str) -> Option<Binding> {
    if let Some((name, value)) = property(part) {
        return Some(Binding {
            line: line.index + 1,
            raw: value_as_written(line.code, line.raw, from, &name),
            name: format!("{prefix}{name}"),
            expr: value,
            declared: None,
        });
    }
    if let Some((name, value, declared)) = declaration(part) {
        return Some(Binding {
            line: line.index + 1,
            raw: value.as_ref().map_or(String::new(), |_| {
                value_as_written(line.code, line.raw, from, &name)
            }),
            name: format!("{prefix}{name}"),
            expr: value.unwrap_or_default(),
            declared: Some(declared),
        });
    }
    let name = part.trim().strip_prefix("required ")?.trim();
    (!name.is_empty() && name.chars().all(ident)).then(|| Binding {
        line: line.index + 1,
        name: format!("{prefix}{name}"),
        expr: String::new(),
        raw: String::new(),
        declared: Some(Declared {
            required: true,
            ..Declared::default()
        }),
    })
}

/// The object a line opens: its type, and the property of its parent it is a
/// value source on, where it is one.
fn opener(line: &str) -> Option<(String, Option<String>)> {
    if let Some((kind, on)) = value_source(line) {
        return Some((kind, Some(on)));
    }
    object_opener(line).map(|kind| (kind, None))
}

/// A value source's opener (`Binding on text {`, `NumberAnimation on x {`):
/// its type and the property it is on.
fn value_source(line: &str) -> Option<(String, String)> {
    let head = line[..line.find('{')?].trim();
    let (kind, on) = head.rsplit_once(" on ")?;
    let kind = kind.trim().rsplit('.').next()?;
    let on = on.trim();
    let name = |word: &str| !word.is_empty() && word.chars().all(|c| ident(c) || c == '.');
    (kind.starts_with(char::is_uppercase) && name(kind) && name(on))
        .then(|| (kind.to_string(), on.to_string()))
}

/// A group of an object's properties written as a block in this part of a
/// line (`font {`, a state's `go {`): its name.
fn group_opener(part: &str) -> Option<String> {
    let name = part[..part.find('{')?].trim();
    let head = name.chars().next()?;
    ((head.is_lowercase() || head == '_')
        && name.chars().all(|c| ident(c) || c == '.')
        && !BLOCK_WORDS.contains(&name))
    .then(|| name.to_string())
}

/// The property an object opener's line hands its object
/// (`contentItem: Item {`, `readonly property TipAsk tip: TipAsk {`), and
/// how the line declares it, where it does.
fn opener_property(line: &str) -> Option<(String, Option<Declared>)> {
    let head = line[..line.find('{')?].trim_end();
    let (before, _) = head.rsplit_once(':')?;
    if let Some((name, _, declared)) = declaration(&format!("{before}: x")) {
        return Some((name, Some(declared)));
    }
    let name = before.trim();
    (!name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.'))
    .then(|| (name.to_string(), None))
}

/// A property declared in this part of a line
/// (`readonly property string words: ""`, `property string accessKey`): its
/// name, its value where it has one, and how it is declared.
pub(super) fn declaration(part: &str) -> Option<(String, Option<String>, Declared)> {
    let mut rest = part.trim_start();
    let mut declared = Declared::default();
    loop {
        if let Some(after) = rest.strip_prefix("default ") {
            rest = after.trim_start();
        } else if let Some(after) = rest.strip_prefix("required ") {
            declared.required = true;
            rest = after.trim_start();
        } else if let Some(after) = rest.strip_prefix("readonly ") {
            declared.readonly = true;
            rest = after.trim_start();
        } else {
            break;
        }
    }
    let rest = rest.strip_prefix("property ")?.trim_start();
    let (kind, rest) = rest.split_once(char::is_whitespace)?;
    declared.alias = kind == "alias";
    let (name, value) = match rest.split_once(':') {
        Some((name, value)) => (name, Some(value.trim().to_string())),
        None => (rest, None),
    };
    let name = name.trim();
    (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .then(|| (name.to_string(), value, declared))
}

/// The value of the binding `name` as written, from the line's code (whose
/// characters stand where the text's do) at or past byte `from`.
fn value_as_written(code: &str, raw: &str, from: usize, name: &str) -> String {
    let Some(found) = code.get(from..).and_then(|rest| rest.find(name)) else {
        return String::new();
    };
    let after = from + found + name.len();
    let Some(colon) = code[after..].find(':') else {
        return String::new();
    };
    let start = code[..after + colon + 1].chars().count();
    raw.chars()
        .skip(start)
        .collect::<String>()
        .trim()
        .to_string()
}

/// The string a value as written starts with, and what follows it.
pub(super) fn literal(raw: &str) -> Option<(&str, &str)> {
    let quote = raw.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let close = raw[1..].find(quote)? + 1;
    Some((&raw[1..close], raw[close + 1..].trim_start()))
}

/// Whether a key's value as written is one capital letter or one digit in
/// quotes, or none (`""`), and nothing after it but the line's end.
pub(super) fn key_literal(raw: &str) -> bool {
    let Some((inner, after)) = literal(raw) else {
        return false;
    };
    let key = inner.is_empty()
        || (inner.chars().count() == 1
            && inner
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
    key && (after.is_empty() || after.starts_with([';', ',', '}', ')']) || after.starts_with("//"))
}

/// Whether code starting at `rest` assigns: `=` (not `==` or `=>`), `+=`,
/// `-=`, `||=`, `&&=` or `??=`.
pub(super) fn assignment(rest: &str) -> bool {
    let rest = rest.trim_start_matches([' ', '\t']);
    (rest.starts_with('=') && !rest.starts_with("==") && !rest.starts_with("=>"))
        || ["+=", "-=", "||=", "&&=", "??="]
            .iter()
            .any(|op| rest.starts_with(op))
}

/// Where `word` stands in the code with no character of a name before it.
pub(super) fn occurrences<'a>(code: &'a [char], word: &str) -> impl Iterator<Item = usize> + 'a {
    let word: Vec<char> = word.chars().collect();
    (0..code.len())
        .filter(move |at| code[*at..].starts_with(&word) && (*at == 0 || !ident(code[*at - 1])))
}

/// The type each file's root is, to tell which parts are controls, and what
/// each root declares.
pub(super) struct Tree {
    roots: BTreeMap<String, String>,
    declared: BTreeMap<String, Vec<String>>,
}

impl Tree {
    pub(super) fn of(files: &[File]) -> Self {
        let mut roots = BTreeMap::new();
        let mut declared = BTreeMap::new();
        for file in files {
            let Some(root) = file.objects.first() else {
                continue;
            };
            let name = stem(&file.shown).to_string();
            roots.insert(name.clone(), root.kind.clone());
            let names = root
                .bindings
                .iter()
                .filter(|binding| binding.declared.is_some())
                .map(|binding| binding.name.clone())
                .collect();
            declared.insert(name, names);
        }
        Tree { roots, declared }
    }

    /// The kind of control a type is: Qt's own, or a part rooted in one.
    pub(super) fn kind(&self, name: &str) -> Option<Kind> {
        if self.rooted_in(name, BUTTONS) {
            Some(Kind::Button)
        } else if self.rooted_in(name, MENUS) {
            Some(Kind::Menu)
        } else {
            None
        }
    }

    /// Whether a type is one of `types`, or a part rooted in one.
    pub(super) fn rooted_in(&self, name: &str, types: &[&str]) -> bool {
        let mut at = name;
        // A root names another file's type: as many steps as there are files at most.
        for _ in 0..=self.roots.len() {
            if types.contains(&at) {
                return true;
            }
            match self.roots.get(at) {
                Some(root) => at = root,
                None => return false,
            }
        }
        false
    }

    /// Whether a type that is no control has a `text` / `title` of its own:
    /// one of Qt's that does, or a part declaring it or rooted in one.
    pub(super) fn holds(&self, name: &str, property: &str) -> bool {
        let holders = if property == "title" {
            TITLE_HOLDERS
        } else {
            TEXT_HOLDERS
        };
        let mut at = name;
        // As many steps as there are files at most.
        for _ in 0..=self.roots.len() {
            let declares = self
                .declared
                .get(at)
                .is_some_and(|names| names.iter().any(|declared| declared == property));
            if holders.contains(&at) || declares {
                return true;
            }
            match self.roots.get(at) {
                Some(root) => at = root,
                None => return false,
            }
        }
        false
    }
}
