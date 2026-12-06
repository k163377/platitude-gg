//! `film bake`: a scene's sides into one APNG each, on one clock — the
//! setup cut, each side's time counted from its first frame after it, a
//! `sync` caption's first change laid at one moment on every side, the
//! stills no side changes in cut short (`cut`), and every side as long as
//! the longest — so sides set side by side on the board play in step. A
//! side's film is `film.png` in its own directory, beside the side.txt the
//! board names its column by (`crate::side`).

use std::path::{Path, PathBuf};

use super::changes::{changed, same_size};
use super::cut::Clock;
use super::scene;
use super::shoot::{CAPTIONS, SCENE_COPY};
use crate::png::Image;
use crate::side::Side;

/// A side's film, in the side's directory.
const FILM: &str = "film.png";

/// The coarsest clock the sides are put on, in milliseconds. A scene that
/// grabs more often (`tick`) is laid on a clock that fine: on this one, two
/// sides a frame apart could land on one step.
const STEP_MS: u64 = 40;

/// One grabbed frame, as the side's frames.tsv names it.
pub(super) struct Row {
    /// From the side's first frame past the setup.
    pub(super) ms: u64,
    pub(super) file: PathBuf,
    pub(super) caption: usize,
}

pub(super) fn run(tree: &Path, args: &[String]) -> Result<(), String> {
    let [named] = args else {
        return Err("film bake takes the scene, and nothing else".to_string());
    };
    let scene_file = super::scene_file(tree, Path::new(named));
    let text = std::fs::read_to_string(&scene_file)
        .map_err(|e| format!("reading {}: {e}", scene_file.display()))?;
    bake(&super::scene_dir(tree, &scene_file)?, &text)
}

/// Every side of the scene in `dir` shot from `text`, the scene as it
/// stands, baked; a side shot from another version is named and left out.
pub(super) fn bake(dir: &Path, text: &str) -> Result<(), String> {
    let captions = captions(dir)?;
    let mut sides = shot_sides(dir)?;
    sides.retain(|side| {
        let current = std::fs::read_to_string(dir.join(side.word()).join(SCENE_COPY))
            .is_ok_and(|shot_from| shot_from == text);
        if !current {
            // Its film too: one of another scene, standing beside the new
            // ones, would go up with them.
            let _ = std::fs::remove_file(dir.join(side.word()).join(FILM));
            println!(
                "film: {} was shot from another version of the scene — left out; shoot it again",
                side.shown()
            );
        }
        current
    });
    if sides.is_empty() {
        return Err(format!(
            "no side of {} is shot from the scene as it stands",
            dir.display()
        ));
    }
    let words: Vec<String> = sides.iter().map(|side| side.word()).collect();
    // Its syncs, how often it grabbed, and whether it keeps the shot's clock.
    let shot_from = scene::parse(text)?;
    let mut all: Vec<Vec<Row>> = words
        .iter()
        .map(|side| rows(&dir.join(side), &captions))
        .collect::<Result<_, String>>()?;
    for &caption in &shot_from.syncs {
        let moments = sides
            .iter()
            .zip(&all)
            .map(|(side, rows)| {
                let picture_height = picture_height(&dir.join(side.word()))?;
                first_change(rows, caption, picture_height, image)?.ok_or_else(|| {
                    format!(
                        "{}: nothing on screen changed under `{}`, the caption its `sync` lays \
                         the sides on",
                        side.shown(),
                        captions[caption]
                    )
                })
            })
            .collect::<Result<Vec<usize>, String>>()?;
        let delays = line_up(&mut all, &moments);
        let said: Vec<String> = sides
            .iter()
            .zip(delays)
            .map(|(side, by)| format!("{} {by} ms later", side.shown()))
            .collect();
        println!(
            "film: `{}` laid on its first change — {}",
            captions[caption],
            said.join(", ")
        );
    }
    let runs: Vec<(Side, Vec<Row>)> = sides.into_iter().zip(all).collect();
    let steps = runs
        .iter()
        .map(|(side, rows)| steps(rows, picture_height(&dir.join(side.word()))?, image))
        .collect::<Result<Vec<_>, String>>()?;
    let clock = clock(&runs, &steps, &captions, shot_from.realtime);
    let step = STEP_MS.min(u64::from(shot_from.tick));
    for ((side, rows), steps) in runs.iter().zip(&steps) {
        let out = dir.join(side.word()).join(FILM);
        let times: Vec<u64> = rows.iter().map(|row| clock.at(row.ms)).collect();
        let (frames, ms) = animate(rows, &times, steps, &clock, step, &out)?;
        println!(
            "film: {} — {}, {frames} frames, {ms} ms",
            side.shown(),
            out.display()
        );
    }
    println!("the last frame under each caption:");
    for (number, caption) in captions.iter().enumerate() {
        if scene::is_setup(caption) {
            continue;
        }
        println!("  {caption}");
        for (side, rows) in &runs {
            if let Some(row) = rows.iter().rev().find(|row| row.caption == number) {
                println!(
                    "    {}: {} ({} ms)",
                    side.shown(),
                    row.file.display(),
                    row.ms
                );
            }
        }
    }
    Ok(())
}

/// The sides shot into `dir`, as their side.txt names them, in the order a
/// row reads them (`Side::rank`).
fn shot_sides(dir: &Path) -> Result<Vec<Side>, String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("reading {}: {e} — shoot first", dir.display()))?;
    let mut sides: Vec<Side> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("frames.tsv").is_file())
        .filter_map(|path| crate::side::of_picture(&path.join("frames.tsv")))
        .collect();
    sides.sort_by_key(|side| side.rank());
    Ok(sides)
}

/// The film's clock over the sides' rows; says what it cut.
fn clock(
    runs: &[(Side, Vec<Row>)],
    steps: &[Vec<bool>],
    captions: &[String],
    realtime: bool,
) -> Clock {
    let sides: Vec<&[Row]> = runs.iter().map(|(_, rows)| rows.as_slice()).collect();
    if realtime {
        return Clock::shot(&sides);
    }
    let clock = Clock::cut(&sides, steps, captions);
    if !clock.cuts.is_empty() {
        let said: Vec<String> = clock
            .cuts
            .iter()
            .map(|(at, stood, kept)| format!("{at} ms: {stood} → {kept} ms"))
            .collect();
        println!(
            "film: what stands still on every side, cut — {}",
            said.join(", ")
        );
    }
    clock
}

pub(super) fn captions(dir: &Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(dir.join(CAPTIONS)).map_err(|e| {
        format!(
            "reading {}: {e} — shoot a side first",
            dir.join(CAPTIONS).display()
        )
    })?;
    Ok(text.lines().map(String::from).collect())
}

/// A side's frames past the setup.
pub(super) fn rows(side: &Path, captions: &[String]) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = all_rows(side)?
        .into_iter()
        .filter(|row| {
            captions
                .get(row.caption)
                .is_some_and(|c| !scene::is_setup(c))
        })
        .collect();
    let start = rows
        .first()
        .ok_or_else(|| format!("{} holds no frame past the setup", side.display()))?
        .ms;
    for row in &mut rows {
        row.ms -= start;
    }
    Ok(rows)
}

/// Every row of a side's frames.tsv, in time order.
pub(super) fn all_rows(side: &Path) -> Result<Vec<Row>, String> {
    let list = side.join("frames.tsv");
    let text =
        std::fs::read_to_string(&list).map_err(|e| format!("reading {}: {e}", list.display()))?;
    let mut rows = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let cells: Vec<&str> = line.split('\t').collect();
        let (Some(name), Some(ms), Some(caption)) = (cells.first(), cells.get(1), cells.get(4))
        else {
            return Err(format!(
                "{}: a row short of its cells: {line}",
                list.display()
            ));
        };
        rows.push(Row {
            ms: ms
                .parse()
                .map_err(|_| format!("{}: {line}", list.display()))?,
            file: side.join(name),
            caption: caption
                .parse()
                .map_err(|_| format!("{}: {line}", list.display()))?,
        });
    }
    rows.sort_by_key(|row| row.ms);
    Ok(rows)
}

/// A row's frame, decoded.
fn image(row: &Row) -> Result<Image, String> {
    let bytes = std::fs::read(&row.file).map_err(|e| format!("{}: {e}", row.file.display()))?;
    crate::png::decode(&bytes).map_err(|e| format!("{}: {e}", row.file.display()))
}

/// Of each row, whether it shows another picture above the band or another
/// caption than the row before it; the first row does.
fn steps(
    rows: &[Row],
    picture_height: u32,
    image: impl Fn(&Row) -> Result<Image, String>,
) -> Result<Vec<bool>, String> {
    let mut out = Vec::with_capacity(rows.len());
    let mut before: Option<(Image, usize)> = None;
    for row in rows {
        let next = image(row)?;
        out.push(!before.as_ref().is_some_and(|(picture, caption)| {
            same_frame((picture, *caption), (&next, row.caption), picture_height)
        }));
        before = Some((next, row.caption));
    }
    Ok(out)
}

/// The row `caption`'s first change on screen is grabbed in: the first
/// under it whose picture above the band is not the row's before it. None
/// when nothing changed under it.
fn first_change(
    rows: &[Row],
    caption: usize,
    picture_height: u32,
    image: impl Fn(&Row) -> Result<Image, String>,
) -> Result<Option<usize>, String> {
    let Some(start) = rows.iter().position(|row| row.caption == caption) else {
        return Ok(None);
    };
    let from = start.max(1);
    let mut before = image(&rows[from - 1])?;
    for (index, row) in rows.iter().enumerate().skip(from) {
        if row.caption != caption {
            break;
        }
        let next = image(row)?;
        if !same_size(&before, &next) || changed(&before, &next, picture_height).is_some() {
            return Ok(Some(index));
        }
        before = next;
    }
    Ok(None)
}

/// Each side's rows from its `moment` on, laid later by what puts the
/// moment where the latest side's is; says by how much, side by side. The
/// row before it stands the longer, and it shows what was on screen all
/// that while: nothing changed until the moment.
fn line_up(sides: &mut [Vec<Row>], moments: &[usize]) -> Vec<u64> {
    let at = sides
        .iter()
        .zip(moments)
        .map(|(rows, moment)| rows[*moment].ms)
        .max()
        .unwrap_or_default();
    sides
        .iter_mut()
        .zip(moments)
        .map(|(rows, moment)| {
            let by = at - rows[*moment].ms;
            for row in &mut rows[*moment..] {
                row.ms += by;
            }
            by
        })
        .collect()
}

/// The height of the picture of the window atop a side's frames: the band
/// under it is the component's own — the frame's number, which every frame
/// changes, and the caption by its number in frames.tsv.
/// The component's `lens` stands the tiles in one row, as tall as the
/// tallest view, with the band right under it.
pub(super) fn picture_height(side: &Path) -> Result<u32, String> {
    let path = side.join(SCENE_COPY);
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    let scene = scene::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(scene.views.iter().map(|view| view[3]).max().unwrap_or(0) * scene.scale)
}

/// The side as an APNG at `out`, its rows at `times` on the film's clock,
/// stepped every `step` ms; says how many frames and milliseconds.
fn animate(
    rows: &[Row],
    times: &[u64],
    steps: &[bool],
    clock: &Clock,
    step: u64,
    out: &Path,
) -> Result<(usize, u64), String> {
    let files: Vec<Vec<u8>> = rows
        .iter()
        .map(|row| std::fs::read(&row.file).map_err(|e| format!("{}: {e}", row.file.display())))
        .collect::<Result<_, String>>()?;
    // A frame grabbed while nothing moved stands as the one kept before it,
    // whose number the band keeps showing.
    let mut picked: Vec<(usize, u64)> = Vec::new();
    for (index, ms) in timeline(times, clock.end, step, clock.hold) {
        match picked.last_mut() {
            Some((kept, total)) if !moved(steps, *kept, index) => *total += ms,
            _ => picked.push((index, ms)),
        }
    }
    let frames: Vec<crate::png::Frame> = picked
        .iter()
        .map(|(index, ms)| crate::png::Frame {
            file: &files[*index],
            ms: u32::try_from(*ms).unwrap_or(u32::MAX),
        })
        .collect();
    let film = crate::png::animate(&frames)?;
    std::fs::write(out, film).map_err(|e| format!("writing {}: {e}", out.display()))?;
    Ok((picked.len(), picked.iter().map(|(_, ms)| ms).sum()))
}

/// Whether a row after `kept`, up to `index`, steps to another picture.
fn moved(steps: &[bool], kept: usize, index: usize) -> bool {
    steps
        .get(kept + 1..=index)
        .is_none_or(|between| between.contains(&true))
}

/// Whether the `next` frame shows what the `before` one does: the picture
/// above the band, under the caption of the same number. The band's frame
/// number is all they may differ in.
fn same_frame(before: (&Image, usize), next: (&Image, usize), picture_height: u32) -> bool {
    before.1 == next.1
        && same_size(before.0, next.0)
        && changed(before.0, next.0, picture_height).is_none()
}

/// Which row stands at each step of the clock, and for how long: the last
/// one grabbed at or before the step, held while it stays the same. The
/// clock's last step is `end` itself, so the film's last row is on it
/// wherever it fell, and stands for `hold`. `times` is sorted and starts
/// at 0.
fn timeline(times: &[u64], end: u64, step: u64, hold: u64) -> Vec<(usize, u64)> {
    let mut ticks: Vec<u64> = (0..)
        .map(|k| k * step)
        .take_while(|tick| *tick < end)
        .collect();
    ticks.push(end);
    let mut out: Vec<(usize, u64)> = Vec::new();
    let mut at = 0usize;
    for (k, tick) in ticks.iter().enumerate() {
        while at + 1 < times.len() && times[at + 1] <= *tick {
            at += 1;
        }
        let lasts = ticks.get(k + 1).map_or(hold, |next| next - tick);
        match out.last_mut() {
            Some((index, ms)) if *index == at => *ms += lasts,
            _ => out.push((at, lasts)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{
        CAPTIONS, Row, SCENE_COPY, first_change, line_up, moved, run, same_frame, steps, timeline,
    };
    use crate::png::{decode, rgba, split};
    use crate::side::Side;
    use crate::yard::Yard;

    fn row(ms: u64, caption: usize, file: &str) -> Row {
        Row {
            ms,
            file: PathBuf::from(file),
            caption,
        }
    }

    /// A 6x5 frame: four rows of picture over one of band, a dot at `dot`
    /// and the band's mark at `band`.
    fn frame(dot: (u32, u32), band: (u32, u32)) -> Vec<u8> {
        rgba(6, 5, |x, y| {
            if (x, y) == dot || (x, y) == band {
                [200, 0, 0, 255]
            } else {
                [9, 9, 9, 255]
            }
        })
    }

    /// Two sides grabbing every 16 ms change 16 ms apart, stand still to
    /// 9 s and change again: the film is laid on the scene's 16 ms clock,
    /// which keeps the two apart, the still is cut to the hold, and the film
    /// ends the hold after the last change.
    #[test]
    fn a_film_is_laid_on_its_scene_s_clock_with_its_stills_cut() {
        let yard = Yard::new("film-bake");
        let dir = yard.join("target").join("film").join("pace");
        let scene = "repo made\nview 0 0 6 4\ntick 16\ncap a\nw:9000\n";
        let scene_file = yard.join("scenes").join("pace.film");
        std::fs::create_dir_all(yard.join("scenes")).expect("makes the scenes");
        std::fs::write(&scene_file, scene).expect("writes the scene file");
        for (side, change) in [(Side::Base, 1004), (Side::Seat, 1020)] {
            let shots = dir.join(side.word());
            std::fs::create_dir_all(&shots).expect("makes the side");
            crate::side::write(&shots, side).expect("names the side");
            std::fs::write(shots.join(SCENE_COPY), scene).expect("writes the scene");
            for (name, picture) in [
                ("f0001.png", frame((0, 0), (5, 4))),
                ("f0002.png", frame((1, 1), (5, 4))),
                ("f0003.png", frame((2, 2), (5, 4))),
                ("f0004.png", frame((2, 2), (4, 4))),
            ] {
                std::fs::write(shots.join(name), picture).expect("writes a frame");
            }
            let list = format!(
                "f0001.png\t0\t-1\t-1\t0\t0\nf0002.png\t{change}\t-1\t-1\t0\t0\n\
                 f0003.png\t9000\t-1\t-1\t0\t0\nf0004.png\t9040\t-1\t-1\t0\t0\n"
            );
            std::fs::write(shots.join("frames.tsv"), list).expect("writes frames.tsv");
        }
        std::fs::write(dir.join(CAPTIONS), "a\n").expect("writes the captions");
        run(&yard, &[scene_file.to_string_lossy().into_owned()]).expect("bakes");
        let stands = |side: &str| -> Vec<u32> {
            let film = std::fs::read(dir.join(side).join(super::FILM)).expect("reads the film");
            split(&film)
                .expect("splits")
                .into_iter()
                .map(|(_, ms)| ms)
                .collect()
        };
        assert_eq!(stands("base"), [1008, 1612, 1600]);
        assert_eq!(stands("seat"), [1024, 1596, 1600]);
    }

    /// A side shot from another version of the scene is left out of the
    /// bake, and the sides of the scene as it stands are baked.
    #[test]
    fn a_side_of_another_version_of_the_scene_is_left_out() {
        let yard = Yard::new("film-bake-stale");
        let dir = yard.join("target").join("film").join("stale");
        let scene = "repo made\nview 0 0 6 4\ncap a\nw:100\n";
        for (side, shot_from) in [
            (Side::Seat, scene),
            (Side::Base, "repo made\nview 0 0 6 4\ncap b\n"),
        ] {
            let shots = dir.join(side.word());
            std::fs::create_dir_all(&shots).expect("makes the side");
            crate::side::write(&shots, side).expect("names the side");
            std::fs::write(shots.join(SCENE_COPY), shot_from).expect("writes the scene");
            std::fs::write(shots.join("f0001.png"), frame((0, 0), (5, 4))).expect("a frame");
            std::fs::write(shots.join("frames.tsv"), "f0001.png\t0\t-1\t-1\t0\t0\n")
                .expect("writes frames.tsv");
            // Each baked once already, from the scene it was shot from.
            std::fs::write(shots.join(super::FILM), "an older film").expect("a film");
        }
        std::fs::write(dir.join(CAPTIONS), "a\n").expect("writes the captions");
        super::bake(&dir, scene).expect("bakes the side of the scene as it stands");
        assert!(dir.join("seat").join(super::FILM).is_file());
        assert!(!dir.join("base").join(super::FILM).exists());
    }

    /// A row steps on another picture above the band or another caption,
    /// not on the band alone; the first row does.
    #[test]
    fn a_row_steps_on_another_picture_or_caption() {
        let image = |r: &Row| {
            let picture = match r.file.to_str().unwrap_or_default() {
                "moved" => frame((1, 1), (5, 4)),
                "renumbered" => frame((0, 0), (4, 4)),
                _ => frame((0, 0), (5, 4)),
            };
            decode(&picture).map_err(|e| e.to_string())
        };
        let rows = [
            row(0, 1, "still"),
            row(40, 1, "renumbered"),
            row(80, 1, "moved"),
            row(120, 2, "moved"),
        ];
        assert_eq!(
            steps(&rows, 4, image).expect("reads"),
            [true, false, true, true]
        );
    }

    /// The first change under the caption is the moment, whatever changed
    /// under the caption before it or in the band alone.
    #[test]
    fn a_sync_caption_is_found_at_its_first_change_on_screen() {
        let picture = |file: &str| {
            let (dot, band) = match file {
                "moved" => ((1, 1), (5, 4)),
                "renumbered" => ((0, 0), (4, 4)),
                _ => ((0, 0), (5, 4)),
            };
            decode(&rgba(6, 5, |x, y| {
                if (x, y) == dot || (x, y) == band {
                    [200, 0, 0, 255]
                } else {
                    [9, 9, 9, 255]
                }
            }))
            .map_err(|e| e.to_string())
        };
        let image = |r: &Row| picture(r.file.to_str().unwrap_or_default());
        let rows = [
            row(0, 1, "moved"),
            row(40, 1, "still"),
            row(80, 2, "still"),
            row(120, 2, "renumbered"),
            row(160, 2, "moved"),
            row(200, 3, "moved"),
        ];
        assert_eq!(first_change(&rows, 2, 4, image).expect("reads"), Some(4));
        assert_eq!(
            first_change(&rows, 1, 4, image).expect("reads"),
            Some(1),
            "the first row past the setup is compared with the next"
        );
        assert_eq!(first_change(&rows, 3, 4, image).expect("reads"), None);
        assert_eq!(first_change(&rows, 9, 4, image).expect("reads"), None);
    }

    /// The earlier side waits on the row before its moment; what comes
    /// after keeps its own pace.
    #[test]
    fn the_sides_are_laid_on_the_latest_moment() {
        let mut sides = vec![
            vec![
                row(0, 1, ""),
                row(40, 1, ""),
                row(500, 2, ""),
                row(540, 2, ""),
            ],
            vec![row(0, 1, ""), row(40, 1, ""), row(900, 2, "")],
        ];
        assert_eq!(line_up(&mut sides, &[2, 2]), [400, 0]);
        let ms: Vec<Vec<u64>> = sides
            .iter()
            .map(|rows| rows.iter().map(|r| r.ms).collect())
            .collect();
        assert_eq!(ms, [vec![0, 40, 900, 940], vec![0, 40, 900]]);
    }

    /// Four rows of picture over one of band: a frame whose number alone
    /// moved is the frame before; a new caption, a moved picture or another
    /// size is a frame of its own.
    #[test]
    fn a_frame_differing_in_the_band_alone_is_the_frame_before() {
        let marked = |at: (u32, u32)| {
            decode(&rgba(6, 5, |x, y| {
                if (x, y) == at {
                    [200, 0, 0, 255]
                } else {
                    [9, 9, 9, 255]
                }
            }))
            .expect("decodes")
        };
        let plain = decode(&rgba(6, 5, |_, _| [9, 9, 9, 255])).expect("decodes");
        let renumbered = marked((4, 4));
        let moved = marked((1, 1));
        let wider = decode(&rgba(7, 5, |_, _| [9, 9, 9, 255])).expect("decodes");
        assert!(same_frame((&plain, 1), (&renumbered, 1), 4));
        assert!(!same_frame((&plain, 1), (&renumbered, 2), 4));
        assert!(!same_frame((&plain, 1), (&moved, 1), 4));
        assert!(!same_frame((&plain, 1), (&wider, 1), 4));
    }

    /// A frame stands as the one kept before it while no row up to it
    /// steps, however many rows the clock passed over.
    #[test]
    fn a_frame_is_kept_until_a_row_up_to_it_steps() {
        let steps = [true, false, false, true, false];
        assert!(!moved(&steps, 0, 2));
        assert!(moved(&steps, 0, 3));
        assert!(moved(&steps, 2, 4));
        assert!(!moved(&steps, 3, 4));
    }

    #[test]
    fn the_clock_holds_each_row_until_the_next_and_the_last_for_the_hold() {
        // Rows at 0, 100 and 130: the steps 0..80 stand on row 0, 120 on
        // row 1, 160 on row 2, which then holds.
        assert_eq!(
            timeline(&[0, 100, 130], 160, 40, 1600),
            [(0, 120), (1, 40), (2, 1600)]
        );
    }

    /// The longest side's last row lands between two steps of the clock:
    /// it is on the film all the same, for the hold.
    #[test]
    fn the_last_row_is_on_the_film_wherever_it_fell() {
        assert_eq!(
            timeline(&[0, 100, 170], 170, 40, 1600),
            [(0, 120), (1, 50), (2, 1600)]
        );
    }

    #[test]
    fn a_side_shorter_than_the_film_stands_on_its_last_row() {
        assert_eq!(
            timeline(&[0, 40], 200, 40, 1000),
            [(0, 40), (1, 160 + 1000)]
        );
        assert_eq!(timeline(&[0], 0, 40, 1600), [(0, 1600)]);
    }
}
