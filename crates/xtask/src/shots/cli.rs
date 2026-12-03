//! `cargo xtask shots <add|crop|diff|prune|open|list|path>`.

use std::path::PathBuf;

use super::{Beside, board, crop, diff, sweep, window};

const USAGE: &str = "\
cargo xtask shots <command>

  add --label \"<what to look at, in Japanese>\" [--verb <v>] <png>...
      Put pictures on the board under a name, and rebuild the page. The
      seat is not asked for: it is read from the working directory, so a
      run always says which tree took it — and it has to be a seat a-f,
      because a run leaves the board when its seat's work does and
      nothing outside the roster has such a moment (`cargo xtask seat`
      hands one over). The seat has to be this session's, too: a
      picture claims nothing, so once a landing hands the seat back no
      picture goes up from it — what the user has to approve goes up
      before the landing, which waits for the approval. --label is
      required — several
      pictures under no name leave nobody able to say which file was
      which change — and the name is written in Japanese, the language
      the board is read in: it is the first thing the reader reads off
      a run. Identifiers inside the name keep their own spelling.

  add --label \"<what changed, in Japanese>\" --before <png> --after <png>
      The same, for two pictures of one thing: they go on the board as a
      single view holding both side by side under one magnifier, each
      with its word over it. Read one after the other they are not a
      comparison — the reader carries the first picture in their head
      while looking at the second — so a before/after goes on the
      board as one run.

  add --label \"<what these show, in Japanese>\" --part <word> <png> [--part <word> <png>]...
      The same again, for a set of pictures of one part in its several
      states: they go on the board as a single view holding all of them
      in a row under one magnifier, each with its word over it. What a
      set is read for is the step from one state to the next, and read
      one at a time there is no step to see — the reader is comparing
      the picture in front of them with the one they remember. The word
      comes before the picture it belongs to, so nothing is matched up
      by counting.

  add ... --stills \"<label>\" | --motion-only
      Any of the three, when a picture in it moves (an APNG of more than
      one frame, out of `film bake`), says which of the two it is; a run
      that moves and says neither is refused. An animation shows a look
      only while its loop passes it, so where the change brings a look of
      its own — a new part, expression or screen — the decisive frames go
      up first as stills, under a name of their own, and the run that
      moves names that run of this seat with --stills. --motion-only says
      the difference is the motion alone: when, how fast, in what order
      (shots/stills.rs).

  crop <png> --at <x>:<y>:<width>:<height> [--scale <n>] [--out <png>]
      Cut a region out of a picture and magnify it a whole number of
      times without smoothing (three, unless --scale says otherwise).
      The board magnifies the same way, which is how a person reads a
      shot; this is for reading the file itself, where there is nothing
      to zoom with. Whole ratios and nearest neighbour
      both matter: what a crop is read for is a pixel, and interpolating
      invents the edge the question was about. The crop lands beside the
      picture it came from, named for its region, unless --out says
      where. Put one in front of the reader with `add`, same as any
      other picture.

  diff <before.png> <after.png> [--out <png>]
      Draw where two pictures of one place differ: the after dimmed to
      grey, every pixel that came out lighter in green (ink that
      arrived, on the dark theme), every one that came out darker in
      red, and a yellow frame round each place where pixels changed. A
      move of a pixel or two does not show between two pictures side by
      side — the reader compares the one in front of them with the one
      they remember — so it goes on the board as a third picture beside
      them (`add --part`). Both pictures are one size: cut both from the
      same region first. The difference lands beside the after, named
      for it, unless --out says where; the line printed counts the
      changed pixels and names the places.

  prune [--seat <letter>]... [--label \"<label>\"]
      Take runs off the board — their pictures and all — and rebuild the
      page. Without --seat it reaches this seat's own runs alone: the
      board is shared, and the runs beside yours belong to a session
      that may be showing them right now. Name others to include them,
      or `--seat all` to sweep the board. --label narrows it to one
      name, which is how the pictures of an approach that was abandoned
      leave without taking the rest of the seat's work with them.

      Most runs need none of this: a retake replaces the picture it was
      taken to replace, and a seat's runs go when its work does — the
      branch landing on main, or the seat being handed to a fresh
      stretch of work. A session ending removes none of the runs
      (shots/sweep.rs).

  open        Show the board.
  list        One line per run: when, seat, count, label.
  path        Where the page is.
";

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("add") => add(&args[1..]),
        Some("crop") => crop::run(&args[1..]),
        Some("diff") => diff::run(&args[1..]),
        Some("prune") => prune(&args[1..]),
        Some("open") => open(&args[1..]),
        Some("list") => {
            let runs = board::load_runs(&board::board_dir()?.join("runs"));
            for run in &runs {
                println!(
                    "{}  seat {}  {} shot(s)  {}{}",
                    stamp(run.at),
                    run.seat,
                    run.shots.len(),
                    run.label,
                    if run.verb.is_empty() {
                        String::new()
                    } else {
                        format!("  [{}]", run.verb)
                    }
                );
            }
            println!("{} run(s) on the board", runs.len());
            Ok(())
        }
        Some("path") => {
            println!("{}", board::shown(&board::board_dir()?.join("index.html")));
            Ok(())
        }
        _ => {
            print!("{USAGE}");
            Err("shots: no command".to_string())
        }
    }
}

/// The restart is in `window::restart`; whether a session may ask for it
/// is `hook::board`'s.
fn open(args: &[String]) -> Result<(), String> {
    if let Some(other) = args.first() {
        return Err(format!("shots open: unknown argument {other}"));
    }
    // A shell of the user's own carries no session: theirs to open.
    let session = crate::seats::Identity::current(None).session;
    let here = std::env::current_dir()
        .map_err(|e| format!("shots open: no working directory: {e}"))?
        .to_string_lossy()
        .into_owned();
    if !session.is_empty() {
        crate::hook::board::may_open(&here, &session)?;
    }
    let board = board::board_dir()?;
    let page = board.join("index.html");
    if !page.exists() {
        return Err(format!(
            "no board yet at {} — put something on it with `cargo xtask shots add`",
            board::shown(&page)
        ));
    }
    window::restart(&board, &page)?;
    if !session.is_empty() {
        crate::hook::board::opened(&here, &session);
    }
    Ok(())
}

fn add(args: &[String]) -> Result<(), String> {
    let mut label = String::new();
    let mut verb = String::new();
    let mut before: Option<PathBuf> = None;
    let mut after: Option<PathBuf> = None;
    let mut parts: Vec<(String, PathBuf)> = Vec::new();
    let mut pngs: Vec<PathBuf> = Vec::new();
    let mut beside = Beside::Unsaid;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            // Refused before any picture is copied: a run cannot be
            // renamed afterwards.
            "--label" => label = board::written_label(rest.next().map_or("", String::as_str))?,
            "--verb" => verb = rest.next().cloned().unwrap_or_default(),
            "--stills" | "--motion-only" if !matches!(beside, Beside::Unsaid) => {
                return Err(
                    "shots add: --stills and --motion-only are the two answers to one \
                     question, so say one"
                        .to_string(),
                );
            }
            "--stills" => match rest.next() {
                Some(named) if !named.starts_with("--") => beside = Beside::Stills(named.clone()),
                _ => {
                    return Err(
                        "shots add: --stills wants the label of the run holding the stills"
                            .to_string(),
                    );
                }
            },
            "--motion-only" => beside = Beside::MotionOnly,
            "--before" => before = rest.next().map(PathBuf::from),
            "--after" => after = rest.next().map(PathBuf::from),
            // Word and picture in one step: two lists matched up by
            // counting go wrong exactly when a picture is missing.
            "--part" => match (rest.next(), rest.next()) {
                (Some(word), Some(png)) if !word.is_empty() && !png.starts_with("--") => {
                    parts.push((word.clone(), PathBuf::from(png)));
                }
                _ => {
                    return Err(
                        "shots add: --part wants a word and then the picture it goes over"
                            .to_string(),
                    );
                }
            },
            other if other.starts_with("--") => {
                return Err(format!("shots add: unknown flag {other}"));
            }
            other => pngs.push(PathBuf::from(other)),
        }
    }
    let (page, count) = match (before, after) {
        (Some(before), Some(after)) if pngs.is_empty() && parts.is_empty() => (
            board::record_pair(&label, &verb, &before, &after, &beside)?,
            2,
        ),
        (None, None) if !parts.is_empty() && pngs.is_empty() => (
            board::record_abreast(&label, &verb, &parts, &beside)?,
            parts.len(),
        ),
        (None, None) if parts.is_empty() => {
            (board::record(&label, &verb, &pngs, &beside)?, pngs.len())
        }
        _ => {
            return Err(
                "shots add: a run is one of three — plain pictures, --before with --after, \
                 or --part words with their pictures — so pick one"
                    .to_string(),
            );
        }
    };
    println!(
        "board: {} (+{count} shot(s) in seat {} under \"{}\")",
        board::shown(&page),
        board::seat_here(),
        label
    );
    Ok(())
}

fn prune(args: &[String]) -> Result<(), String> {
    let mut seats: Vec<String> = Vec::new();
    let mut every = false;
    let mut label = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--seat" => match rest.next().map(String::as_str) {
                // Every seat only when typed: other sessions pay for a
                // prune that reached them by default.
                Some("all") => every = true,
                Some(seat) => seats.push(seat.to_string()),
                None => return Err("shots prune: --seat wants a letter, or `all`".to_string()),
            },
            "--label" => match rest.next() {
                Some(named) => label = Some(named.clone()),
                None => return Err("shots prune: --label wants a run's name".to_string()),
            },
            other => return Err(format!("shots prune: unknown argument {other}")),
        }
    }
    if seats.is_empty() && !every {
        seats.push(board::seat_here());
    }
    let whose = if every {
        sweep::Whose::Everything
    } else {
        sweep::Whose::Seats(seats.clone())
    };
    let (gone, page) = sweep::prune(&sweep::Scope {
        whose,
        label: label.clone(),
    })?;
    println!(
        "board: {} (-{gone} run(s) {}{})",
        board::shown(&page),
        if every {
            "from every seat".to_string()
        } else {
            format!("from seat {}", seats.join(", "))
        },
        label.map_or(String::new(), |label| format!(" named \"{label}\"")),
    );
    Ok(())
}

/// Milliseconds since the epoch as `YYYY-MM-DD HH:MMZ`, for the listing.
/// UTC and says so: the page shows local time, and the two must not be
/// mistaken for each other. Howard Hinnant's `civil_from_days` (xtask is
/// std only).
fn stamp(millis: u128) -> String {
    let secs = (millis / 1000) as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = era * 400 + yoe + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}Z",
        rest / 3600,
        (rest % 3600) / 60
    )
}

#[cfg(test)]
mod tests {
    use super::stamp;

    /// Dates the era arithmetic gets wrong: a leap day, a century that is
    /// not a leap year, and one that is.
    #[test]
    fn a_listing_reads_as_a_date() {
        assert_eq!(stamp(0), "1970-01-01 00:00Z");
        assert_eq!(stamp(1_709_164_800_000), "2024-02-29 00:00Z");
        assert_eq!(stamp(951_782_400_000), "2000-02-29 00:00Z");
        assert_eq!(stamp(4_107_542_400_000), "2100-03-01 00:00Z");
        // UTC, not local time.
        assert_eq!(stamp(1_787_332_329_346), "2026-08-21 17:12Z");
    }
}
