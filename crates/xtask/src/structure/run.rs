//! The run: every check asked, and what is said of all they found.

use std::path::Path;

use super::lengths::{
    BACKSTOP, Counted, RULES, check_baseline, check_ledger, comment_share, names, read_ledger, scan,
};
use super::{
    bare_objects, bridgeless, canvases, confined, covered_names, deferrals, door_words, env, keys,
    labels, late_seats, menu_words, modules, placements, popups, relied_messages, singletons,
    textboxes, throwaway, widths,
};

/// One line per failure, and how much was read.
type Answer = Result<(Vec<String>, usize), String>;

/// One question asked of the tree beside the lengths.
struct Check {
    ask: fn(&Path) -> Answer,
    /// What a red run says when every failure is of this kind
    /// ([`verdict`]), after their count.
    red: &'static str,
    /// Where that sends its reader, where `red` does not say so itself.
    rule: Option<&'static str>,
    /// What a green run says of what was read, after its count.
    green: &'static str,
}

/// Said by the two checks of one rule, which a red run counts together.
const SHIPPED_LACKS: &str =
    "file(s) reaching for something a shipped build does not carry (.claude/rules/app-ui.md)";

/// In the order a run says them.
const CHECKS: [Check; 20] = [
    Check {
        ask: modules::check,
        red: SHIPPED_LACKS,
        rule: None,
        green: "harness types out of the product's reach",
    },
    Check {
        ask: singletons::check,
        red: "singleton(s) out of their module, or file(s) reading one they do not import or \
              importing one they do not read (.claude/rules/app-ui.md「QML モジュール」)",
        rule: None,
        green: "QML files importing the singletons they read and no others",
    },
    Check {
        ask: env::check,
        red: SHIPPED_LACKS,
        rule: None,
        green: "app files off the environment",
    },
    Check {
        ask: popups::check,
        red: "line(s) closing a popup that is not theirs to close \
              (.claude/rules-refs/app-ui.md「メニューを閉じるのは自分」)",
        rule: None,
        green: "product files closing nothing but their own",
    },
    Check {
        ask: textboxes::check,
        red: "line(s) a text box leaves to the style's menu or to nothing \
              (.claude/rules-refs/app-ui.md「`FieldMenu` = 文字の欄の右クリック」)",
        rule: None,
        green: "text boxes handing their menu and their key to the product's",
    },
    Check {
        ask: canvases::check,
        red: "bare `Canvas`(es) that `Ink.owed` never counts",
        rule: Some(canvases::RULE),
        green: "product files drawing their marks on InkCanvas alone",
    },
    Check {
        ask: labels::check,
        red: "line(s) drawing input with a label that guesses its format, or naming a format \
              outside the parts that draw markup",
        rule: Some(labels::RULE),
        green: "product files drawing input with PlainTextLabel alone",
    },
    Check {
        ask: keys::check,
        red: "line(s) writing a control's `text` / `title`, which Qt reads as an access key's \
              markup, past the one line of its base, reading it for words, or making a key of \
              anything but a capital letter or a digit written as it is",
        rule: Some(keys::RULE),
        green: "QML files leaving Qt's access keys to the keys the app gives",
    },
    Check {
        ask: relied_messages::check,
        red: "line(s) matching git's words against a literal outside the table \
              (internal-docs/gitの扱い.md §git の文言に依存する判定)",
        rule: None,
        green: "core functions reading git's words through the table",
    },
    Check {
        ask: throwaway::check,
        red: "spelling(s) standing a tree under the throwaway folder where no sweep reads it, or \
              excusing one that is gone (`structure::throwaway`)",
        rule: None,
        green: "tooling files standing their throwaway trees where a sweep reads",
    },
    Check {
        ask: menu_words::check,
        red: "menu word(s) out of step — the QML's with core's, a row's with what the row keeps, \
              the drawer's warning with `verify::gaps`: a reason with no sentence greys its row \
              with nothing said, a warning compared with a word core never gives lets its press \
              go unwarned, a row's own `enabled` leaves it a stop for the keys off show \
              (`structure::menu_words`)",
        rule: None,
        green: "product files asking the menus in core's words",
    },
    Check {
        ask: confined::check,
        red: "line(s) spelling a text outside the one file it belongs to \
              (`structure::confined`)",
        rule: None,
        green: "product files leaving each confined text to its one file",
    },
    Check {
        ask: door_words::check,
        red: "door word(s) out of step — the QML's with the tab's `door_of`: a word it has no \
              door for waits on every write out (`structure::door_words`)",
        rule: None,
        green: "QML files asking the doors in the tab's words",
    },
    Check {
        ask: placements::check,
        red: "line(s) writing again a placement a part works out",
        rule: Some(placements::RULE),
        green: "product files leaving each part's placement to the part",
    },
    Check {
        ask: deferrals::check,
        red: "QML function(s) handed to `Qt.callLater`, which run on a page taken down meanwhile",
        rule: Some(deferrals::RULE),
        green: "QML files putting no QML function off by Qt.callLater itself",
    },
    Check {
        ask: bare_objects::check,
        red: "`QtObject` part(s) no property of their owner's holds, or line(s) that cannot be placed",
        rule: Some(bare_objects::RULE),
        green: "QML files holding each QtObject part by a property",
    },
    Check {
        ask: covered_names::check,
        red: "property(ies) declared under a name a QML base of the object's has, which leaves \
              the name answering two things",
        rule: Some(covered_names::RULE),
        green: "QML files declaring no property under a QML base's name",
    },
    Check {
        ask: late_seats::check,
        red: "read(s) into a seat built late that may not be built yet",
        rule: Some(late_seats::RULE),
        green: "product files building each late seat before they read into it",
    },
    Check {
        ask: bridgeless::check,
        red: "line(s) bringing the bridge into what the application holds of a write",
        rule: Some(bridgeless::RULE),
        green: "files of the app's ops naming no bridge",
    },
    Check {
        ask: widths::check,
        red: "QML file(s) with more lines past the width than they are pinned at",
        rule: Some(widths::RULE),
        green: "QML files and scripts with no more lines past the width than their pins",
    },
];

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
    let (pinned, over) = check_baseline(&root, &rest)?;
    failures.extend(over);

    let mut of_a_kind = Vec::new();
    let mut greens = String::new();
    for check in &CHECKS {
        let (found, read) = (check.ask)(&root)?;
        of_a_kind.push((check, found.len()));
        failures.extend(found);
        greens.push_str(&format!(", {read} {}", check.green));
    }

    for failure in &failures {
        println!("structure: {failure}");
    }
    if !failures.is_empty() {
        return Err(verdict(&of_a_kind, failures.len()));
    }
    let code: usize = counted.iter().map(|file| file.code).sum();
    let physical: usize = counted.iter().map(|file| file.physical).sum();
    println!(
        "structure: {} files counted, {code} code lines in {physical} physical ({}% comment and \
         blank), {} on the ledger, {pinned} pinned by the baseline{greens} — PASS",
        counted.len(),
        comment_share(physical, code),
        ledgered.len()
    );
    Ok(())
}

/// What a red run says of its `total` failures, given how many each check
/// found: a kind's own words when every one is of that kind, the length's
/// otherwise.
fn verdict(found: &[(&Check, usize)], total: usize) -> String {
    let of = |red: &str| -> usize {
        found
            .iter()
            .filter(|(check, _)| check.red == red)
            .map(|(_, count)| count)
            .sum()
    };
    found
        .iter()
        .find(|(check, _)| of(check.red) == total)
        .map_or_else(
            || format!("{total} file(s) over the length they are held to ({RULES} §長さの閾値)"),
            |(check, _)| match check.rule {
                Some(rule) => format!("{total} {} ({rule})", check.red),
                None => format!("{total} {}", check.red),
            },
        )
}

#[cfg(test)]
mod tests {
    use super::{CHECKS, Check, SHIPPED_LACKS, verdict};

    /// `count` failures of each check whose `red` is `red`, none of the
    /// others, and `lengths` of the files' lengths.
    fn said(red: &str, count: usize, lengths: usize) -> String {
        let found: Vec<(&Check, usize)> = CHECKS
            .iter()
            .map(|check| (check, if check.red == red { count } else { 0 }))
            .collect();
        let total = lengths + found.iter().map(|(_, count)| count).sum::<usize>();
        verdict(&found, total)
    }

    #[test]
    fn a_run_red_of_one_kind_says_that_kind_s_words() {
        for check in &CHECKS {
            let words = said(check.red, 2, 0);
            assert!(words.contains(check.red), "{words}");
            assert!(
                check.rule.is_none_or(|rule| words.contains(rule)),
                "{words}"
            );
        }
        // The rule two checks share counts the failures of both.
        assert!(said(SHIPPED_LACKS, 2, 0).starts_with("4 "));
    }

    #[test]
    fn a_run_red_of_more_than_one_kind_says_the_length_s() {
        for check in &CHECKS {
            assert!(!said(check.red, 2, 1).contains(check.red));
        }
    }
}
