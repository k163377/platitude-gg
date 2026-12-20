//! The blocks an edit tore off the list they belonged to.

/// The torn blocks of one document as sentences — what the post-write
/// hook says about the file an edit just landed in.
pub(crate) fn findings(text: &str) -> Vec<String> {
    breaks(text)
        .into_iter()
        .map(|found| format!("line {}: {}", found.line, found.kind.say()))
        .collect()
}

/// One tear, at the line to fix — the break itself, where it and the
/// symptom differ.
pub(super) struct Break {
    pub(super) line: usize,
    pub(super) kind: Kind,
}

pub(super) enum Kind {
    OrphanIndent,
    HeadNoBlank,
    /// The line the table left hanging.
    TableInList {
        hanging: usize,
    },
}

impl Kind {
    pub(super) fn say(&self) -> String {
        match self {
            Self::OrphanIndent => "ORPHAN-INDENT: this line is indented under a block that \
                 closed the list above it, so it hangs at a bullet's indent with no bullet — \
                 either wrap it into the paragraph it ends or give it back its bullet"
                .to_string(),
            Self::HeadNoBlank => "HEAD-NO-BLANK: a heading with no blank line over it. Every \
                 heading in this tree stands over one, so a heading that does not is the mark \
                 of an edit that spliced two blocks together — read what is above it before \
                 putting the blank line back"
                .to_string(),
            Self::TableInList { hanging } => format!(
                "TABLE-IN-LIST: this table is written at column 0 inside a list, so it ends \
                 the list and line {hanging} goes on at an indent that continues nothing — \
                 indent the table to the list's own text"
            ),
        }
    }
}

/// The torn blocks of one document.
///
/// The walk carries one question: is a list still open over an indented
/// line. A list opens on a column-0 bullet and only a column-0 block
/// closes it — a table or heading indented inside a list is part of it,
/// and letting one close the list would call every sound bullet under it
/// an orphan. A column-0 line with no blank above is a lazy continuation
/// and leaves the list open.
///
/// Fenced code and the YAML front matter of .claude/rules are skipped:
/// their indents are their own.
pub(super) fn breaks(text: &str) -> Vec<Break> {
    let mut found = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut at = front_matter_end(&lines);

    let mut fenced = false;
    let mut list_open = false;
    // The column-0 table that closed a list, while nothing else has closed
    // one since: an orphan under it is a `TableInList`.
    let mut table_closer: Option<usize> = None;
    let mut in_table = false;
    // The start reads as a blank line: the first heading was spliced onto
    // nothing.
    let mut blank_above = true;
    // One finding per torn block, however many blank lines fall through
    // what hangs under it; cleared at column 0, where the next block begins.
    let mut orphaned = false;

    while at < lines.len() {
        let line = lines[at];
        let number = at + 1;
        at += 1;
        let bare = line.trim_start();

        if bare.starts_with("```") {
            fenced.toggle();
            blank_above = false;
            continue;
        }
        if fenced {
            blank_above = false;
            continue;
        }
        if bare.is_empty() {
            blank_above = true;
            in_table = false;
            continue;
        }
        if line.starts_with([' ', '\t']) {
            if !list_open && !orphaned {
                orphaned = true;
                found.push(match table_closer {
                    Some(table) => Break {
                        line: table,
                        kind: Kind::TableInList { hanging: number },
                    },
                    None => Break {
                        line: number,
                        kind: Kind::OrphanIndent,
                    },
                });
            }
            blank_above = false;
            continue;
        }

        orphaned = false;
        if is_heading(bare) {
            if !blank_above {
                found.push(Break {
                    line: number,
                    kind: Kind::HeadNoBlank,
                });
            }
            list_open = false;
            table_closer = None;
            in_table = false;
        } else if bare.starts_with('|') {
            // Only the opening row answers for the table; the rows under it
            // find the list already shut.
            if !in_table {
                table_closer = list_open.then_some(number);
                in_table = true;
            }
            list_open = false;
        } else if is_bullet(bare) {
            list_open = true;
            table_closer = None;
            in_table = false;
        } else {
            in_table = false;
            if blank_above {
                list_open = false;
                table_closer = None;
            }
        }
        blank_above = false;
    }
    found
}

fn front_matter_end(lines: &[&str]) -> usize {
    if lines.first().map(|line| line.trim_end()) != Some("---") {
        return 0;
    }
    lines[1..]
        .iter()
        .position(|line| line.trim_end() == "---")
        .map_or(0, |close| close + 2)
}

/// An ATX heading: the hashes need a space after them, so a `#` that
/// opens a word is prose.
fn is_heading(bare: &str) -> bool {
    let rest = bare.trim_start_matches('#');
    let hashes = bare.len() - rest.len();
    (1..=6).contains(&hashes) && (rest.is_empty() || rest.starts_with(' '))
}

/// A list marker. It needs its space too, which keeps `---` and a
/// `**bold**` lead out.
fn is_bullet(bare: &str) -> bool {
    if let Some(rest) = bare.strip_prefix(['-', '*', '+']) {
        return rest.starts_with(' ');
    }
    let digits = bare.len() - bare.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    digits > 0 && bare[digits..].starts_with(['.', ')']) && bare[digits + 1..].starts_with(' ')
}

#[cfg(test)]
mod tests {
    use super::{Kind, breaks};

    fn kinds(text: &str) -> Vec<(usize, &'static str)> {
        breaks(text)
            .into_iter()
            .map(|found| {
                let name = match found.kind {
                    Kind::OrphanIndent => "orphan",
                    Kind::HeadNoBlank => "head",
                    Kind::TableInList { .. } => "table",
                };
                (found.line, name)
            })
            .collect()
    }

    /// A sentence whose head was glued onto the paragraph that ended the
    /// block above it and whose tail kept a bullet's indent.
    #[test]
    fn a_line_left_at_a_bullets_indent_under_a_paragraph_is_named() {
        let text = "\
- 印は 2 つ

**チップは枠の内側余白だけが 1 ギャップ**で、バッジが名前から
離れて立つ。重なったチップの一覧も同じ姿になり、hover の地色と
  クリックが外れる
- 突き合わせは ref join 1 本
";
        assert_eq!(kinds(text), vec![(5, "orphan")]);
    }

    /// A finding per line would bury the tear.
    #[test]
    fn a_run_of_orphaned_lines_is_one_finding() {
        let text = "段落。\n  ひとつ\n  ふたつ\n  みっつ\n";
        assert_eq!(kinds(text), vec![(2, "orphan")]);
    }

    /// A table named again for its second paragraph would read as two
    /// tables to move.
    #[test]
    fn a_blank_line_through_the_hanging_text_does_not_earn_a_second_finding() {
        let table = "\
- 印は状態で出入りする:

| 先端を | drop |
|---|---|
| このブランチだけ | 回数押し |

  **見るのは先端であってその行ではない。**

  範囲に merge は無い。
";
        assert_eq!(kinds(table), vec![(3, "table")]);
        assert_eq!(kinds("段落。\n  ひとつ\n\n  ふたつ\n"), vec![(2, "orphan")]);
    }

    /// What separates two tears is a column-0 block, not a blank line.
    #[test]
    fn two_blocks_that_each_tore_something_are_two_findings() {
        let text = "段落ひとつ。\n  字下げ\n段落ふたつ。\n\n  字下げ\n";
        assert_eq!(kinds(text), vec![(2, "orphan"), (5, "orphan")]);
    }

    #[test]
    fn a_heading_with_no_blank_line_over_it_is_named() {
        let text = "\
# 見出し

- 箇条
  続き
### 行が読む答えはどこから来るか

本文。
";
        assert_eq!(kinds(text), vec![(5, "head")]);
    }

    #[test]
    fn the_first_line_and_a_hash_inside_a_word_are_left_alone() {
        assert!(kinds("# 見出し\n\n本文\n").is_empty());
        assert!(kinds("本文。\n#5 は番号であって見出しではない\n").is_empty());
    }

    /// The finding is at the table, which is what to move.
    #[test]
    fn a_column_zero_table_that_leaves_the_list_hanging_is_named() {
        let text = "\
- 印は状態で出入りする:

| 先端を | drop | 理由 |
|---|---|---|
| このブランチだけ | 回数押し | reflog しか届かない |

  **見るのは先端であってその行ではない。**
";
        assert_eq!(kinds(text), vec![(3, "table")]);
        let Kind::TableInList { hanging } = breaks(text).remove(0).kind else {
            panic!("the finding names the line the table left hanging");
        };
        assert_eq!(hanging, 7);
    }

    /// How this tree usually writes a table under a bullet.
    #[test]
    fn a_table_under_a_bullet_with_nothing_hanging_after_it_passes() {
        let text = "\
- 層は 3 つ:

| 層 | 何が入るか |
|---|---|
| 基礎 | 色・字 |

次の段落。

- 次の箇条
  その続き
";
        assert!(kinds(text).is_empty(), "{:?}", kinds(text));
    }

    /// The asymmetry `breaks` rests on.
    #[test]
    fn an_indented_table_or_heading_inside_a_list_closes_nothing() {
        let text = "\
- 層は 3 つ:

  | 層 | 何が入るか |
  |---|---|
  | 基礎 | 色・字 |

  #### 個別の層
  その続き
- 次の箇条
  その続き
";
        assert!(kinds(text).is_empty(), "{:?}", kinds(text));
    }

    #[test]
    fn fenced_code_is_read_as_none_of_this() {
        let text = "\
段落。

```
paths:
  - \"crates/**\"
# not a heading
```

段落。
";
        assert!(kinds(text).is_empty(), "{:?}", kinds(text));
    }

    #[test]
    fn yaml_front_matter_is_skipped_and_the_document_starts_after_it() {
        let text = "\
---
paths:
  - \"crates/platitude-app/**\"
---

# platitude-app 規約

本文。
";
        assert!(kinds(text).is_empty(), "{:?}", kinds(text));
    }

    #[test]
    fn a_rule_and_a_bolded_lead_do_not_open_a_list() {
        let text = "---\n\n**強調で始まる段落**が続く。\n  字下げ\n";
        assert_eq!(kinds(text), vec![(4, "orphan")]);
    }

    #[test]
    fn a_numbered_item_opens_a_list() {
        assert!(kinds("1. まず書く\n   その続き\n2. 次\n").is_empty());
    }
}
