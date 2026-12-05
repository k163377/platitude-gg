//! The film's clock over the shot's. A picture that stands unchanged on
//! every side says nothing more for standing longer, and a scene waits for
//! what the window does on its own schedule — an outside change read back,
//! an operation's answer — with room to spare. So a stretch in which no
//! side changes plays for at most `HOLD_MS`, longer only while the caption
//! up on a side has not been up there for its reading time, and the film
//! ends that long after the last change on any side. The band's
//! milliseconds stay the shot's own: they jump where a stretch was cut.
//!
//! The cut is one for all sides, so what stood at one moment on the shot's
//! clock stands at one moment on the film's. It shortens a wait that one
//! side shows and the other does not, though: a scene whose sides differ in
//! how long something takes says `realtime`, and keeps the shot's clock.

use super::bake::Row;

/// How long a picture that stays the same on every side stands, the last
/// one included before the film starts again.
const HOLD_MS: u64 = 1600;

/// Netflix's Japanese Timed Text Style Guide reads up to 4 characters a
/// second (I.19) and counts a half-width character as half of one (I.5):
/// 125 ms a half.
const HALF_CHARACTER_MS: u64 = 125;

/// The longest a caption's reading keeps a still picture: the longest
/// subtitle event of Netflix's Timed Text Style Guide: General Requirements.
const READING_MAX_MS: u64 = 7000;

pub(super) struct Clock {
    marks: Vec<Mark>,
    /// The film's last step, and how long its frame stands.
    pub(super) end: u64,
    pub(super) hold: u64,
    /// Each still the film shortened: where it starts on the shot's clock,
    /// how long it stood there and how long it stands on the film. The
    /// still after the last change stood to the longest side's last frame
    /// and then for the hold.
    pub(super) cuts: Vec<(u64, u64, u64)>,
}

/// A moment some side changes at, where it falls on the film, and how much
/// of the stretch to the next moment the film keeps.
struct Mark {
    shot: u64,
    film: u64,
    keep: u64,
}

impl Clock {
    /// The shot's clock whole: the film as long as the longest side.
    pub(super) fn shot(sides: &[&[Row]]) -> Clock {
        Clock {
            marks: vec![Mark {
                shot: 0,
                film: 0,
                keep: u64::MAX,
            }],
            end: last_ms(sides),
            hold: HOLD_MS,
            cuts: Vec::new(),
        }
    }

    /// The shot's clock with its stills cut. Each side's rows start at 0
    /// (`bake::rows`), and `steps` says of them which show another picture
    /// or caption than the row before — the first does.
    pub(super) fn cut(sides: &[&[Row]], steps: &[Vec<bool>], captions: &[String]) -> Clock {
        // Each row that steps: its moment, its side, its caption, and
        // whether the caption comes up there.
        let mut moments: Vec<(u64, usize, usize, bool)> = sides
            .iter()
            .zip(steps)
            .enumerate()
            .flat_map(|(side, (rows, steps))| {
                rows.iter()
                    .zip(steps)
                    .enumerate()
                    .filter(|(_, (_, step))| **step)
                    .map(move |(index, (row, _))| {
                        let before = index.checked_sub(1).and_then(|i| rows.get(i));
                        let comes_up = before.is_none_or(|before| before.caption != row.caption);
                        (row.ms, side, row.caption, comes_up)
                    })
            })
            .collect();
        moments.sort_unstable();
        let shot_end = last_ms(sides);
        // The caption up on each side, and where on the film it came up there.
        let mut up: Vec<Option<(usize, u64)>> = vec![None; sides.len()];
        let at_once: Vec<&[(u64, usize, usize, bool)]> =
            moments.chunk_by(|a, b| a.0 == b.0).collect();
        let mut clock = Clock {
            marks: Vec::with_capacity(at_once.len()),
            end: 0,
            hold: HOLD_MS,
            cuts: Vec::new(),
        };
        let mut film = 0;
        for (k, moment) in at_once.iter().enumerate() {
            let Some(&(shot, ..)) = moment.first() else {
                continue;
            };
            for &(_, side, caption, comes_up) in *moment {
                if let Some(slot) = up.get_mut(side).filter(|_| comes_up) {
                    *slot = Some((caption, film));
                }
            }
            let stands = up
                .iter()
                .flatten()
                .map(|&(caption, at)| {
                    let reading = captions.get(caption).map_or(0, |c| reading_ms(c));
                    reading.saturating_sub(film - at)
                })
                .fold(HOLD_MS, u64::max);
            match at_once.get(k + 1).and_then(|next| next.first()) {
                Some(&(next, ..)) => {
                    let keep = (next - shot).min(stands);
                    if keep < next - shot {
                        clock.cuts.push((shot, next - shot, keep));
                    }
                    clock.marks.push(Mark { shot, film, keep });
                    film += keep;
                }
                None => {
                    let stood = shot_end - shot + HOLD_MS;
                    if stands < stood {
                        clock.cuts.push((shot, stood, stands));
                    }
                    clock.marks.push(Mark {
                        shot,
                        film,
                        keep: 0,
                    });
                    clock.end = film;
                    clock.hold = stands;
                }
            }
        }
        clock
    }

    /// Where a moment of the shot falls on the film.
    pub(super) fn at(&self, shot: u64) -> u64 {
        let k = self.marks.partition_point(|mark| mark.shot <= shot);
        match k.checked_sub(1).and_then(|k| self.marks.get(k)) {
            Some(mark) => mark.film + (shot - mark.shot).min(mark.keep),
            None => shot,
        }
    }
}

fn last_ms(sides: &[&[Row]]) -> u64 {
    sides
        .iter()
        .filter_map(|rows| rows.last().map(|row| row.ms))
        .max()
        .unwrap_or_default()
}

/// How long a caption takes to read, up to `READING_MAX_MS`.
fn reading_ms(caption: &str) -> u64 {
    let halves: u64 = caption
        .chars()
        .map(|c| if is_half_width(c) { 1 } else { 2 })
        .sum();
    (halves * HALF_CHARACTER_MS).min(READING_MAX_MS)
}

/// ASCII and the half-width forms block's katakana and signs.
fn is_half_width(c: char) -> bool {
    c.is_ascii() || ('\u{FF61}'..='\u{FFDC}').contains(&c)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Clock, HOLD_MS, reading_ms};
    use crate::film::bake::Row;

    fn rows(ms: &[(u64, usize)]) -> Vec<Row> {
        ms.iter()
            .map(|&(ms, caption)| Row {
                ms,
                file: PathBuf::new(),
                caption,
            })
            .collect()
    }

    fn captions() -> Vec<String> {
        vec!["a".to_string(), "外で git commit".to_string()]
    }

    /// One side's hand stops at 200 and its picture stands until 9000:
    /// the film keeps the hold of it, then the change.
    #[test]
    fn a_still_on_every_side_stands_for_the_hold() {
        let side = rows(&[(0, 0), (200, 0), (4000, 0), (9000, 0), (9040, 0)]);
        let steps = vec![vec![true, true, false, true, false]];
        let clock = Clock::cut(&[&side], &steps, &captions());
        assert_eq!(clock.at(200), 200);
        assert_eq!(clock.at(4000), 200 + HOLD_MS);
        assert_eq!(clock.at(9000), 200 + HOLD_MS);
        assert_eq!(clock.end, 200 + HOLD_MS);
        assert_eq!(clock.hold, HOLD_MS);
        assert_eq!(
            clock.cuts,
            [(200, 8800, HOLD_MS), (9000, 40 + HOLD_MS, HOLD_MS)]
        );
    }

    /// The other side changing at 3000 splits the still in two, each of
    /// which is cut on its own, and the same for both sides.
    #[test]
    fn a_change_on_any_side_is_kept_on_every_side() {
        let left = rows(&[(0, 0), (6000, 0)]);
        let right = rows(&[(0, 0), (3000, 0), (6000, 0)]);
        let steps = vec![vec![true, true], vec![true, true, false]];
        let clock = Clock::cut(&[&left, &right], &steps, &captions());
        assert_eq!(clock.at(3000), HOLD_MS);
        assert_eq!(clock.at(6000), 2 * HOLD_MS);
    }

    /// A still stands until its caption has been up for its reading time:
    /// "外で git commit" is 2 full-width characters and 11 half-width ones,
    /// 7.5 characters at 4 a second.
    #[test]
    fn a_caption_stays_up_for_its_reading() {
        assert_eq!(reading_ms("外で git commit"), 1875);
        assert_eq!(reading_ms(&"字".repeat(40)), 7000, "and no longer than 7 s");
        let side = rows(&[(0, 0), (100, 1), (9000, 1), (9100, 1)]);
        let steps = vec![vec![true, true, false, true]];
        let clock = Clock::cut(&[&side], &steps, &captions());
        assert_eq!(clock.at(9000), 100 + 1875);
        assert_eq!(clock.at(9100), 100 + 1875, "the last change ends the film");
        // The window answers 200 ms after the caption came up: the still
        // after the answer stands for the rest of the reading.
        let side = rows(&[(0, 0), (100, 1), (300, 1), (9000, 1), (9100, 1)]);
        let steps = vec![vec![true, true, true, false, true]];
        let clock = Clock::cut(&[&side], &steps, &captions());
        assert_eq!(clock.at(300), 300);
        assert_eq!(clock.at(9000), 100 + 1875);
        // The last change comes 100 ms after the caption: the film's last
        // frame stands for the rest of the reading.
        let side = rows(&[(0, 0), (100, 1), (200, 1), (9000, 1)]);
        let steps = vec![vec![true, true, true, false]];
        let clock = Clock::cut(&[&side], &steps, &captions());
        assert_eq!((clock.end, clock.hold), (200, 1775));
    }

    /// A caption comes up 500 ms later on one side than on the other, as
    /// `sync` lays them: that side keeps it up for the whole reading too.
    #[test]
    fn a_caption_late_on_one_side_is_read_from_there() {
        let captions = vec!["a".to_string(), "字".repeat(12)];
        let left = rows(&[(0, 0), (20500, 1), (30000, 1)]);
        let right = rows(&[(0, 0), (20000, 1), (30000, 1)]);
        let steps = vec![vec![true, true, true], vec![true, true, false]];
        let clock = Clock::cut(&[&left, &right], &steps, &captions);
        assert_eq!(clock.at(20500), HOLD_MS + 500);
        assert_eq!(clock.at(30000), HOLD_MS + 500 + 3000);
    }

    #[test]
    fn the_shot_clock_is_kept_whole() {
        let side = rows(&[(0, 0), (9000, 0), (12000, 0)]);
        let clock = Clock::shot(&[&side]);
        assert_eq!(clock.at(9000), 9000);
        assert_eq!(clock.end, 12000);
        assert_eq!(clock.hold, HOLD_MS);
        assert!(clock.cuts.is_empty());
    }
}
