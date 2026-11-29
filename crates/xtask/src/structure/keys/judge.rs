//! The check's entries, and what objects' own bodies do against the rule.

use std::path::Path;

use super::super::labels::Finding;
use super::maps::judge_maps;
use super::read::{
    BUTTONS, Binding, File, Kind, MENUS, Object, RULE, TOGGLES, Tree, key_literal, literal,
};
use super::script::{judge_bare, judge_script, judge_templates};

/// Where the QML is read, from the tree's root.
pub(super) const READ: &[&str] = &[
    "crates/platitude-app/src/ui",
    "crates/platitude-app/src/auto",
    "crates/platitude-app/tests/qml",
];

/// Qt's button that opens a card: its `text` is the card's `title`.
const CARD_ROW: &str = "MenuItem";

/// Qt's grouped properties with a `text` that is no words (`palette.text`,
/// a colour).
const GROUPS: &[&str] = &["palette"];

/// One failure per line against the rule, and how many QML files were read.
pub(crate) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let files = all(root)?;
    let tree = Tree::of(&files);
    let mut failures = Vec::new();
    for file in &files {
        for finding in judge(file, &tree) {
            failures.push(format!("{}:{}: {}", file.shown, finding.line, finding.what));
        }
    }
    Ok((failures, files.len()))
}

/// What one file does against the rule, the others read off the disk for
/// which parts are controls: the reading the post-write hook makes while the
/// edit is still in hand. `shown` is the file's path from the tree's root.
pub(crate) fn findings(root: &Path, shown: &str, text: &str) -> Vec<Finding> {
    if !READ.iter().any(|dir| shown.starts_with(&format!("{dir}/"))) {
        return Vec::new();
    }
    let Ok(mut files) = all(root) else {
        return Vec::new();
    };
    files.retain(|file| file.shown != shown);
    files.push(File::of(shown, text));
    let tree = Tree::of(&files);
    files
        .last()
        .map(|file| judge(file, &tree))
        .unwrap_or_default()
}

/// Every QML file read, by its path from the tree's root.
fn all(root: &Path) -> Result<Vec<File>, String> {
    let mut files = Vec::new();
    for dir in READ {
        let mut paths = Vec::new();
        super::super::collect(&root.join(dir), &mut paths)?;
        paths.sort();
        paths.retain(|path| path.extension().is_some_and(|e| e == "qml"));
        for path in &paths {
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            files.push(File::of(&super::super::relative(root, path), &text));
        }
    }
    Ok(files)
}

/// The one line a base writes Qt's words with, its root's id `id`: none on
/// a control that toggles, which takes no key.
fn canonical(base: &str, id: Option<&str>) -> Option<String> {
    if TOGGLES.contains(&base) {
        return Some("\"\"".to_string());
    }
    let id = id?;
    let mark = format!("Words.keyMark({id}.liveKey)");
    Some(if base == CARD_ROW {
        format!("{id}.subMenu !== null ? {id}.subMenu.title : {mark}")
    } else {
        mark
    })
}

/// An expression with its runs of white space made one space.
fn squeezed(expr: &str) -> String {
    expr.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// An expression with the white space outside its strings taken out.
fn tight(expr: &str) -> String {
    let mut out = String::new();
    let mut quote = None;
    for c in expr.chars() {
        match quote {
            Some(open) => {
                out.push(c);
                if c == open {
                    quote = None;
                }
            }
            None if matches!(c, '"' | '\'' | '`') => {
                quote = Some(c);
                out.push(c);
            }
            None if c.is_whitespace() => {}
            None => out.push(c),
        }
    }
    out
}

/// Everything one file does against the rule, in line order.
pub(super) fn judge(file: &File, tree: &Tree) -> Vec<Finding> {
    let mut found = Vec::new();
    for at in 0..file.objects.len() {
        judge_object(file, tree, at, &mut found);
        judge_writer(file, tree, at, &mut found);
    }
    judge_script(file, tree, &mut found);
    judge_bare(file, tree, &mut found);
    judge_templates(file, &mut found);
    judge_maps(file, tree, &mut found);
    found.extend(file.crowded.iter().map(|line| Finding {
        line: *line,
        what: format!(
            "part of the line goes unread — a body is read here line by line: one object to a line, opened \
             first on the line naming it, and nothing after a `}}` closing back into a body or after a member's \
             value on the lines it goes on over ({RULE})"
        ),
    }));
    found.sort_by_key(|finding| finding.line);
    found
}

/// What one object's own body does against the rule.
fn judge_object(file: &File, tree: &Tree, at: usize, found: &mut Vec<Finding>) {
    let object = &file.objects[at];
    let kind = tree.kind(file.resolve(&object.kind));
    if let Some(kind) = kind {
        judge_words(file, tree, at, kind, found);
    }
    for binding in &object.bindings {
        judge_binding(file, tree, object, binding, found);
    }
    judge_toggling(file, tree, object, kind, found);
    if object.kind == "ComboBox" && !object.bindings.iter().any(|b| b.name == "delegate") {
        found.push(Finding {
            line: object.line,
            what: format!(
                "a `ComboBox` left to the style's rows, buttons whose `text` is the model's words: give it a \
                 `delegate` that writes no `text` ({RULE})"
            ),
        });
    }
}

/// A control's Qt words its own body writes: the one line of a base's root
/// alone.
fn judge_words(file: &File, tree: &Tree, at: usize, kind: Kind, found: &mut Vec<Finding>) {
    let object = &file.objects[at];
    let markup = kind.markup();
    let base = at == 0
        && (BUTTONS.contains(&object.kind.as_str()) || MENUS.contains(&object.kind.as_str()));
    let line = canonical(&object.kind, object.id.as_deref());
    let toggles = tree.rooted_in(file.resolve(&object.kind), TOGGLES);
    for binding in object.bindings.iter().filter(|b| b.name == markup) {
        if base
            && binding.declared.is_none()
            && line.as_deref() == Some(squeezed(&binding.expr).as_str())
        {
            judge_base(object, kind, found);
            continue;
        }
        let what = if toggles {
            format!(
                "writes the `text` of a `{}`, a control that toggles — Qt reads that string as an access key's \
                 markup, and a key on it clicks without toggling (`QQuickAbstractButton::event`), so it stays \
                 `\"\"`, written on the root of the part's base and nowhere else: give the part its `words` ({RULE})",
                object.kind
            )
        } else {
            format!(
                "writes the `{markup}` of a `{}` — Qt reads that string as an access key's markup, so it holds \
                 the key alone, written on the root of the part's base and nowhere else \
                 (`{markup}: Words.keyMark(<id>.liveKey)`): give the part its `words` ({RULE})",
                object.kind
            )
        };
        found.push(Finding {
            line: binding.line,
            what,
        });
    }
}

/// What a base's root owes for writing Qt's words: its words, drawn and
/// named, and — on one that takes a key — the key and the key Qt is handed.
fn judge_base(object: &Object, kind: Kind, found: &mut Vec<Finding>) {
    let toggles = TOGGLES.contains(&object.kind.as_str());
    let has = |name: &str| object.bindings.iter().any(|b| b.name == name);
    let declared = |name: &str| {
        object
            .bindings
            .iter()
            .find(|b| b.name == name && b.declared.is_some())
    };
    let keys = ["accessKey", "liveKey"];
    let mut missing: Vec<String> = ["words"]
        .iter()
        .chain(keys.iter().filter(|_| !toggles))
        .filter(|name| declared(name).is_none())
        .map(|name| format!("`property … {name}`"))
        .collect();
    if kind == Kind::Button {
        if !has("contentItem") {
            missing.push("a `contentItem` drawing `words` (the style's draws `text`)".to_string());
        }
        if !has("Accessible.name") {
            missing.push("`Accessible.name` (Qt names a button after `text`)".to_string());
        }
    }
    if !missing.is_empty() {
        found.push(Finding {
            line: object.line,
            what: format!(
                "a base writing Qt's `{}` lacks {} ({RULE})",
                kind.markup(),
                missing.join(", ")
            ),
        });
    }
    if toggles {
        for binding in keys.iter().filter_map(|name| declared(name)) {
            found.push(Finding {
                line: binding.line,
                what: format!(
                    "a `{}` declares `{}` — Qt hands a control's key to `trigger()`, which clicks it without \
                     toggling it (`QQuickAbstractButton::event`): a control that toggles takes no key ({RULE})",
                    object.kind, binding.name
                ),
            });
        }
    } else if let (Some(live), Some(id)) = (declared("liveKey"), object.id.as_deref()) {
        judge_live_key(live, id, found);
    }
}

/// The key a base hands Qt: read-only, and its own key or none.
fn judge_live_key(live: &Binding, id: &str, found: &mut Vec<Finding>) {
    let key = format!("{id}.accessKey");
    let expr = tight(&live.expr);
    let shaped = expr == key
        || expr
            .strip_suffix(&format!("?{key}:\"\""))
            .is_some_and(|when| !when.is_empty() && !when.contains('?'));
    if !shaped || !live.declared.is_some_and(|declared| declared.readonly) {
        found.push(Finding {
            line: live.line,
            what: format!(
                "`liveKey` is the key Qt is handed: read-only, and `{key}` or none \
                 (`readonly property string liveKey: <when> ? {key} : \"\"`) — a key is never made from words \
                 ({RULE})"
            ),
        });
    }
}

/// What one binding of an object's own body does against the rule.
fn judge_binding(
    file: &File,
    tree: &Tree,
    object: &Object,
    binding: &Binding,
    found: &mut Vec<Finding>,
) {
    if binding.declared.is_some_and(|declared| declared.alias) {
        judge_alias(file, tree, binding, found);
        return;
    }
    // A binding on another object through its id (`PropertyChanges { go.text: … }`, `go { text: … }`).
    let (target, name) = binding
        .name
        .rsplit_once('.')
        .map_or((None, binding.name.as_str()), |(target, name)| {
            (Some(target), name)
        });
    if name == "accessKey" {
        judge_key(binding, found);
    }
    if let Some(target) = target
        && (name == "text" || name == "title")
    {
        let what = match file.kind_of_id(target) {
            Some(kind)
                if tree
                    .kind(file.resolve(kind))
                    .is_some_and(|kind| kind.markup() == name) =>
            {
                format!(
                    "binds the `{name}` of `{target}` — Qt reads that string as an access key's markup: give the \
                 part its `words` ({RULE})"
                )
            }
            None if target.starts_with(char::is_lowercase)
                && !GROUPS.contains(&target.split('.').next().unwrap_or(target)) =>
            {
                format!(
                    "binds `{name}` on `{target}`, which no id of the file names — the check cannot see it is no \
                     control: name it by its id ({RULE})"
                )
            }
            _ => String::new(),
        };
        if !what.is_empty() {
            found.push(Finding {
                line: binding.line,
                what,
            });
        }
    }
    if binding.name == "popupType" && binding.expr.contains("Popup.Native") {
        found.push(Finding {
            line: binding.line,
            what: format!(
                "hands a `{}` to the platform (`Popup.Native`), which reads its rows' `text` as markup \
                 itself ({RULE})",
                object.kind
            ),
        });
    }
}

/// A key an object's own body gives: a capital letter or a digit written as
/// it is, or none — declared with no value.
fn judge_key(binding: &Binding, found: &mut Vec<Finding>) {
    let what = match binding.declared {
        Some(declared) if declared.required => format!(
            "makes `accessKey` required, for a model to fill — a key is written as it is where the part stands \
             ({RULE})"
        ),
        Some(_) if binding.expr.is_empty() => return,
        _ if key_literal(&binding.raw) => return,
        _ => format!(
            "gives `accessKey` something other than a capital letter or a digit written as it is (`{}`) — a key \
             is never made from words ({RULE})",
            binding.raw
        ),
    };
    found.push(Finding {
        line: binding.line,
        what,
    });
}

/// An alias of a key, or of a control's Qt words: a key is aliased under its
/// own name and nothing else under that name, for its values to be read as
/// a key's; the words are never aliased.
fn judge_alias(file: &File, tree: &Tree, binding: &Binding, found: &mut Vec<Finding>) {
    let target = binding.expr.trim();
    let aliased = target.rsplit_once('.');
    if target.is_empty() {
        return;
    }
    if binding.name == "accessKey" && aliased.is_none_or(|(_, property)| property != "accessKey") {
        found.push(Finding {
            line: binding.line,
            what: format!(
                "an alias named `accessKey` of `{target}`, which is no key — a key is a capital letter or a \
                 digit written as it is where the part stands: declare `property string accessKey` ({RULE})"
            ),
        });
        return;
    }
    let Some((head, property)) = aliased else {
        return;
    };
    let id = head.split('.').next().unwrap_or(head);
    let what = if property == "accessKey" && binding.name != "accessKey" {
        format!(
            "an alias of a key under another name (`{}`), whose values the check does not read as a key's: name \
             it `accessKey` ({RULE})",
            binding.name
        )
    } else if file
        .kind_of_id(id)
        .and_then(|kind| tree.kind(file.resolve(kind)))
        .is_some_and(|kind| kind.markup() == property)
    {
        format!(
            "an alias of the `{property}` of `{id}` — Qt reads that string as an access key's markup: alias its \
             `words` ({RULE})"
        )
    } else {
        return;
    };
    found.push(Finding {
        line: binding.line,
        what,
    });
}

/// A key given to a control that toggles — one of Qt's, or a button made
/// checkable; a menu's row toggles as its letter is pressed.
fn judge_toggling(
    file: &File,
    tree: &Tree,
    object: &Object,
    kind: Option<Kind>,
    found: &mut Vec<Finding>,
) {
    let resolved = file.resolve(&object.kind);
    let checkable = kind == Some(Kind::Button)
        && !tree.rooted_in(resolved, &[CARD_ROW])
        && object
            .bindings
            .iter()
            .any(|b| b.name == "checkable" && b.expr.trim() != "false");
    if !checkable && !tree.rooted_in(resolved, TOGGLES) {
        return;
    }
    let keys = object.bindings.iter().filter(|b| {
        b.name == "accessKey" && b.declared.is_none() && !matches!(literal(&b.raw), Some(("", _)))
    });
    for key in keys {
        found.push(Finding {
            line: key.line,
            what: format!(
                "gives a key to a `{}` that toggles — Qt hands a control's key to `trigger()`, which clicks it \
                 without toggling it (`QQuickAbstractButton::event`): a control that toggles takes no key ({RULE})",
                object.kind
            ),
        });
    }
}

/// The values an object writing another's properties writes: its own
/// `value` / `to` / `from`, and — on a `Behavior` — those of the animations
/// in it.
fn values(file: &File, at: usize) -> Vec<&Binding> {
    let behavior = file.objects[at].kind == "Behavior";
    file.objects
        .iter()
        .enumerate()
        .filter(|(inner, _)| *inner == at || (behavior && file.inside(*inner, at)))
        .flat_map(|(_, object)| &object.bindings)
        .filter(|b| matches!(b.name.as_str(), "value" | "to" | "from"))
        .collect()
}

/// An object writing another's properties: a state's
/// `PropertyChanges { target: … }`, a `Binding`, a `PropertyAction` or an
/// animation naming what it writes (`property` / `properties`), a value
/// source (`Binding on text {`), and a `Behavior` whose animations name a
/// value.
fn judge_writer(file: &File, tree: &Tree, at: usize, found: &mut Vec<Finding>) {
    let object = &file.objects[at];
    let values = values(file, at);
    let mut written: Vec<(String, usize)> = Vec::new();
    match &object.on {
        Some(on) if object.kind == "Behavior" => {
            written.extend(values.first().map(|value| (on.clone(), value.line)));
        }
        Some(on) => written.push((on.clone(), object.line)),
        None => {}
    }
    // The names it writes by anything but one string, read where it writes a control's.
    let mut unnamed = Vec::new();
    for binding in object
        .bindings
        .iter()
        .filter(|b| b.name == "property" || b.name == "properties")
    {
        match literal(&binding.raw).filter(|(_, after)| {
            after.is_empty() || after.starts_with([';', '}']) || after.starts_with("//")
        }) {
            Some((names, _)) => written.extend(
                names
                    .split(',')
                    .map(|name| (name.trim().to_string(), binding.line)),
            ),
            None => unnamed.push(binding),
        }
    }
    if !unnamed.is_empty() && writes_a_control(file, tree, object) {
        for binding in unnamed {
            let written: String = binding
                .raw
                .chars()
                .take(binding.expr.trim().chars().count())
                .collect();
            found.push(Finding {
                line: binding.line,
                what: format!(
                    "a `{}` writing a control names what it writes by an expression (`{written}`) — the check \
                     reads a write by its name: write it as one string ({RULE})",
                    object.kind
                ),
            });
        }
    }
    if object.kind == "PropertyChanges"
        && object
            .bindings
            .iter()
            .any(|b| b.name == "target" || b.name == "targets")
    {
        written.extend(
            object
                .bindings
                .iter()
                .filter(|b| b.name == "text" || b.name == "title")
                .map(|b| (b.name.clone(), b.line)),
        );
    }
    let mut keyed = false;
    for (name, line) in written {
        if name == "accessKey" {
            if !std::mem::replace(&mut keyed, true) {
                judge_key_values(&values, found);
            }
            continue;
        }
        if name != "text" && name != "title" {
            continue;
        }
        let what = match targets(file, tree, object) {
            Ok(kinds) if kinds.iter().flatten().any(|kind| kind.markup() == name) => format!(
                "a `{}` writing the `{name}` of a control — Qt reads that string as an access key's markup: \
                 give the part its `words` ({RULE})",
                object.kind
            ),
            Ok(_) => continue,
            Err(target) => format!(
                "a `{}` writing `{name}` on `{target}`, which no id of the file names — the check cannot see \
                 it is no control: name it by its id ({RULE})",
                object.kind
            ),
        };
        found.push(Finding { line, what });
    }
}

/// The values written to a key: each a capital letter or a digit written as
/// it is.
fn judge_key_values(values: &[&Binding], found: &mut Vec<Finding>) {
    for value in values.iter().filter(|value| !key_literal(&value.raw)) {
        found.push(Finding {
            line: value.line,
            what: format!(
                "writes `accessKey` with something other than a capital letter or a digit written as it is \
                 (`{}`) — a key is never made from words ({RULE})",
                value.raw
            ),
        });
    }
}

/// Whether an object writing another's properties writes them on a control
/// the check can see: its target, one of its targets an id of the file names,
/// or — with none — its parent.
fn writes_a_control(file: &File, tree: &Tree, object: &Object) -> bool {
    let control = |id: &str| {
        file.kind_of_id(id)
            .is_some_and(|kind| tree.kind(file.resolve(kind)).is_some())
    };
    if object.on.is_none() {
        if let Some(target) = object.bindings.iter().find(|b| b.name == "target") {
            return control(target.expr.trim());
        }
        if let Some(list) = object.bindings.iter().find(|b| b.name == "targets") {
            return list
                .expr
                .trim()
                .trim_start_matches('[')
                .trim_end_matches(']')
                .split(',')
                .any(|id| control(id.trim()));
        }
    }
    object
        .parent
        .is_some_and(|at| tree.kind(file.resolve(&file.objects[at].kind)).is_some())
}

/// The kinds of what an object writing another's properties writes them on:
/// a value source's parent, else its `target` / `targets`, else its parent —
/// `None` for what is no control. `Err` holds a target no id of the file names.
fn targets<'a>(
    file: &'a File,
    tree: &Tree,
    object: &'a Object,
) -> Result<Vec<Option<Kind>>, &'a str> {
    let named = |id: &'a str| {
        file.kind_of_id(id)
            .map(|kind| tree.kind(file.resolve(kind)))
            .ok_or(id)
    };
    if object.on.is_none() {
        if let Some(target) = object.bindings.iter().find(|b| b.name == "target") {
            return named(target.expr.trim()).map(|kind| vec![kind]);
        }
        if let Some(list) = object.bindings.iter().find(|b| b.name == "targets") {
            return list
                .expr
                .trim()
                .trim_start_matches('[')
                .trim_end_matches(']')
                .split(',')
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(named)
                .collect();
        }
    }
    Ok(object
        .parent
        .map(|at| tree.kind(file.resolve(&file.objects[at].kind)))
        .into_iter()
        .collect())
}
