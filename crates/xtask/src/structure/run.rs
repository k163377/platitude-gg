//! The run: every check asked, and what is said of all they found.

use super::lengths::{
    BACKSTOP, Counted, RULES, check_baseline, check_ledger, comment_share, names, read_ledger, scan,
};
use super::{
    canvases, confined, door_words, env, keys, labels, menu_words, modules, placements, popups,
    relied_messages, singletons, textboxes, throwaway,
};

/// What a red run says when every failure is of one kind ([`verdict`]),
/// after their count.
const SHIPPED_LACKS: &str =
    "file(s) reaching for something a shipped build does not carry (.claude/rules/app-ui.md)";
const IMPORTS_OUT_OF_STEP: &str = "singleton(s) out of their module, or file(s) reading one \
    they do not import or importing one they do not read (.claude/rules/app-ui.md「QML \
    モジュール」)";
const CLOSING_FOR_OTHERS: &str = "line(s) closing a popup that is not theirs to close \
    (.claude/rules-refs/app-ui.md「メニューを閉じるのは自分」)";
const MESSAGES_STRAYED: &str = "line(s) matching git's words against a literal outside the \
    table (internal-docs/gitの扱い.md §git の文言に依存する判定)";
const MARKS_UNCOUNTED: &str = "bare `Canvas`(es) that `Ink.owed` never counts";
const MENUS_KEPT: &str = "line(s) a text box leaves to the style's menu or to nothing \
    (.claude/rules-refs/app-ui.md「`FieldMenu` = 文字の欄の右クリック」)";
const FORMATS_GUESSED: &str = "line(s) drawing input with a label that guesses its format, or \
    naming a format outside the parts that draw markup";
const KEYS_LOOSE: &str = "line(s) writing a control's `text` / `title`, which Qt reads as an access \
    key's markup, past the one line of its base, reading it for words, or making a key of anything but \
    a capital letter or a digit written as it is";
const TREES_UNSWEPT: &str = "spelling(s) standing a tree under the throwaway folder where no \
    sweep reads it, or excusing one that is gone (`structure::throwaway`)";
const DOORS_OUT_OF_STEP: &str = "door word(s) out of step — the QML's with the tab's \
    `door_of`: a word it has no door for waits on every write out (`structure::door_words`)";
const SPELLINGS_STRAYED: &str = "line(s) spelling a relation's text outside the one file that \
    builds it (`structure::confined`)";
const PLACEMENTS_AGAIN: &str = "line(s) writing again a placement a part works out";
const WORDS_OUT_OF_STEP: &str = "menu word(s) out of step — the QML's with core's, a row's with \
    what the row keeps, the drawer's warning with `verify::gaps`: a reason with no sentence greys \
    its row with nothing said, a warning compared with a word core never gives lets its press go \
    unwarned, a row's own `enabled` leaves it a stop for the keys off show \
    (`structure::menu_words`)";

pub fn run(args: &[String]) -> Result<(), String> {
    if let Some(unknown) = args.first() {
        return Err(format!("unknown option {unknown:?} (structure takes none)"));
    }
    let root = crate::tree::workspace_root();
    let ledger = read_ledger(&root)?;
    let counted = scan(&root)?;

    let mut failures = check_ledger(&ledger, &counted);

    let (ledgered, rest): (Vec<&Counted>, Vec<&Counted>) = counted
        .iter()
        .filter(|file| file.code > BACKSTOP)
        .partition(|file| ledger.iter().any(|entry| names(entry, &file.path)));
    let (pinned, over) = check_baseline(&root, &rest, counted.len())?;
    failures.extend(over);
    let (crossed, harness_types) = modules::check(&root)?;
    let (out_of_step, imports_read) = singletons::check(&root)?;
    let (looked_up, app_files) = env::check(&root)?;
    let (closed_for, product_files) = popups::check(&root)?;
    let (styled_boxes, text_boxes) = textboxes::check(&root)?;
    let (bare_canvases, canvas_files) = canvases::check(&root)?;
    let (guessed_formats, label_files) = labels::check(&root)?;
    let (loose_keys, key_files) = keys::check(&root)?;
    let (stray_messages, word_readers) = relied_messages::check(&root)?;
    let (unswept, tooling_files) = throwaway::check(&root)?;
    let (stray_words, menu_files) = menu_words::check(&root)?;
    let (stray_spellings, confined_files) = confined::check(&root)?;
    let (stray_doors, door_files) = door_words::check(&root)?;
    let (placed_again, placement_files) = placements::check(&root)?;
    let kinds = [
        (crossed.len() + looked_up.len(), SHIPPED_LACKS.to_string()),
        (out_of_step.len(), IMPORTS_OUT_OF_STEP.to_string()),
        (closed_for.len(), CLOSING_FOR_OTHERS.to_string()),
        (stray_messages.len(), MESSAGES_STRAYED.to_string()),
        (styled_boxes.len(), MENUS_KEPT.to_string()),
        (
            bare_canvases.len(),
            format!("{MARKS_UNCOUNTED} ({})", canvases::RULE),
        ),
        (
            guessed_formats.len(),
            format!("{FORMATS_GUESSED} ({})", labels::RULE),
        ),
        (loose_keys.len(), format!("{KEYS_LOOSE} ({})", keys::RULE)),
        (unswept.len(), TREES_UNSWEPT.to_string()),
        (stray_words.len(), WORDS_OUT_OF_STEP.to_string()),
        (stray_spellings.len(), SPELLINGS_STRAYED.to_string()),
        (stray_doors.len(), DOORS_OUT_OF_STEP.to_string()),
        (
            placed_again.len(),
            format!("{PLACEMENTS_AGAIN} ({})", placements::RULE),
        ),
    ];
    failures.extend(crossed);
    failures.extend(out_of_step);
    failures.extend(looked_up);
    failures.extend(closed_for);
    failures.extend(styled_boxes);
    failures.extend(bare_canvases);
    failures.extend(guessed_formats);
    failures.extend(loose_keys);
    failures.extend(stray_messages);
    failures.extend(unswept);
    failures.extend(stray_words);
    failures.extend(stray_spellings);
    failures.extend(stray_doors);
    failures.extend(placed_again);

    for failure in &failures {
        println!("structure: {failure}");
    }
    if failures.is_empty() {
        let code: usize = counted.iter().map(|file| file.code).sum();
        let physical: usize = counted.iter().map(|file| file.physical).sum();
        println!(
            "structure: {} files counted, {code} code lines in {physical} physical \
             ({}% comment and blank), {} on the ledger, {pinned} pinned by the baseline, \
             {harness_types} harness types out of the product's reach, \
             {imports_read} QML files importing the singletons they read and no others, \
             {app_files} app files off the environment, \
             {product_files} product files closing nothing but their own, \
             {text_boxes} text boxes handing their menu and their key to the product's, \
             {canvas_files} product files drawing their marks on InkCanvas alone, \
             {label_files} product files drawing input with PlainTextLabel alone, \
             {key_files} QML files leaving Qt's access keys to the keys the app gives, \
             {word_readers} core functions reading git's words through the table, \
             {tooling_files} tooling files standing their throwaway trees where a sweep reads, \
             {menu_files} product files asking the menus in core's words, \
             {confined_files} product files leaving each relation's spelling to its one file, \
             {door_files} QML files asking the doors in the tab's words, \
             {placement_files} product files leaving each part's placement to the part \
             — PASS",
            counted.len(),
            comment_share(physical, code),
            ledgered.len()
        );
        Ok(())
    } else {
        Err(verdict(&kinds, failures.len()))
    }
}

/// What a red run says of its `total` failures: a kind's own words when
/// every one is of that kind, the length's otherwise.
fn verdict(kinds: &[(usize, String)], total: usize) -> String {
    kinds.iter().find(|(count, _)| *count == total).map_or_else(
        || format!("{total} file(s) over the length they are held to ({RULES} §長さの閾値)"),
        |(count, what)| format!("{count} {what}"),
    )
}
