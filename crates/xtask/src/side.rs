//! Which tree a picture is taken from, and the one tree a seat cannot show
//! by itself: the commit its branch left main at.
//!
//! The sides are named by what they are, never by a word that turns with
//! time (now, before, after): `base` — where the seat's branch left main —,
//! `seat` — the seat's tree as it stands, changes not committed included —
//! and a candidate `a`..`f`, a shape the session made in the seat, which
//! says what it stands against: base or the seat. The side a picture was
//! taken from is written in its directory ([`SIDE_FILE`]); the board names
//! and orders its columns by it, never by a word typed at it
//! (`shots::board`).
//!
//! **The film's builds are kept, one per side**, under target/sides/
//! ([`keep`], [`kept`]), each with what it was built from ([`Key`]): a
//! film plays the side's kept build, and a build whose source has not
//! moved is not made again. base is built in the seat's own tree — no
//! worktree or clone of its own, which would double a seat's build on
//! disk. The builds carry the film verb, so making them is the film's
//! (`film::build`); [`base_build`] asks for base's as a command, and
//! nothing here reads the film's module — a reader of sides (`verify-ui`,
//! the board) takes in none of the app files the film's edits name.

use std::path::{Path, PathBuf};
use std::process::Command;

/// How `shots diff` names a difference it draws: beside the after, in a
/// side's directory, and of no side ([`of_picture`]).
pub(crate) const DIFF_SUFFIX: &str = "-diff.png";

/// The file in a picture's directory that names the side it was taken
/// from.
pub(crate) const SIDE_FILE: &str = "side.txt";

/// What a candidate stands against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Over {
    Base,
    Seat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Base,
    Seat,
    /// `letter` is `a`..`f`.
    Candidate {
        letter: char,
        over: Over,
    },
}

impl Side {
    /// The word on the command line and the directory a film keeps the
    /// side's frames in.
    pub(crate) fn word(self) -> String {
        match self {
            Side::Base => "base".to_string(),
            Side::Seat => "seat".to_string(),
            Side::Candidate { letter, .. } => letter.to_string(),
        }
    }

    /// What the board's column and a film's band call it.
    pub(crate) fn shown(self) -> String {
        match self {
            Side::Base => "base".to_string(),
            Side::Seat => "席".to_string(),
            Side::Candidate { letter, over } => format!(
                "案 {}({}に対して)",
                letter.to_ascii_uppercase(),
                match over {
                    Over::Base => "base ",
                    Over::Seat => "席",
                }
            ),
        }
    }

    /// The side it is read against; base is read against nothing.
    pub(crate) fn against(self) -> Option<Side> {
        match self {
            Side::Base => None,
            Side::Seat
            | Side::Candidate {
                over: Over::Base, ..
            } => Some(Side::Base),
            Side::Candidate {
                over: Over::Seat, ..
            } => Some(Side::Seat),
        }
    }

    /// Where it stands in a row: base, the seat, then the candidates by
    /// letter — each to the right of what it is read against.
    pub(crate) fn rank(self) -> u32 {
        match self {
            Side::Base => 0,
            Side::Seat => 1,
            Side::Candidate { letter, .. } => 2 + u32::from(letter),
        }
    }

    fn spelled(self) -> String {
        match self {
            Side::Candidate { letter, over } => format!(
                "{letter} over {}",
                match over {
                    Over::Base => "base",
                    Over::Seat => "seat",
                }
            ),
            side => side.word(),
        }
    }

    fn parse(text: &str) -> Option<Side> {
        match text.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["base"] => Some(Side::Base),
            ["seat"] => Some(Side::Seat),
            [letter, "over", over] => Some(Side::Candidate {
                letter: candidate_letter(letter)?,
                over: over_word(over)?,
            }),
            _ => None,
        }
    }
}

fn candidate_letter(word: &str) -> Option<char> {
    let mut chars = word.chars();
    let letter = chars.next()?.to_ascii_lowercase();
    (chars.next().is_none() && ('a'..='f').contains(&letter)).then_some(letter)
}

fn over_word(word: &str) -> Option<Over> {
    match word {
        "base" => Some(Over::Base),
        "seat" => Some(Over::Seat),
        _ => None,
    }
}

/// The side's flags as a command line gives them: `--side base|seat`, or
/// `--candidate <a-f> --over base|seat`. One parser for `film` and
/// `verify-ui`, so the two cannot spell a side apart.
#[derive(Default)]
pub(crate) struct Flags {
    side: Option<Side>,
    letter: Option<char>,
    over: Option<Over>,
}

impl Flags {
    /// Takes `arg`, and its value off `rest`, when it is one of the side's
    /// flags; says whether it was.
    pub(crate) fn take<'a>(
        &mut self,
        arg: &str,
        rest: &mut impl Iterator<Item = &'a String>,
    ) -> Result<bool, String> {
        let value = |rest: &mut dyn Iterator<Item = &'a String>| {
            rest.next()
                .map(String::as_str)
                .unwrap_or_default()
                .to_string()
        };
        match arg {
            "--side" => {
                let word = value(rest);
                self.side = Some(match word.as_str() {
                    "base" => Side::Base,
                    "seat" => Side::Seat,
                    _ => return Err(format!("--side takes base or seat, not `{word}`")),
                });
            }
            "--candidate" => {
                let word = value(rest);
                self.letter = Some(
                    candidate_letter(&word)
                        .ok_or_else(|| format!("--candidate takes a letter a-f, not `{word}`"))?,
                );
            }
            "--over" => {
                let word = value(rest);
                self.over = Some(
                    over_word(&word)
                        .ok_or_else(|| format!("--over takes base or seat, not `{word}`"))?,
                );
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The side the flags name; `None` when they name none.
    pub(crate) fn side(&self) -> Result<Option<Side>, String> {
        match (self.side, self.letter, self.over) {
            (None, None, None) => Ok(None),
            (Some(side), None, None) => Ok(Some(side)),
            (None, Some(letter), Some(over)) => Ok(Some(Side::Candidate { letter, over })),
            (None, Some(_), None) => Err(
                "--candidate says what it stands against: --over base or --over seat".to_string(),
            ),
            (None, None, Some(_)) => Err("--over goes with --candidate".to_string()),
            _ => Err("--side and --candidate are two answers to one question: say one".to_string()),
        }
    }
}

/// Writes the side `dir`'s pictures are taken from.
pub(crate) fn write(dir: &Path, side: Side) -> Result<(), String> {
    let file = dir.join(SIDE_FILE);
    std::fs::write(&file, side.spelled() + "\n")
        .map_err(|e| format!("writing {}: {e}", file.display()))
}

/// The side `png` was taken from, as its directory says; `None` for a
/// picture no side was written for, and for a difference `shots diff` drew
/// there, which is of no side.
pub(crate) fn of_picture(png: &Path) -> Option<Side> {
    if png
        .file_name()
        .is_some_and(|name| name.to_string_lossy().ends_with(DIFF_SUFFIX))
    {
        return None;
    }
    let text = std::fs::read_to_string(png.parent()?.join(SIDE_FILE)).ok()?;
    Side::parse(text.trim())
}

/// The rebase helper the app runs from beside its own binary
/// (`platitude_core::sequencer::run::HELPER_NAME`, spelled again: xtask is
/// std-only): a build kept apart takes it along.
const HELPER: &str = "pgg-todo-editor";

/// Where the film's builds are kept, one per side, under this tree, so
/// `kill` reaps a run of one (`gui::standing_under`).
fn kept_root(root: &Path) -> PathBuf {
    root.join("target").join("sides")
}

fn kept_dir(root: &Path, side: Side) -> PathBuf {
    kept_root(root).join(side.word())
}

/// Beside a kept build: what it was built from ([`Key`]).
const KEY_FILE: &str = "key.txt";

/// The mark a build at base leaves while the tree stands there: where to
/// put the tree back to (`film::build`).
pub(crate) fn moved_mark(root: &Path) -> PathBuf {
    kept_root(root).join("moved.txt")
}

/// What a kept build was built from: the source (base's commit, or the
/// tree a seat's build stood on), the film verb's version, and the Qt it
/// links — which its runs load (`Kept::qt`).
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Key {
    pub(crate) source: String,
    pub(crate) film: u64,
    pub(crate) qt: String,
}

impl Key {
    fn spelled(&self) -> String {
        format!("{} {:016x} {}\n", self.source, self.film, self.qt)
    }

    fn parse(text: &str) -> Option<Key> {
        match text.split_whitespace().collect::<Vec<_>>().as_slice() {
            [source, film, qt] => Some(Key {
                source: (*source).to_string(),
                film: u64::from_str_radix(film, 16).ok()?,
                qt: (*qt).to_string(),
            }),
            _ => None,
        }
    }
}

/// A build kept for a side: its binary, and the Qt version a run of it
/// loads.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) binary: PathBuf,
    pub(crate) qt: String,
}

/// The build kept for `side` and what it was built from; `None` when there
/// is none to run.
pub(crate) fn kept(root: &Path, side: Side) -> Option<(Key, Kept)> {
    let dir = kept_dir(root, side);
    let binary = dir.join(crate::app_build::binary_name());
    let key = Key::parse(&std::fs::read_to_string(dir.join(KEY_FILE)).ok()?)?;
    if !binary.is_file() || !dir.join(helper_name()).is_file() {
        return None;
    }
    let qt = key.qt.clone();
    Some((key, Kept { binary, qt }))
}

fn helper_name() -> String {
    format!("{HELPER}{}", std::env::consts::EXE_SUFFIX)
}

/// The app and its helper as `built` (target/release) holds them, moved to
/// `side`'s place with `key` beside them. Moved, not copied: what stood in
/// target/release is no build of this tree as it stands — the tree carried
/// the film verb, or stood at base —, so a later `--no-build` run finds
/// nothing there rather than that.
pub(crate) fn keep(root: &Path, side: Side, built: &Path, key: &Key) -> Result<Kept, String> {
    let dir = kept_dir(root, side);
    std::fs::create_dir_all(&dir).map_err(|e| format!("making {}: {e}", dir.display()))?;
    let _ = std::fs::remove_file(dir.join(KEY_FILE));
    let from = built
        .parent()
        .ok_or_else(|| format!("{} stands in no directory", built.display()))?;
    for name in [crate::app_build::binary_name().to_string(), helper_name()] {
        let (old, new) = (from.join(&name), dir.join(&name));
        match std::fs::remove_file(&new) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!(
                    "{} could not be replaced ({e}): a run of it is still up — `cargo xtask kill`",
                    new.display()
                ));
            }
            _ => {}
        }
        std::fs::rename(&old, &new)
            .map_err(|e| format!("moving {} to {}: {e}", old.display(), new.display()))?;
    }
    std::fs::write(dir.join(KEY_FILE), key.spelled())
        .map_err(|e| format!("writing {}: {e}", dir.join(KEY_FILE).display()))?;
    Ok(Kept {
        binary: dir.join(crate::app_build::binary_name()),
        qt: key.qt.clone(),
    })
}

/// The commit this tree's branch left main at.
pub(crate) fn base_commit(root: &Path) -> Result<String, String> {
    crate::subprocess::git_query(&root.to_string_lossy(), &["merge-base", "HEAD", "main"])
        .filter(|commit| !commit.is_empty())
        .ok_or_else(|| {
            format!(
                "base is where this tree's branch left main, and `git merge-base HEAD main` in {} \
                 answered nothing",
                root.display()
            )
        })
}

/// base's build, built first (`build`) when none is kept for this base:
/// asked of `film base` as a command, which holds the tree while it moves
/// it — and so the film's module, and the app files its edits name, stay
/// out of a reader of sides.
pub(crate) fn base_build(root: &Path, build: bool) -> Result<Kept, String> {
    let current = |root: &Path| -> Result<Option<Kept>, String> {
        let base = base_commit(root)?;
        Ok(kept(root, Side::Base)
            .filter(|(key, _)| key.source == base && !moved_mark(root).exists())
            .map(|(_, kept)| kept))
    };
    if let Some(kept) = current(root)? {
        return Ok(kept);
    }
    if !build {
        return Err(format!(
            "no build of base is kept in {}: drop --no-build to build it",
            kept_dir(root, Side::Base).display()
        ));
    }
    let runner = std::env::current_exe().map_err(|e| format!("where this runner is: {e}"))?;
    let status = Command::new(runner)
        .args(["film", "base"])
        .current_dir(root)
        .status()
        .map_err(|e| format!("starting film base: {e}"))?;
    if !status.success() {
        return Err(format!(
            "film base did not build base ({status}): its lines above say why"
        ));
    }
    current(root)?.ok_or_else(|| "film base passed and left no build of base".to_string())
}

#[cfg(test)]
mod tests {
    use super::{Flags, Key, Over, Side, keep, kept};

    /// A build moved into a side's place is kept with its helper and its
    /// key, leaves target/release without either, and is no build to run
    /// once its helper is gone.
    #[test]
    fn a_build_is_kept_with_its_helper_and_what_it_was_built_from() {
        let yard = crate::yard::Yard::new("side-kept");
        let release = yard.join("target").join("release");
        std::fs::create_dir_all(&release).expect("a release directory");
        let binary = release.join(crate::app_build::binary_name());
        std::fs::write(&binary, "app").expect("an app");
        std::fs::write(release.join(super::helper_name()), "helper").expect("a helper");
        let key = Key {
            source: "abc123".to_string(),
            film: 0x2a,
            qt: "6.12.0".to_string(),
        };
        assert_eq!(kept(&yard, Side::Base), None, "nothing kept yet");
        let made = keep(&yard, Side::Base, &binary, &key).expect("keeps");
        assert!(!binary.exists() && !release.join(super::helper_name()).exists());
        let (read, again) = kept(&yard, Side::Base).expect("kept");
        assert_eq!((read, &again), (key, &made));
        assert_eq!(again.qt, "6.12.0");
        assert_eq!(kept(&yard, Side::Seat), None, "kept for its own side alone");
        std::fs::remove_file(again.binary.with_file_name(super::helper_name())).expect("removes");
        assert_eq!(kept(&yard, Side::Base), None, "no helper, no build to run");
    }

    fn flags(words: &[&str]) -> Result<Option<Side>, String> {
        let words: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
        let mut flags = Flags::default();
        let mut rest = words.iter();
        while let Some(word) = rest.next() {
            assert!(flags.take(word, &mut rest)?, "{word} is a side's flag");
        }
        flags.side()
    }

    #[test]
    fn a_side_is_named_by_one_flag_or_a_candidate_with_what_it_stands_against() {
        assert_eq!(flags(&[]), Ok(None));
        assert_eq!(flags(&["--side", "base"]), Ok(Some(Side::Base)));
        assert_eq!(
            flags(&["--candidate", "B", "--over", "seat"]),
            Ok(Some(Side::Candidate {
                letter: 'b',
                over: Over::Seat
            }))
        );
        assert!(flags(&["--candidate", "a"]).is_err(), "unsaid --over");
        assert!(flags(&["--side", "seat", "--candidate", "a", "--over", "base"]).is_err());
        assert!(flags(&["--side", "main"]).is_err());
        assert!(flags(&["--candidate", "g", "--over", "base"]).is_err());
    }

    #[test]
    fn a_side_written_reads_back_as_itself() {
        for side in [
            Side::Base,
            Side::Seat,
            Side::Candidate {
                letter: 'a',
                over: Over::Base,
            },
            Side::Candidate {
                letter: 'f',
                over: Over::Seat,
            },
        ] {
            assert_eq!(Side::parse(&side.spelled()), Some(side));
        }
        assert_eq!(Side::parse("now"), None);
    }

    #[test]
    fn a_candidate_is_shown_with_what_it_stands_against_and_ranked_after_it() {
        let a = Side::Candidate {
            letter: 'a',
            over: Over::Seat,
        };
        assert_eq!(a.shown(), "案 A(席に対して)");
        assert_eq!(a.against(), Some(Side::Seat));
        assert!(Side::Base.rank() < Side::Seat.rank() && Side::Seat.rank() < a.rank());
        assert_eq!(
            Side::Candidate {
                letter: 'b',
                over: Over::Base
            }
            .shown(),
            "案 B(base に対して)"
        );
    }
}
