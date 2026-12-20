//! The shape of a QML file, for the checks that read one by its objects:
//! each object (a type, an `id`, the properties and signals it declares,
//! the values it binds) and the code they hold, each function and handler
//! a unit of its own with its tokens kept. A member the reading cannot
//! place is named (`unread`), not skipped: code past it would go unread.

use std::ops::Range;

use crate::lex::{Lang, Token, is_name, matching_close, tokens};

/// One QML file.
pub(crate) struct Doc {
    pub path: String,
    /// The type the file declares: its name without `.qml`.
    pub name: String,
    pub tokens: Vec<Token>,
    /// The file as written, for the role a function declares above itself.
    pub lines: Vec<String>,
    /// The root object first; then the others in the order they open.
    pub objects: Vec<Object>,
    pub units: Vec<Unit>,
    /// Lines of members the reading could not place.
    pub unread: Vec<usize>,
}

pub(crate) struct Object {
    /// The type's last name (`Automation.PageStage` is `PageStage`).
    pub ty: String,
    pub line: usize,
    /// The object its declaration stands in, and where in it.
    pub parent: Option<usize>,
    pub place: Place,
    pub id: Option<String>,
    pub props: Vec<Prop>,
    pub signals: Vec<String>,
    /// The values the object binds to names it does not declare
    /// (`driver: driver`), by the name.
    pub bindings: Vec<(String, Range<usize>)>,
}

/// Where an object's declaration stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// The file's own object.
    Root,
    /// An inline component's own, by the name it gives the type
    /// (`component Name: Type {`).
    Component(String),
    /// Among its parent's children: in the default property.
    Child,
    /// The value of this property of its parent's, or in the list that is.
    Value(String),
    /// On a property of its parent's (`Behavior on x {`).
    On,
}

pub(crate) struct Prop {
    pub name: String,
    pub line: usize,
    /// The declared type's last name: `var`, `int`, `Item`, `alias`.
    pub ty: String,
    /// Tokens of its value, when it is given one that is no object.
    pub value: Option<Range<usize>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnitKind {
    Function,
    Handler,
}

/// A function or a handler.
pub(crate) struct Unit {
    pub object: usize,
    pub kind: UnitKind,
    pub name: String,
    /// Each argument's parameter by its name — `""` for one taken apart or
    /// a rest, which no name is.
    pub params: Vec<String>,
    /// Every name its parameters bind, with the index of the argument each
    /// is bound from.
    pub bound: Vec<(usize, Bound)>,
    /// What its parameter list evaluates as it binds — each default, each
    /// computed key —: code of the unit's, outside its body.
    pub evaluated: Vec<Range<usize>>,
    /// Its body: the tokens between its braces, or its expression.
    pub body: Range<usize>,
    pub line: usize,
}

pub(crate) fn parse(path: &str, text: &str) -> Doc {
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .trim_suffix(".qml")
        .to_string();
    let mut doc = Doc {
        path: path.to_string(),
        name,
        tokens: tokens(text, Lang::Qml),
        lines: text.lines().map(str::to_string).collect(),
        objects: Vec::new(),
        units: Vec::new(),
        unread: Vec::new(),
    };
    let mut at = 0;
    while doc
        .tokens
        .get(at)
        .is_some_and(|t| matches!(t.text.as_str(), "import" | "pragma"))
    {
        let line = doc.tokens[at].line;
        while doc.tokens.get(at).is_some_and(|t| t.line == line) {
            at += 1;
        }
    }
    match type_open(&doc.tokens, at) {
        Some(open) => {
            let close = object(&mut doc, (None, Place::Root), open - 1, open);
            if close + 1 < doc.tokens.len() {
                let line = doc.tokens[close + 1].line;
                doc.unread.push(line);
            }
        }
        None => {
            let line = doc.tokens.get(at).map_or(1, |t| t.line);
            doc.unread.push(line);
        }
    }
    doc
}

/// Whether a name is a type's: it opens on an upper-case letter.
pub(crate) fn is_type(text: &str) -> bool {
    text.chars().next().is_some_and(char::is_uppercase)
}

/// The `{` of an object whose type path starts at `at`
/// (`Type {`, `Module.Type {`).
fn type_open(tokens: &[Token], at: usize) -> Option<usize> {
    let mut k = at;
    if !tokens.get(k).is_some_and(|t| is_type(&t.text)) {
        return None;
    }
    while tokens.get(k + 1).is_some_and(|t| t.text == ".")
        && tokens.get(k + 2).is_some_and(|t| is_type(&t.text))
    {
        k += 2;
    }
    tokens
        .get(k + 1)
        .is_some_and(|t| t.text == "{")
        .then_some(k + 1)
}

/// Reads the object whose type's last name is at `ty` and whose `{` is
/// `open`, standing at `place` in `parent`; answers its `}` (the last token
/// where it never closes).
fn object(doc: &mut Doc, (parent, place): (Option<usize>, Place), ty: usize, open: usize) -> usize {
    let close = matching_close(&doc.tokens, open, "{", "}");
    let end = close.unwrap_or(doc.tokens.len());
    if close.is_none() {
        doc.unread.push(doc.tokens[open].line);
    }
    let index = doc.objects.len();
    doc.objects.push(Object {
        ty: doc.tokens[ty].text.clone(),
        line: doc.tokens[ty].line,
        parent,
        place,
        id: None,
        props: Vec::new(),
        signals: Vec::new(),
        bindings: Vec::new(),
    });
    members(doc, index, open + 1, end);
    end.min(doc.tokens.len().saturating_sub(1))
}

fn members(doc: &mut Doc, object_at: usize, from: usize, end: usize) {
    let mut at = from;
    while at < end {
        let text = doc.tokens[at].text.clone();
        let next = doc.tokens.get(at + 1).map(|t| t.text.clone());
        at = match text.as_str() {
            ";" | "," => at + 1,
            "id" if next.as_deref() == Some(":") => {
                doc.objects[object_at].id = doc.tokens.get(at + 2).map(|t| t.text.clone());
                at + 3
            }
            // A property may be named by one of the words below
            // (`NumberAnimation`'s `property: "x"`).
            _ if next.as_deref() == Some(":") && is_name(&text) => {
                binding(doc, object_at, "", at, end)
            }
            "property" => property(doc, object_at, at, end),
            word if MODIFIERS.contains(&word) => property(doc, object_at, at, end),
            "signal" if next.as_deref().is_some_and(is_name) => {
                doc.objects[object_at]
                    .signals
                    .push(next.clone().unwrap_or_default());
                if doc.tokens.get(at + 2).is_some_and(|t| t.text == "(") {
                    matching_close(&doc.tokens, at + 2, "(", ")").map_or(end, |c| c + 1)
                } else {
                    at + 2
                }
            }
            "function" => function(doc, object_at, at, end),
            "enum" => skip_braced(doc, at, end),
            "component" => {
                // `component Name: Type { … }` — a type of its own, read as an object.
                let place = Place::Component(next.unwrap_or_default());
                match type_open(&doc.tokens, at + 3) {
                    Some(open) => object(doc, (None, place), open - 1, open) + 1,
                    None => unread(doc, at, end),
                }
            }
            _ => {
                if let Some(open) = type_open(&doc.tokens, at) {
                    object(doc, (Some(object_at), Place::Child), open - 1, open) + 1
                } else if is_name(&text) {
                    binding(doc, object_at, "", at, end)
                } else {
                    unread(doc, at, end)
                }
            }
        };
    }
}

/// Names the line at `at` unread and goes on from the next one.
fn unread(doc: &mut Doc, at: usize, end: usize) -> usize {
    let line = doc.tokens[at].line;
    doc.unread.push(line);
    let mut k = at;
    while k < end && doc.tokens[k].line == line {
        k += 1;
    }
    k
}

fn skip_braced(doc: &mut Doc, at: usize, end: usize) -> usize {
    let open = (at..end).find(|k| doc.tokens[*k].text == "{");
    match open.and_then(|o| matching_close(&doc.tokens, o, "{", "}")) {
        Some(close) => close + 1,
        None => unread(doc, at, end),
    }
}

/// What may stand before `property` in a declaration.
const MODIFIERS: [&str; 6] = [
    "readonly", "required", "default", "final", "virtual", "override",
];

/// `[modifiers] property <type> name [: value]`, or `required name`: a
/// property declared elsewhere, made required here.
fn property(doc: &mut Doc, object_at: usize, at: usize, end: usize) -> usize {
    let mut k = at;
    while k < end && MODIFIERS.contains(&doc.tokens[k].text.as_str()) {
        k += 1;
    }
    if k < end && doc.tokens[k].text != "property" {
        return k + 1;
    }
    k += 1;
    // The type: a name, a dotted path, or `list<T>`.
    let mut ty = doc
        .tokens
        .get(k)
        .map(|t| t.text.clone())
        .unwrap_or_default();
    k += 1;
    while doc.tokens.get(k).is_some_and(|t| t.text == ".") {
        ty = doc
            .tokens
            .get(k + 1)
            .map(|t| t.text.clone())
            .unwrap_or_default();
        k += 2;
    }
    if doc.tokens.get(k).is_some_and(|t| t.text == "<") {
        while k < end && doc.tokens[k].text != ">" {
            k += 1;
        }
        k += 1;
    }
    let Some((name, line)) = doc.tokens.get(k).map(|t| (t.text.clone(), t.line)) else {
        return end;
    };
    k += 1;
    let mut prop = Prop {
        name: name.clone(),
        line,
        ty,
        value: None,
    };
    if doc.tokens.get(k).is_some_and(|t| t.text == ":") {
        let (after, range) = value(doc, object_at, &name, k + 1, end);
        prop.value = range;
        doc.objects[object_at].props.push(prop);
        return after;
    }
    doc.objects[object_at].props.push(prop);
    k
}

/// `function name(params)[: type] { body }`.
fn function(doc: &mut Doc, object_at: usize, at: usize, end: usize) -> usize {
    let name = doc
        .tokens
        .get(at + 1)
        .map(|t| t.text.clone())
        .unwrap_or_default();
    let open_paren = at + 2;
    if !doc.tokens.get(open_paren).is_some_and(|t| t.text == "(") {
        return unread(doc, at, end);
    }
    let Some(close_paren) = matching_close(&doc.tokens, open_paren, "(", ")") else {
        return unread(doc, at, end);
    };
    let UnitParams {
        params,
        bound,
        evaluated,
    } = unit_params(&doc.tokens[open_paren + 1..close_paren], open_paren + 1);
    let Some(open) = (close_paren + 1..end).find(|k| doc.tokens[*k].text == "{") else {
        return unread(doc, at, end);
    };
    let Some(close) = matching_close(&doc.tokens, open, "{", "}") else {
        return unread(doc, at, end);
    };
    doc.units.push(Unit {
        object: object_at,
        kind: UnitKind::Function,
        name,
        params,
        bound,
        evaluated,
        body: open + 1..close,
        line: doc.tokens[at].line,
    });
    close + 1
}

/// A name a binding pattern binds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bound {
    pub name: String,
    /// Its token's index.
    pub at: usize,
    /// What of the value it is bound to, as how many of the pattern's
    /// brackets stand around it: 0 the value whole, 1 an element or field
    /// of it, and so on — a rest (`[...rest]`) is one shallower, holding
    /// what the value holds; `None` for a parameter list's own rest
    /// (`...args`), the arguments gathered, which nothing here follows.
    pub depth: Option<usize>,
    /// The defaults (`= …`) that stand where the value holds nothing, each
    /// with how deep in it the name stands.
    pub defaults: Vec<(Range<usize>, usize)>,
}

/// What a binding pattern binds, and what binding by it evaluates.
pub(crate) struct Pattern {
    pub bound: Vec<Bound>,
    /// The expressions it runs as it binds — each default, each computed
    /// key —, which are code where the pattern stands whether or not what
    /// they give is bound to a name read after.
    pub evaluated: Vec<Range<usize>>,
}

/// The names a binding pattern binds — a parameter list (`a: T, b = 1`),
/// or a `[…]` / `{…}` taken apart — from `tokens`, whose first token is at
/// `base`, and what binding by it evaluates. An object's keys (computed ones
/// too), a parameter's type after `:` and the defaults bind nothing.
pub(crate) fn pattern_names(tokens: &[Token], base: usize) -> Pattern {
    let mut out: Vec<Bound> = Vec::new();
    let mut evaluated = Vec::new();
    // The pattern's open brackets, and where the element each level is at
    // began in `out` (`starts[0]` the list's own).
    let mut open: Vec<&str> = Vec::new();
    let mut starts = vec![0usize];
    // The levels a `...` stands at: what is bound under one is a level shallower.
    let mut rests: Vec<usize> = Vec::new();
    let mut k = 0;
    while let Some(token) = tokens.get(k) {
        let text = token.text.as_str();
        let level = open.len();
        let before = k.checked_sub(1).map(|b| tokens[b].text.as_str());
        match text {
            // A computed key: an expression, then its target after `:`.
            "[" if open.last() == Some(&"{") && matches!(before, Some("{" | ",")) => {
                let past = skip_bracketed(tokens, k);
                evaluated.push(base + k + 1..base + past.saturating_sub(1).max(k + 1));
                k = past;
                continue;
            }
            "[" | "{" => {
                open.push(text);
                starts.push(out.len());
            }
            "]" | "}" => {
                if open.pop().is_some() {
                    starts.pop();
                }
                rests.retain(|at| *at < level);
            }
            "," => starts[level] = out.len(),
            "..." => rests.push(level),
            // A default stands for the element it follows, at this level.
            "=" => {
                let end = default_end(tokens, k + 1);
                for bound in &mut out[starts[level]..] {
                    let inside = bound
                        .depth
                        .map_or(0, |d| d + rests.len())
                        .saturating_sub(level);
                    bound.defaults.push((base + k + 1..base + end, inside));
                }
                evaluated.push(base + k + 1..base + end);
                k = end;
                continue;
            }
            // A parameter's type, up to its default or the next parameter.
            ":" if level == 0 => {
                k += 1;
                while tokens
                    .get(k)
                    .is_some_and(|t| t.text != "=" && t.text != ",")
                {
                    k += 1;
                }
                continue;
            }
            // An object's key: what it binds is its target, after `:`.
            text if is_name(text)
                && open.last() == Some(&"{")
                && tokens.get(k + 1).is_some_and(|t| t.text == ":") =>
            {
                k += 2;
                continue;
            }
            text if is_name(text) => out.push(Bound {
                name: text.to_string(),
                at: base + k,
                depth: if rests.contains(&0) {
                    None
                } else {
                    level.checked_sub(rests.len())
                },
                defaults: Vec::new(),
            }),
            _ => {}
        }
        k += 1;
    }
    Pattern {
        bound: out,
        evaluated,
    }
}

/// The index past a bracketed stretch opened at `k`.
fn skip_bracketed(tokens: &[Token], k: usize) -> usize {
    let mut depth = 0usize;
    for (j, token) in tokens.iter().enumerate().skip(k) {
        match token.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth == 0 {
                    return j + 1;
                }
            }
            _ => {}
        }
    }
    tokens.len()
}

/// Where an expression from `k` inside a pattern ends: at the `,` or the
/// closing bracket of the stretch it stands in.
fn default_end(tokens: &[Token], k: usize) -> usize {
    let mut depth = 0usize;
    for (j, token) in tokens.iter().enumerate().skip(k) {
        match token.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" if depth == 0 => return j,
            ")" | "]" | "}" => depth -= 1,
            "," if depth == 0 => return j,
            _ => {}
        }
    }
    tokens.len()
}

/// What a unit's parameter list declares and evaluates (`Unit::params`,
/// `Unit::bound`, `Unit::evaluated`).
#[derive(Default)]
pub(crate) struct UnitParams {
    pub params: Vec<String>,
    pub bound: Vec<(usize, Bound)>,
    pub evaluated: Vec<Range<usize>>,
}

/// A unit's parameter list `tokens`, whose first token is at `base`: each
/// argument's parameter by its name, every name the list binds with the
/// index of the argument it is bound from, and what it evaluates as it
/// binds.
pub(crate) fn unit_params(tokens: &[Token], base: usize) -> UnitParams {
    let mut commas = Vec::new();
    let mut depth = 0usize;
    for (k, token) in tokens.iter().enumerate() {
        match token.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            "," if depth == 0 => commas.push(base + k),
            _ => {}
        }
    }
    let mut params = vec![
        String::new();
        if tokens.is_empty() {
            0
        } else {
            commas.len() + 1
        }
    ];
    let mut bound = Vec::new();
    let pattern = pattern_names(tokens, base);
    for name in pattern.bound {
        let arg = commas.iter().filter(|comma| **comma < name.at).count();
        // A parameter that is one name stands first in its argument's stretch.
        if name.at == base || commas.contains(&(name.at - 1)) {
            params[arg] = name.name.clone();
        }
        bound.push((arg, name));
    }
    UnitParams {
        params,
        bound,
        evaluated: pattern.evaluated,
    }
}

/// The last token of the `.`-joined path of names starting at `at`.
fn path_end(tokens: &[Token], at: usize) -> usize {
    let mut k = at;
    while tokens.get(k + 1).is_some_and(|t| t.text == ".")
        && tokens.get(k + 2).is_some_and(|t| is_name(&t.text))
    {
        k += 2;
    }
    k
}

/// `name: value` (a handler when the name is `on…`), `Type on name {`, or
/// a group of properties written as a block (`palette {`), whose names take
/// the group's before them (`prefix`).
fn binding(doc: &mut Doc, object_at: usize, prefix: &str, at: usize, end: usize) -> usize {
    let k = path_end(&doc.tokens, at);
    let path: String = doc.tokens[at..=k].iter().map(|t| t.text.as_str()).collect();
    let name = format!("{prefix}{path}");
    match doc.tokens.get(k + 1).map(|t| t.text.as_str()) {
        Some(":") => {
            let (after, range) = value(doc, object_at, &name, k + 2, end);
            if let Some(range) = range
                && !handler_name(&name)
            {
                doc.objects[object_at].bindings.push((name, range));
            }
            after
        }
        Some("{") => match matching_close(&doc.tokens, k + 1, "{", "}") {
            Some(close) => {
                group(doc, object_at, &format!("{name}."), k + 2..close);
                close + 1
            }
            None => unread(doc, at, end),
        },
        // `Behavior on x { … }`, `NumberAnimation on anchors.topMargin { … }`.
        Some("on") if doc.tokens.get(k + 2).is_some_and(|t| is_name(&t.text)) => {
            let open = path_end(&doc.tokens, k + 2) + 1;
            if doc.tokens.get(open).is_some_and(|t| t.text == "{") {
                object(doc, (Some(object_at), Place::On), k, open) + 1
            } else {
                unread(doc, at, end)
            }
        }
        _ => unread(doc, at, end),
    }
}

/// The members of a group of properties written as a block.
fn group(doc: &mut Doc, object_at: usize, prefix: &str, within: Range<usize>) {
    let mut at = within.start;
    while at < within.end {
        at = match doc.tokens[at].text.as_str() {
            ";" | "," => at + 1,
            text if is_name(text) => binding(doc, object_at, prefix, at, within.end),
            _ => unread(doc, at, within.end),
        };
    }
}

fn handler_name(name: &str) -> bool {
    let last = name.rsplit('.').next().unwrap_or(name);
    last.strip_prefix("on")
        .is_some_and(|rest| rest.chars().next().is_some_and(char::is_uppercase))
}

/// The value bound to `name` from `at`: an object, a list, a handler's
/// code or an expression. Answers where reading goes on, and the
/// expression's tokens when it is one.
fn value(
    doc: &mut Doc,
    object_at: usize,
    name: &str,
    at: usize,
    end: usize,
) -> (usize, Option<Range<usize>>) {
    let held = (Some(object_at), Place::Value(name.to_string()));
    if let Some(open) = type_open(&doc.tokens, at) {
        return (object(doc, held, open - 1, open) + 1, None);
    }
    let first = doc
        .tokens
        .get(at)
        .map(|t| t.text.clone())
        .unwrap_or_default();
    if first == "[" {
        let Some(close) = matching_close(&doc.tokens, at, "[", "]") else {
            return (unread(doc, at, end), None);
        };
        let has_objects = (at + 1..close).any(|k| type_open(&doc.tokens, k).is_some());
        if has_objects {
            let mut k = at + 1;
            while k < close {
                if let Some(open) = type_open(&doc.tokens, k) {
                    k = object(doc, held.clone(), open - 1, open) + 1;
                } else {
                    k += 1;
                }
            }
            return (close + 1, None);
        }
        // The list itself, or what a call on it answers (`[a, b].join()`).
        let stop = expression_end(&doc.tokens, at, end);
        return (stop, Some(at..stop));
    }
    if handler_name(name) {
        return handler(doc, object_at, name, at, end);
    }
    if first == "{" {
        let Some(close) = matching_close(&doc.tokens, at, "{", "}") else {
            return (unread(doc, at, end), None);
        };
        return (close + 1, Some(at..close + 1));
    }
    let stop = expression_end(&doc.tokens, at, end);
    (stop, Some(at..stop))
}

/// A handler's code: a block, a function, an arrow, or an expression.
fn handler(
    doc: &mut Doc,
    object_at: usize,
    name: &str,
    at: usize,
    end: usize,
) -> (usize, Option<Range<usize>>) {
    let line = doc.tokens[at].line;
    let mut taken = UnitParams::default();
    let mut start = at;
    if doc.tokens[at].text == "function" {
        let Some(open_paren) = (at..end).find(|k| doc.tokens[*k].text == "(") else {
            return (unread(doc, at, end), None);
        };
        let Some(close_paren) = matching_close(&doc.tokens, open_paren, "(", ")") else {
            return (unread(doc, at, end), None);
        };
        taken = unit_params(&doc.tokens[open_paren + 1..close_paren], open_paren + 1);
        start = close_paren + 1;
    } else if doc.tokens[at].text == "("
        && let Some(close_paren) = matching_close(&doc.tokens, at, "(", ")")
        && doc
            .tokens
            .get(close_paren + 1)
            .is_some_and(|t| t.text == "=>")
    {
        taken = unit_params(&doc.tokens[at + 1..close_paren], at + 1);
        start = close_paren + 2;
    } else if is_name(&doc.tokens[at].text)
        && doc.tokens.get(at + 1).is_some_and(|t| t.text == "=>")
    {
        taken = unit_params(&doc.tokens[at..=at], at);
        start = at + 2;
    }
    let (body, after) = if doc.tokens.get(start).is_some_and(|t| t.text == "{") {
        match matching_close(&doc.tokens, start, "{", "}") {
            Some(close) => (start + 1..close, close + 1),
            None => return (unread(doc, at, end), None),
        }
    } else {
        let stop = expression_end(&doc.tokens, start, end);
        (start..stop, stop)
    };
    doc.units.push(Unit {
        object: object_at,
        kind: UnitKind::Handler,
        name: name.to_string(),
        params: taken.params,
        bound: taken.bound,
        evaluated: taken.evaluated,
        body,
        line,
    });
    (after, None)
}

/// Where an expression starting at `at` ends: at a `,` / `;` or a closing
/// bracket of its enclosing list, or at a line break no operator carries
/// across. The import graph has its own (`gate::plan::loads` says why the
/// two are not one).
pub(crate) fn expression_end(tokens: &[Token], at: usize, end: usize) -> usize {
    let mut depth = 0usize;
    let mut k = at;
    while k < end {
        let text = tokens[k].text.as_str();
        if k > at
            && depth == 0
            && tokens[k].line != tokens[k - 1].line
            && !carries_on(&tokens[k - 1].text)
            && !carried_from(text)
        {
            return k;
        }
        match text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                if depth == 0 {
                    return k;
                }
                depth -= 1;
            }
            "," | ";" if depth == 0 => return k,
            _ => {}
        }
        k += 1;
    }
    end
}

/// Whether a line ending on `text` goes on to the next.
fn carries_on(text: &str) -> bool {
    if text.starts_with('`') && text.ends_with("${") {
        return true;
    }
    if is_name(text)
        || text.starts_with('"')
        || text.starts_with('\'')
        || text.starts_with('`')
        || text.starts_with('}')
        || text.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        return false;
    }
    !matches!(text, ")" | "]" | "}" | "++" | "--")
}

/// Whether a line starting on `text` continues the one before.
fn carried_from(text: &str) -> bool {
    text.starts_with('}') && text.len() > 1
        || matches!(
            text,
            "." | "?"
                | ":"
                | "+"
                | "-"
                | "*"
                | "/"
                | "%"
                | "&&"
                | "||"
                | "??"
                | "==="
                | "!=="
                | "=="
                | "!="
                | "<"
                | ">"
                | "<="
                | ">="
                | "&"
                | "|"
                | "^"
        )
}

#[cfg(test)]
mod tests {
    use super::{Doc, Place, parse};

    /// The names the object at `at` binds, its groups' and the handlers'
    /// left to their own lists.
    fn bound(doc: &Doc, at: usize) -> Vec<&str> {
        doc.objects[at]
            .bindings
            .iter()
            .map(|(name, _)| name.as_str())
            .collect()
    }

    #[test]
    fn an_object_says_where_its_declaration_stands() {
        let doc = parse(
            "Pane.qml",
            "Item {\n    component Line: Text {\n    }\n    property Timer wait: Timer {\n    }\n    \
             data: [\n        Row {\n        }\n    ]\n    Ui.Box {\n        \
             Behavior on anchors.topMargin {\n        }\n    }\n}\n",
        );
        let stands: Vec<_> = doc
            .objects
            .iter()
            .map(|object| {
                let parent = object.parent.map(|at| doc.objects[at].ty.as_str());
                (
                    object.ty.as_str(),
                    object.line,
                    parent,
                    object.place.clone(),
                )
            })
            .collect();
        let value = |name: &str| Place::Value(name.to_string());
        assert_eq!(
            stands,
            [
                ("Item", 1, None, Place::Root),
                ("Text", 2, None, Place::Component("Line".to_string())),
                ("Timer", 4, Some("Item"), value("wait")),
                ("Row", 7, Some("Item"), value("data")),
                ("Box", 10, Some("Item"), Place::Child),
                ("Behavior", 11, Some("Box"), Place::On),
            ]
        );
        assert_eq!(doc.unread, []);
    }

    #[test]
    fn every_member_is_read_by_its_whole_name_and_to_its_end() {
        let doc = parse(
            "Pane.qml",
            "Item {\n    palette {\n        mid: one\n        active {\n            text: two\n        \
             }\n    }\n    said: [a, b].filter(part => part !== \"\")\n                .join()\n    \
             property: \"x\"\n    required text\n    readonly property int last: 1\n}\n",
        );
        assert_eq!(
            bound(&doc, 0),
            ["palette.mid", "palette.active.text", "said", "property"]
        );
        let said = &doc.objects[0].bindings[2].1;
        assert_eq!(doc.tokens[said.end - 3].text, "join");
        assert_eq!(doc.objects[0].props.len(), 1);
        assert_eq!(doc.unread, []);
    }

    #[test]
    fn a_line_that_is_no_member_is_named() {
        let doc = parse("Pane.qml", "Item {\n    ) lost\n    height: 3\n}\n");
        assert_eq!(bound(&doc, 0), ["height"]);
        assert_eq!(doc.unread, [2]);
    }
}
