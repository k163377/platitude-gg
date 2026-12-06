//! A run that moves goes up beside its stills. An animation shows a look
//! only while its loop passes it, so a reader who came for the look waits
//! for the moment and loses it again before it is read. Where the change
//! brings a look of its own — a new part, expression or screen — the
//! decisive frames go up first as pictures that stand still, read on the
//! board before the run that moves, and that run names them. A run whose
//! difference is the motion alone (when, how fast, in what order) says so
//! instead.
//!
//! Which of the two a film is cannot be read off its pixels, so every run
//! that moves has to say it, and what can be checked is: that the run it
//! names is this seat's, stands still, and is not the run itself — a run
//! replaces the earlier run of its own name (`sweep::supersede`). The name
//! is not kept: the order holds as the two go up, and stills taken again
//! go up below the run that moves, which is then put up again after them.

use std::path::{Path, PathBuf};

use super::{Run, Shot, board};

/// What a run says about the stills beside it.
pub(crate) enum Beside {
    /// Nothing — which a run that moves may not leave unsaid.
    Unsaid,
    /// The name of this seat's run that holds the decisive frames.
    Stills(String),
    /// The difference is the motion alone: no look of its own to read.
    MotionOnly,
}

/// The word on a run named `label` before any of its pictures is copied
/// onto `board` from `seat`.
pub(super) fn may_go_up(
    label: &str,
    pictures: &[PathBuf],
    beside: &Beside,
    seat: &str,
    board: &Path,
) -> Result<(), String> {
    let mut moving = false;
    for png in pictures {
        moving |= moves(png)?;
    }
    let Some(stills) = said(moving, beside)? else {
        return Ok(());
    };
    named_stills(
        &board::load_runs(&board.join("runs")),
        seat,
        label,
        stills,
        |shot| moves(&board.join(&shot.file)) == Ok(true),
    )
}

/// The flags read against whether the run moves: the stills' name when it
/// is still to be looked up.
fn said(moving: bool, beside: &Beside) -> Result<Option<&str>, String> {
    match (moving, beside) {
        (true, Beside::Stills(stills)) => Ok(Some(stills)),
        (true, Beside::MotionOnly) | (false, Beside::Unsaid) => Ok(None),
        (true, Beside::Unsaid) => Err(UNSAID.to_string()),
        (false, _) => Err(
            "--stills and --motion-only are said of a run that moves, and no picture in this \
             one does (none is an APNG of more than one frame)"
                .to_string(),
        ),
    }
}

/// Whether `runs` hold a run of `seat`'s, other than the one named `label`
/// that is going up, named `stills` and standing still; `moves` reads a
/// picture of it on the board.
fn named_stills(
    runs: &[Run],
    seat: &str,
    label: &str,
    stills: &str,
    moves: impl Fn(&Shot) -> bool,
) -> Result<(), String> {
    let stills = board::one_line(stills);
    if stills == board::one_line(label) {
        return Err(format!(
            "--stills \"{stills}\" is this run's own name, and a run replaces the earlier run \
             of its name: the stills would leave the board as this run goes up. The stills go \
             up under a name of their own."
        ));
    }
    let Some(run) = runs
        .iter()
        .find(|run| run.seat == seat && run.label == stills)
    else {
        return Err(format!(
            "--stills \"{stills}\" names no run of seat {seat} on the board. The stills go up \
             first, under that name — read before the run that moves — and this run after them."
        ));
    };
    if run.shots.iter().any(moves) {
        return Err(format!(
            "--stills \"{stills}\" names a run that moves itself. The stills are frames standing \
             still: the last frame under each caption, which `film bake` names \
             (`<side>/fNNNN.png`), or a crop of one."
        ));
    }
    Ok(())
}

fn moves(png: &Path) -> Result<bool, String> {
    let file = std::fs::read(png).map_err(|e| format!("could not read {}: {e}", png.display()))?;
    crate::png::moves(&file).map_err(|why| format!("{}: {why}", png.display()))
}

const UNSAID: &str = "a picture in this run moves (an APNG), and an animation shows a look only \
     while its loop passes it. Where the change brings a look of its own — a new part, \
     expression or screen — put the decisive frames up first as stills (the last frame under \
     each caption, which `film shoot` names: `shots add <scene>/base/fNNNN.png \
     <scene>/seat/fNNNN.png`), then this run with --stills \"<that run's label>\". Where the \
     difference is the motion alone — when, how fast, in what order — say so with \
     --motion-only.";

#[cfg(test)]
mod tests {
    use super::{Beside, named_stills, said};
    use crate::shots::{Run, Shot};

    fn run(seat: &str, label: &str, files: &[&str]) -> Run {
        Run {
            label: label.to_string(),
            verb: String::new(),
            seat: seat.to_string(),
            at: 1,
            side_by_side: files.len() > 1,
            compares: files.len() > 1,
            shots: files
                .iter()
                .map(|file| Shot {
                    file: (*file).to_string(),
                    from: (*file).to_string(),
                    caption: String::new(),
                    width: 1,
                    height: 1,
                    frames: Vec::new(),
                })
                .collect(),
        }
    }

    /// A run that moves says one of the two; a run that stands still says
    /// neither.
    #[test]
    fn a_run_that_moves_says_what_stands_beside_it() {
        let stills = Beside::Stills("止め絵".to_string());
        assert_eq!(said(true, &stills), Ok(Some("止め絵")));
        assert_eq!(said(true, &Beside::MotionOnly), Ok(None));
        assert!(said(true, &Beside::Unsaid).is_err());
        assert_eq!(said(false, &Beside::Unsaid), Ok(None));
        assert!(said(false, &stills).is_err());
        assert!(said(false, &Beside::MotionOnly).is_err());
    }

    /// The stills are another run of this seat's of that name — read as
    /// `add` wrote it — and none of its pictures moves.
    #[test]
    fn the_stills_are_another_run_of_this_seats_standing_still() {
        let moving = |shot: &Shot| shot.file.ends_with("film.png");
        let runs = [
            run("b", "新しいカード 止め絵", &["b-main.png", "b-now.png"]),
            run("a", "新しいカード 動き", &["film.png"]),
            run("a", "新しいカード 止め絵", &["main.png", "now.png"]),
        ];
        let named = |seat, stills| named_stills(&runs, seat, "新しいカード 出方", stills, moving);
        assert!(named("a", "新しいカード  止め絵").is_ok());
        assert!(named("a", "新しいカード 動き").is_err());
        assert!(named("c", "新しいカード 止め絵").is_err());
        assert!(named("a", "別の件").is_err());
        // Its own name: the stills it names would be replaced by it.
        assert!(
            named_stills(
                &runs,
                "a",
                "新しいカード 止め絵",
                "新しいカード 止め絵",
                moving
            )
            .is_err()
        );
    }
}
