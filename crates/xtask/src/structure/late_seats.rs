//! What stands in a seat built late is asked for nothing before the seat is
//! built (.claude/rules-refs/app-ui.md「窓が黙って実体化するダイアログは
//! Loader の後ろに置く」): its door sets `active` and calls in on the next
//! line, and a door that forgets to finds `item` null. A person meets that
//! at the first opening; no run of a verb shows it of a seat the harness has
//! built from the start (`keepBuilt`).
//!
//! A seat built late is a `Loader` with an id whose `active` starts `false`
//! or is bound to a `keepBuilt`, or which the file's own code sets
//! `active = true` on. Its item goes by `seat.item`, by a property of the
//! file's that hands it on as it is (`readonly property var dialog:
//! seat.item`), and by the local either is given to where the local is
//! declared. Wherever one of these is read into (`seat.item.open()`), and
//! where a function answers it (`return seat.item`: the door the callers
//! call in through), the item has to be known to stand:
//!
//! - `seat.active = true` ran before, whichever way the code came;
//! - the item was found not null on that way, by itself or by a property of
//!   the file's that is true only then (`findOpen: seat.item !== null && …`)
//!   — in a condition around the read, left of it in an `&&` or a `||`, or
//!   in a branch that left before it.
//!
//! An item once built stays, so what was known stays known in the closures
//! that run later. An item handed to another object (`menu: seat.item`), or
//! read off its owner by another file, is not followed there: such a reader
//! asks it for null, or is called by the door alone.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

use crate::lex::{Token, matching_close, unparenthesized};
use crate::qml::{Doc, UnitKind, expression_end};

/// The product's QML.
const PRODUCT: &str = "crates/platitude-app/src/ui";
/// Where a failing line sends its reader.
pub(super) const RULE: &str =
    ".claude/rules-refs/app-ui.md「窓が黙って実体化するダイアログは Loader の後ろに置く」";

/// One failure per read of an item that may not stand, and how many product
/// files were read.
pub(super) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let docs = super::qml_docs(root, &[PRODUCT])?;
    let failures = docs
        .iter()
        .flat_map(|doc| {
            unbuilt(doc).into_iter().map(|(line, seat)| {
                format!(
                    "{}:{line}: reads into what stands in `{seat}`, or answers it, where the seat \
                     may not be built yet — `{seat}.active = true` first (the build is \
                     synchronous), or ask the item for null. Over a seat the harness has built \
                     from the start (`keepBuilt`) every verb's run stays green ({RULE})",
                    doc.path
                )
            })
        })
        .collect();
    Ok((failures, docs.len()))
}

/// The reads of `doc` into an item that may not stand: each line with the
/// seat's id, in order.
fn unbuilt(doc: &Doc) -> Vec<(usize, String)> {
    let seats = Seats::of(doc);
    if seats.ids.is_empty() {
        return Vec::new();
    }
    let mut found = BTreeSet::new();
    let mut placed = vec![false; doc.tokens.len()];
    for code in pieces(doc) {
        placed[code.range.clone()].fill(true);
        for (at, seat) in unbuilt_in(&seats, &code) {
            found.insert((doc.tokens[at].line, seat.to_string()));
        }
    }
    // A read in code no piece holds is not known to be safe.
    for at in (0..doc.tokens.len()).filter(|at| !placed[*at]) {
        if let Some((seat, past)) = seats.item_at(at)
            && reads_into(&doc.tokens, past)
        {
            found.insert((doc.tokens[at].line, seat.to_string()));
        }
    }
    found.into_iter().collect()
}

/// A stretch of a file's code: a unit's body, or a property's value.
struct Code {
    range: Range<usize>,
    /// A function's, whose answer its callers read into.
    answers: bool,
}

fn pieces(doc: &Doc) -> Vec<Code> {
    let values = doc.objects.iter().flat_map(|object| {
        let bound = object.bindings.iter().map(|(_, value)| value);
        let declared = object.props.iter().filter_map(|prop| prop.value.as_ref());
        bound.chain(declared).cloned()
    });
    let values = values.map(|range| Code {
        range,
        answers: false,
    });
    let units = doc.units.iter().map(|unit| Code {
        range: unit.body.clone(),
        answers: unit.kind == UnitKind::Function,
    });
    values.chain(units).collect()
}

/// The reads in `code` into an item that may not stand, with its seat.
fn unbuilt_in<'a>(seats: &Seats<'a>, code: &Code) -> Vec<(usize, &'a str)> {
    let tokens = &seats.doc.tokens;
    let read = |at, past| {
        reads_into(tokens, past) || code.answers && answered(tokens, at, past, code.range.end)
    };
    let mut found = Vec::new();
    for at in code.range.clone() {
        let Some((seat, past)) = seats.item_at(at) else {
            continue;
        };
        let way = Way {
            seats,
            item: Item::Seat(seat),
        };
        if read(at, past) {
            if !way.stands(code.range.clone(), at) {
                found.push((at, seat));
            }
        } else if let Some(local) = taken_as(tokens, at, past, &code.range)
            && !way.stands(code.range.clone(), at)
        {
            // The local keeps what it was given: a build after that is not
            // its to see, a look at the local itself is.
            let way = Way {
                seats,
                item: Item::Local(local),
            };
            found.extend(
                (past..code.range.end)
                    .filter(|at| way.item_named(*at).is_some_and(|past| read(*at, past)))
                    .find(|at| !way.stands(code.range.clone(), *at))
                    .map(|at| (at, seat)),
            );
        }
    }
    found
}

/// Whether a name ending before `past` is read into: a member, or an
/// element. `?.` asks for null itself.
fn reads_into(tokens: &[Token], past: usize) -> bool {
    tokens
        .get(past)
        .is_some_and(|token| matches!(token.text.as_str(), "." | "["))
}

/// Whether the name `at..past` is the whole of what a `return` answers.
fn answered(tokens: &[Token], at: usize, past: usize, end: usize) -> bool {
    at > 0 && tokens[at - 1].text == "return" && expression_end(tokens, at, end) == past
}

/// The local that is given the name `at..past` and nothing more
/// (`const card = seat.item`).
fn taken_as<'a>(
    tokens: &'a [Token],
    at: usize,
    past: usize,
    within: &Range<usize>,
) -> Option<&'a str> {
    let given = at >= within.start + 3
        && tokens[at - 1].text == "="
        && matches!(tokens[at - 3].text.as_str(), "const" | "let" | "var")
        && expression_end(tokens, at, within.end) == past;
    given.then(|| tokens[at - 2].text.as_str())
}

/// The seats of a file built late, and the properties that speak of their
/// items, by the id of the object that declares each and their name.
struct Seats<'a> {
    doc: &'a Doc,
    ids: BTreeSet<&'a str>,
    /// Those that hand an item on as it is, with its seat.
    handed: BTreeMap<(&'a str, &'a str), &'a str>,
    /// Those true only while an item stands, with its seat.
    telling: BTreeMap<(&'a str, &'a str), &'a str>,
}

impl<'a> Seats<'a> {
    fn of(doc: &'a Doc) -> Self {
        let tokens = &doc.tokens;
        let mut seats = Seats {
            doc,
            ids: BTreeSet::new(),
            handed: BTreeMap::new(),
            telling: BTreeMap::new(),
        };
        for object in doc.objects.iter().filter(|object| object.ty == "Loader") {
            let Some(id) = object.id.as_deref() else {
                continue;
            };
            let held_back = object.bindings.iter().any(|(name, value)| {
                name == "active"
                    && tokens[value.clone()]
                        .last()
                        .is_some_and(|t| matches!(t.text.as_str(), "false" | "keepBuilt"))
            });
            if held_back || (0..tokens.len()).any(|at| builds(tokens, at, id)) {
                seats.ids.insert(id);
            }
        }
        let mut handed = BTreeMap::new();
        let mut telling = BTreeMap::new();
        for object in &doc.objects {
            let Some(owner) = object.id.as_deref() else {
                continue;
            };
            for prop in &object.props {
                let Some(value) = &prop.value else { continue };
                let name = (owner, prop.name.as_str());
                if let Some((seat, past)) = seats.item_at(value.start)
                    && past == value.end
                {
                    handed.insert(name, seat);
                }
                let told = seats.ids.iter().copied().find(|seat| {
                    Way {
                        seats: &seats,
                        item: Item::Seat(seat),
                    }
                    .when(value.clone(), true)
                });
                if let Some(seat) = told {
                    telling.insert(name, seat);
                }
            }
        }
        seats.handed = handed;
        seats.telling = telling;
        seats
    }

    /// The seat whose item the name starting at `at` is, and where the name
    /// ends: `seat.item`, or the property that hands it on.
    fn item_at(&self, at: usize) -> Option<(&'a str, usize)> {
        let (owner, member) = self.member_at(at)?;
        let seat = match self.ids.get(owner) {
            Some(id) if member == "item" => id,
            _ => self.handed.get(&(owner, member))?,
        };
        Some((seat, at + 3))
    }

    /// `owner.member` starting at `at`, where no other name is before it.
    fn member_at(&self, at: usize) -> Option<(&'a str, &'a str)> {
        let tokens = &self.doc.tokens;
        let named = tokens.get(at + 1).is_some_and(|t| t.text == ".")
            && !(at > 0 && tokens[at - 1].text == ".");
        let member = tokens.get(at + 2)?;
        named.then(|| (tokens[at].text.as_str(), member.text.as_str()))
    }
}

/// Whether the statement at `at` builds the seat: `id.active = true`.
fn builds(tokens: &[Token], at: usize, id: &str) -> bool {
    [id, ".", "active", "=", "true"]
        .iter()
        .enumerate()
        .all(|(k, word)| tokens.get(at + k).is_some_and(|t| t.text == *word))
}

/// The item followed along a stretch of code.
#[derive(Clone, Copy)]
enum Item<'a> {
    /// What stands in this seat.
    Seat(&'a str),
    /// What this local was given.
    Local(&'a str),
}

/// Along which the item is known to stand, or not.
struct Way<'s, 'a> {
    seats: &'s Seats<'a>,
    item: Item<'a>,
}

impl Way<'_, '_> {
    fn text(&self, at: usize) -> &str {
        self.seats
            .doc
            .tokens
            .get(at)
            .map_or("", |t| t.text.as_str())
    }

    /// Where the item's name ends, if it starts at `at`.
    fn item_named(&self, at: usize) -> Option<usize> {
        match self.item {
            Item::Seat(id) => {
                let (seat, past) = self.seats.item_at(at)?;
                (seat == id).then_some(past)
            }
            Item::Local(name) => {
                (self.text(at) == name && !(at > 0 && self.text(at - 1) == ".")).then_some(at + 1)
            }
        }
    }

    /// Whether the item stands wherever the statements `block` come to `at`.
    fn stands(&self, block: Range<usize>, at: usize) -> bool {
        let mut from = block.start;
        let mut stood = false;
        while from < block.end {
            // An arm of a `switch` is come to past what the arms above it ran.
            if matches!(self.text(from), "case" | "default") {
                stood = false;
            }
            let to = self.statement_end(from, block.end);
            if at < to {
                return stood || self.in_statement(from..to, at);
            }
            stood = stood || self.leaves_standing(from..to);
            from = to;
        }
        false
    }

    fn in_statement(&self, statement: Range<usize>, at: usize) -> bool {
        match self.text(statement.start) {
            "{" => return self.stands(statement.start + 1..statement.end - 1, at),
            "do" | "try" | "finally" => {
                return self.in_statement(statement.start + 1..statement.end, at);
            }
            _ => {}
        }
        let Some(parts) = self.headed(&statement) else {
            return self.in_expression(statement, at);
        };
        if at < parts.head.end {
            return self.in_expression(parts.head, at);
        }
        let of_a_choice = self.text(statement.start) == "if";
        if parts.body.contains(&at) {
            return of_a_choice && self.when(parts.head, true) || self.in_statement(parts.body, at);
        }
        match parts.other {
            Some(other) => {
                of_a_choice && self.when(parts.head, false) || self.in_statement(other, at)
            }
            None => false,
        }
    }

    /// Whether the item stands once `statement` has run and the code goes on
    /// past it.
    fn leaves_standing(&self, statement: Range<usize>) -> bool {
        match self.text(statement.start) {
            "{" => {
                let block = statement.start + 1..statement.end - 1;
                let mut from = block.start;
                while from < block.end {
                    let to = self.statement_end(from, block.end);
                    if self.leaves_standing(from..to) {
                        return true;
                    }
                    from = to;
                }
                false
            }
            "if" => {
                let Some(parts) = self.headed(&statement) else {
                    return false;
                };
                let taken = self.when(parts.head.clone(), true)
                    || self.goes_away(parts.body.clone())
                    || self.leaves_standing(parts.body);
                let passed = self.when(parts.head, false)
                    || parts.other.is_some_and(|other| {
                        self.goes_away(other.clone()) || self.leaves_standing(other)
                    });
                taken && passed
            }
            _ => match self.item {
                Item::Seat(id) => builds(&self.seats.doc.tokens, statement.start, id),
                Item::Local(_) => false,
            },
        }
    }

    /// Whether the code never goes on past `statement`.
    fn goes_away(&self, statement: Range<usize>) -> bool {
        match self.text(statement.start) {
            "return" | "throw" | "break" | "continue" => true,
            "{" => {
                let end = statement.end - 1;
                let mut from = statement.start + 1;
                while from < end {
                    let to = self.statement_end(from, end);
                    if self.goes_away(from..to) {
                        return true;
                    }
                    from = to;
                }
                false
            }
            _ => false,
        }
    }

    /// Where the statement starting at `from` ends, past its `;`.
    fn statement_end(&self, from: usize, end: usize) -> usize {
        let tokens = &self.seats.doc.tokens;
        let to = match self.text(from) {
            "{" => matching_close(tokens, from, "{", "}").map_or(end, |close| close + 1),
            "do" | "try" | "finally" => self.statement_end(from + 1, end),
            "if" | "for" | "while" | "switch" | "catch" | "function" => {
                let Some(head) = self.head(from, end) else {
                    return end;
                };
                let body = self.statement_end(head.end + 1, end);
                if self.text(from) == "if" && body < end && self.text(body) == "else" {
                    self.statement_end(body + 1, end)
                } else {
                    body
                }
            }
            "case" | "default" => (from..end)
                .find(|at| self.text(*at) == ":")
                .map_or(end, |at| at + 1),
            "," | ";" => return from + 1,
            _ => expression_end(tokens, from, end).max(from + 1),
        };
        let to = to.min(end);
        if to < end && self.text(to) == ";" {
            to + 1
        } else {
            to
        }
    }

    /// What stands between the parentheses a statement's word opens
    /// (`if (…)`, `function name(…)`).
    fn head(&self, from: usize, end: usize) -> Option<Range<usize>> {
        let open = (from..end).find(|at| self.text(*at) == "(")?;
        let close = matching_close(&self.seats.doc.tokens, open, "(", ")")?;
        (close < end).then_some(open + 1..close)
    }

    /// A statement with a head and a body (`if`, a loop, a function), taken
    /// apart; `None` for any other.
    fn headed(&self, statement: &Range<usize>) -> Option<Headed> {
        if !matches!(
            self.text(statement.start),
            "if" | "for" | "while" | "switch" | "catch" | "function"
        ) {
            return None;
        }
        let head = self.head(statement.start, statement.end)?;
        let body = head.end + 1..self.statement_end(head.end + 1, statement.end);
        let other = (self.text(body.end) == "else" && body.end < statement.end)
            .then(|| body.end + 1..statement.end);
        Some(Headed { head, body, other })
    }

    /// Whether the item stands where the expression `code` comes to `at`.
    fn in_expression(&self, code: Range<usize>, at: usize) -> bool {
        let code = self.own_expression(code, at);
        if let Some((asks, parts)) = self.choice(&code) {
            let head = code.start..asks;
            if at < asks {
                return self.in_operands(head, at);
            }
            let first = at < parts;
            let branch = if first {
                asks + 1..parts
            } else {
                parts + 1..code.end
            };
            return self.when(head, first) || self.in_expression(branch, at);
        }
        self.in_operands(code, at)
    }

    /// The part of `code` that `at` stands in, between the commas, the
    /// assignments, the arrows and the labels around it.
    fn own_expression(&self, code: Range<usize>, at: usize) -> Range<usize> {
        let mut own = code.clone();
        let mut asked = 0usize;
        for k in self.outside_brackets(&code) {
            let text = self.text(k);
            let parts = match text {
                "?" if self.text(k + 1) != "." => {
                    asked += 1;
                    false
                }
                ":" if asked > 0 => {
                    asked -= 1;
                    false
                }
                "," => {
                    asked = 0;
                    true
                }
                ":" | "=>" | "return" | "=" | "+=" | "-=" | "&&=" | "||=" | "??=" => true,
                _ => false,
            };
            if parts && k < at {
                own.start = k + 1;
            } else if text == "," && k > at {
                own.end = k;
                break;
            }
        }
        own
    }

    /// The `?` and the `:` of the choice `code` is.
    fn choice(&self, code: &Range<usize>) -> Option<(usize, usize)> {
        let mut asks = None;
        let mut asked = 0usize;
        for k in self.outside_brackets(code) {
            match self.text(k) {
                "?" if self.text(k + 1) != "." => {
                    asks = asks.or(Some(k));
                    asked += 1;
                }
                ":" if asked == 1 => return asks.map(|asks| (asks, k)),
                ":" if asked > 1 => asked -= 1,
                _ => {}
            }
        }
        None
    }

    /// Whether the item stands where `code`, a chain of `||` and `&&`, comes
    /// to `at`: what stands left of it was false, or true.
    fn in_operands(&self, code: Range<usize>, at: usize) -> bool {
        for (by, left_was) in [("||", false), ("&&", true)] {
            let operands = self.split(&code, by);
            if operands.len() > 1 {
                return operands
                    .into_iter()
                    .take_while(|operand| operand.start <= at)
                    .any(|operand| {
                        if operand.contains(&at) {
                            self.in_operands(operand, at)
                        } else {
                            self.when(operand, left_was)
                        }
                    });
            }
        }
        let tokens = &self.seats.doc.tokens;
        for open in self.outside_brackets(&code) {
            let close = match self.text(open) {
                "(" => ")",
                "[" => "]",
                "{" => "}",
                _ => continue,
            };
            let Some(close) = matching_close(tokens, open, self.text(open), close) else {
                return false;
            };
            if open < at && at < close {
                let body = self.text(open) == "{" && matches!(self.text(open - 1), "=>" | ")");
                return if body {
                    self.stands(open + 1..close, at)
                } else {
                    self.in_expression(open + 1..close, at)
                };
            }
        }
        false
    }

    /// Whether the condition `code` coming out `so` says the item stands.
    fn when(&self, code: Range<usize>, so: bool) -> bool {
        let code = unparenthesized(&self.seats.doc.tokens, code);
        if code.is_empty() || self.choice(&code).is_some() {
            return false;
        }
        for (by, all_hold_where) in [("||", false), ("&&", true)] {
            let mut operands = self.split(&code, by).into_iter();
            if operands.len() > 1 {
                return if so == all_hold_where {
                    operands.any(|operand| self.when(operand, so))
                } else {
                    operands.all(|operand| self.when(operand, so))
                };
            }
        }
        if self.text(code.start) == "!" {
            return self.when(code.start + 1..code.end, !so);
        }
        if so
            && let Some(owned) = self.seats.member_at(code.start)
            && let Item::Seat(id) = self.item
            && self.seats.telling.get(&owned) == Some(&id)
            && code.end == code.start + 3
        {
            return true;
        }
        let Some(past) = self.item_named(code.start) else {
            return false;
        };
        let against_null = past + 2 == code.end && self.text(past + 1) == "null";
        match self.text(past) {
            _ if past == code.end => so,
            "!==" | "!=" => so && against_null,
            "===" | "==" => !so && against_null,
            _ => false,
        }
    }

    /// `code` cut at each `by` outside its brackets.
    fn split(&self, code: &Range<usize>, by: &str) -> Vec<Range<usize>> {
        let mut from = code.start;
        let mut operands = Vec::new();
        for k in self.outside_brackets(code) {
            if self.text(k) == by {
                operands.push(from..k);
                from = k + 1;
            }
        }
        operands.push(from..code.end);
        operands
    }

    /// The tokens of `code` outside its brackets, the opening ones among
    /// them.
    fn outside_brackets(&self, code: &Range<usize>) -> Vec<usize> {
        let mut depth = 0usize;
        let mut outside = Vec::new();
        for k in code.clone() {
            match self.text(k) {
                "(" | "[" | "{" => {
                    if depth == 0 {
                        outside.push(k);
                    }
                    depth += 1;
                }
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                _ if depth == 0 => outside.push(k),
                _ => {}
            }
        }
        outside
    }
}

/// A statement with a head, taken apart.
struct Headed {
    /// Between its parentheses.
    head: Range<usize>,
    body: Range<usize>,
    /// What follows its `else`.
    other: Option<Range<usize>>,
}

#[cfg(test)]
mod tests {
    use super::unbuilt;
    use crate::qml;

    /// The lines of `code`, the members of a pane with a seat built late,
    /// that read into an item that may not stand.
    fn lines(code: &str) -> Vec<usize> {
        let text = format!(
            "Item {{\n{code}\n    id: pane\n    property bool keepBuilt: false\n    readonly property \
             bool open: seat.item !== null && seat.item.open\n    readonly property var card: \
             seat.item\n    Loader {{\n        id: seat\n        active: pane.keepBuilt\n        \
             sourceComponent: Card {{}}\n    }}\n}}\n"
        );
        let doc = qml::parse("Pane.qml", &text);
        assert_eq!(doc.unread, [], "{text}");
        let found = unbuilt(&doc);
        assert!(found.iter().all(|(_, seat)| seat == "seat"), "{found:?}");
        found.into_iter().map(|(line, _)| line - 1).collect()
    }

    #[test]
    fn a_door_that_forgets_to_build_is_found_however_it_calls_in() {
        for (door, line) in [
            ("function ask() {\n    seat.item.open()\n}", 2),
            ("function card() {\n    return seat.item\n}", 2),
            (
                "function ask() {\n    const card = seat.item\n    card.open()\n}",
                3,
            ),
            (
                "function card() {\n    const card = seat.item\n    return card\n}",
                3,
            ),
            ("function ask() {\n    pane.card.open()\n}", 2),
            ("onClicked: pane.up ? seat.item.close() : pane.ask()", 1),
            (
                "onClicked: Qt.callLater(() => {\n    seat.item.open()\n})",
                2,
            ),
            ("readonly property int rows: seat.item.rows", 1),
            ("Text {\n    text: \"\" + seat.item[\"words\"]\n}", 2),
        ] {
            assert_eq!(lines(door), [line], "{door}");
        }
    }

    #[test]
    fn a_build_on_the_way_to_the_read_passes() {
        for door in [
            "function ask() {\n    seat.active = true\n    seat.item.open()\n}",
            "function card() {\n    seat.active = true\n    return seat.item\n}",
            "function ask() {\n    seat.active = true\n    const card = seat.item\n    card.open()\n}",
            "function ask() {\n    if (pane.wanted) {\n        seat.active = true\n        \
             later.ask(() => seat.item.open())\n    }\n}",
            "function ask() {\n    if (seat.item === null)\n        seat.active = true\n    \
             seat.item.open()\n}",
            "function ask(by) {\n    seat.active = true\n    switch (by) {\n    case \"key\":\n        \
             seat.item.open()\n    }\n}",
            "function ask(by) {\n    switch (by) {\n    case \"key\":\n    default:\n        \
             seat.active = true\n        seat.item.open()\n    }\n}",
        ] {
            assert_eq!(lines(door), [], "{door}");
        }
    }

    #[test]
    fn a_build_the_code_may_have_passed_by_is_no_build() {
        for (door, line) in [
            (
                "function ask() {\n    if (pane.wanted)\n        seat.active = true\n    \
                 seat.item.open()\n}",
                4,
            ),
            (
                "function ask() {\n    if (pane.wanted) {\n        seat.active = true\n    } else {\n        \
                 seat.item.open()\n    }\n}",
                5,
            ),
            (
                "function ask() {\n    seat.item.open()\n    seat.active = true\n}",
                2,
            ),
            (
                "function ask() {\n    const card = seat.item\n    seat.active = true\n    card.open()\n}",
                4,
            ),
            (
                "function ask(by) {\n    switch (by) {\n    case \"key\":\n        seat.active = true\n        \
                 return\n    case \"hand\":\n        seat.item.open()\n    }\n}",
                7,
            ),
            (
                "function ask(by) {\n    switch (by) {\n    case \"key\":\n        seat.active = true\n    \
                 default:\n        seat.item.open()\n    }\n}",
                6,
            ),
            (
                "function ask(by) {\n    switch (by) {\n    case 1:\n        seat.active = true\n        \
                 break\n    case seat.item.row:\n        pane.ask()\n    }\n}",
                6,
            ),
        ] {
            assert_eq!(lines(door), [line], "{door}");
        }
    }

    #[test]
    fn an_item_found_not_null_on_the_way_passes() {
        for door in [
            "function drop() {\n    if (seat.item !== null)\n        seat.item.drop()\n}",
            "function drop() {\n    if (seat.item)\n        seat.item.drop()\n}",
            "function drop() {\n    if (!pane.wanted && seat.item !== null)\n        seat.item.drop()\n}",
            "function drop() {\n    if (seat.item === null || pane.held)\n        return\n    \
             seat.item.drop()\n}",
            "function drop(at) {\n    if (!pane.open || seat.item.holds(at))\n        return\n    \
             seat.item.drop()\n}",
            "function drop() {\n    if (pane.wanted) {\n        pane.ask()\n    } else if (seat.item !== null) \
             {\n        seat.item.drop()\n    }\n}",
            "function drop() {\n    const card = seat.item\n    if (card !== null)\n        card.drop()\n}",
            "onClicked: pane.open ? seat.item.close() : pane.ask()",
            "onClicked: if (seat.item) seat.item.close()",
            "readonly property int rows: seat.item !== null ? seat.item.rows : 0",
            "readonly property int rows: seat.item === null ? 0 : seat.item.rows",
            "readonly property string door: pane.up ? \"up\" : seat.item !== null && seat.item.open ? \"card\" \
             : \"\"",
            "readonly property bool told: pane.card !== null && pane.held(1, pane.card.rows[0])",
        ] {
            assert_eq!(lines(door), [], "{door}");
        }
    }

    #[test]
    fn an_item_asked_for_null_elsewhere_is_not_known() {
        for (door, line) in [
            (
                "function drop() {\n    if (seat.item !== null)\n        pane.tell()\n    seat.item.drop()\n}",
                4,
            ),
            (
                "function drop() {\n    if (seat.item !== null || pane.held)\n        seat.item.drop()\n}",
                3,
            ),
            (
                "function drop() {\n    if (seat.item === null && pane.held)\n        return\n    \
                 seat.item.drop()\n}",
                4,
            ),
            ("onClicked: pane.open ? pane.ask() : seat.item.close()", 1),
            (
                "function drop(by) {\n    switch (by) {\n    case \"key\":\n        if (seat.item === null)\n            \
                 return\n        break\n    case \"hand\":\n        seat.item.drop()\n    }\n}",
                8,
            ),
            (
                "readonly property int rows: seat.item !== undefined ? seat.item.rows : 0",
                1,
            ),
        ] {
            assert_eq!(lines(door), [line], "{door}");
        }
    }

    #[test]
    fn an_item_handed_on_or_compared_is_not_read_into() {
        for use_of in [
            "readonly property var dialog: seat.item",
            "Hover {\n    card: seat.item\n}",
            "onClicked: pane.tell(seat.item)",
            "readonly property real top: seat.y",
        ] {
            assert_eq!(lines(use_of), [], "{use_of}");
        }
    }

    /// A `Loader` whose state builds it is no seat built late.
    #[test]
    fn a_seat_is_one_left_to_be_built() {
        let read = |active: &str, more: &str| {
            let text = format!(
                "Item {{\n    id: pane\n    Loader {{\n        id: seat\n        active: {active}\n    \
                 }}\n    onShown: seat.item.open()\n{more}}}\n"
            );
            unbuilt(&qml::parse("Pane.qml", &text)).len()
        };
        let door = "    function build() {\n        seat.active = true\n    }\n";
        assert_eq!(read("false", ""), 1);
        assert_eq!(read("pane.keepBuilt", ""), 1);
        assert_eq!(read("pane.shown", door), 1);
        assert_eq!(read("pane.shown", ""), 0);
    }
}
