//! Qt's access keys left to the keys the app gives, counted by machine
//! (.claude/rules-refs/app-ui.md「名前の `&` はキーにならない」). Qt reads a
//! button's `text` as markup, the letter after a lone `&` the button's key —
//! Alt with it presses the button from anywhere in its window
//! (`QQuickAbstractButton::buttonChange`, `QKeySequence::mnemonic`), and in an
//! open menu the letter alone presses the row (`QQuickMenu::keyPressEvent`);
//! a menu's `title` is the `text` of its row in the menu above
//! (`QQuickMenuItemPrivate::setSubMenu`). Qt has no switch for one control.
//! So that string never holds words: a part rooted in one of Qt's controls —
//! a *base* — takes what it says in `words`, draws it and names it itself,
//! and writes Qt's `text` / `title` on one line of its root, from the key it
//! was given (`Words.keyMark(<id>.liveKey)`, `liveKey` read-only and its
//! `accessKey` or none; a menu row takes its card's title instead, as Qt
//! writes it there itself). Qt hands a key to `trigger()`, which clicks a
//! control without toggling it (`QQuickAbstractButton::event`): a control
//! that toggles takes no key, and its base writes `text: ""`. Counted:
//!
//! * a control's `text` (a menu's `title`) written anywhere but that line —
//!   bound or declared on it (`required text` too: a view's model fills it),
//!   bound through its id (`go.text: …`, `go { text: … }`), changed by a
//!   state (`PropertyChanges { target: go; … }`), written by a `Binding`, a
//!   `PropertyAction` or an animation naming it, by a value source on it
//!   (`Binding on text {`) or a `Behavior` whose animation names a value, set
//!   from script through its id or unqualified in its own body, aliased, put
//!   on it by its id (`Object.assign(go, { … })`), or handed to
//!   `createObject` / `incubateObject` of a component of the file that makes
//!   one — the controls being Qt's buttons, its menu and its action, and every
//!   part rooted in one. A name spelled as a string is read written out
//!   (`go["text"]` as `go.text`, a map's `["text"]: …` as `text: …`), and a
//!   value begun on the line after its name (`text:`, then `row.name`) as
//!   written on it;
//! * what the check cannot see to be no control, counted the same: those
//!   writers aimed at a target no id of the file names, a name bound through
//!   one (`button.text: …`), a map handed to a component none names or to
//!   `setSource`, script setting `text` / `title` unqualified in an object
//!   that holds none (QML looks it up further out), an object made from QML
//!   in a string (`Qt.createQmlObject`), and a line part of which goes unread
//!   — a body is read line by line: an object opened after something else on
//!   it or with its `{` on a line of its own, and anything after a `}`
//!   closing back into a body (a parenthesis or a bracket left open keeps it
//!   in its expression) or after a member's value on the lines it goes on
//!   over;
//! * what the check would read only in part: a writer naming what it writes
//!   on a control by anything but one string, and — in the product and the
//!   harness — a map handed to the maker of a control as anything but a
//!   literal, `null` or a choice between those, and a template literal, whose
//!   `${…}` is read as a string;
//! * a base writing that line without declaring `words` and — on one that
//!   takes a key — `accessKey` and that `liveKey`, or, for a button, leaving
//!   its words to the style (no `contentItem`) or its name to Qt, which takes
//!   it from `text` (no `Accessible.name`);
//! * an `accessKey` given anything but a capital letter or a digit written as
//!   it is, by any of those writers, made required for a model to fill,
//!   aliased under another name or declared as an alias of anything but a
//!   key, or set from script: a key is never made from words; and a key given
//!   to a control that toggles — one of Qt's, or a button made checkable (a
//!   menu's row toggles as its letter is pressed);
//! * a control's `text` / `title` read in the product or the harness, through
//!   its id or unqualified, and those names read unqualified there in an
//!   object that holds none — it is the key, not the words. A test reads it
//!   to see it holds the key alone;
//! * a `ComboBox` left to the style's rows, which are buttons whose `text`
//!   is the model's, and a popup handed to the platform (`Popup.Native`),
//!   which reads its rows' `text` itself.
//!
//! Read in the product, the harness and the QML tests, comments and string
//! contents taken out first. Not read: a control's `text` / `title` script
//! reaches through anything but an id of its own file (a property, `parent`,
//! a function's answer — an `accessKey` set from script is counted whatever
//! reaches it), a map handed in any other shape to a maker no id of the file
//! names or put by `Object.assign` on what none names, a map's key computed
//! by anything but a string, and a writer naming its property by an
//! expression on a target no id names. The window's census checks every
//! control standing in each run's picture for words in Qt's string
//! (`WindowCensus`); where a key comes from is this check's alone.

mod judge;
mod maps;
mod read;
mod script;
#[cfg(test)]
mod tests;

pub(super) use judge::check;
pub(crate) use judge::findings;
pub(crate) use read::RULE;
