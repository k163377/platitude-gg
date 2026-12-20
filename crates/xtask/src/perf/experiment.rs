//! Cache preparation, balanced A/B order and portable result files.
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{Options, Reading};

pub(super) fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

fn order(blocks: u32) -> Vec<&'static str> {
    (0..blocks).flat_map(|_| ["A", "B", "B", "A"]).collect()
}

pub(super) fn compare(mut opts: Options) -> Result<(), String> {
    let root = crate::tree::workspace_root();
    super::guard_the_window(&root)?;
    // Each side against its own commit's Qt, or both against `--qt`'s.
    let (a, b) = {
        let _busy = crate::still::busy(&root, "perf A/B builds")?;
        let a = super::build(&root, &opts)?;
        let mut other = opts.clone();
        other.at = opts.compare.clone();
        let b = super::build(&root, &other)?;
        (
            (a.commit, format!("{} ({})", a.qt.version, a.qt_source)),
            (b.commit, format!("{} ({})", b.qt.version, b.qt_source)),
        )
    };
    println!("A/B: A {} on Qt {}; B {} on Qt {}", a.0, a.1, b.0, b.1);
    if opts.open {
        let found = super::corpus::describe(&opts.repo)?;
        freeze_corpus(&mut opts, found)?;
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let directory = opts.output.clone().unwrap_or_else(|| {
        root.join("target/perf")
            .join(platform())
            .join(format!("compare-{stamp}"))
    });
    std::fs::create_dir_all(
        directory
            .parent()
            .ok_or("comparison output has no parent")?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::create_dir(&directory).map_err(|e| e.to_string())?;
    let mut schedule =
        std::fs::File::create(directory.join("order.tsv")).map_err(|e| e.to_string())?;
    writeln!(schedule, "step\tvariant\tcommit\tqt\tcache\tresult").map_err(|e| e.to_string())?;
    let blocks = opts.runs;
    opts.runs = 1;
    opts.build = false;
    // Both shelves are built before the first timed launch, and each
    // sample warms its own binary right before it is measured: no shelf
    // switch borrows the other binary's warm cache.
    let mut expected = None;
    let mut methods = std::collections::BTreeMap::new();
    for (step, variant) in order(blocks).iter().enumerate() {
        let (commit, qt) = if *variant == "A" { &a } else { &b };
        opts.at = commit.clone();
        let output = directory.join(format!("{:03}-{variant}", step + 1));
        opts.output = Some(output.clone());
        writeln!(
            schedule,
            "{}\t{variant}\t{}\t{qt}\t{}\t{}",
            step + 1,
            opts.at,
            opts.cache,
            output.display()
        )
        .map_err(|e| e.to_string())?;
        schedule.flush().map_err(|e| e.to_string())?;
        super::run_options(opts.clone())?;
        let signature = comparison_identity(&output)?;
        if expected.as_ref().is_some_and(|before| before != &signature) {
            return Err(format!(
                "A/B environment or corpus changed; evidence remains in {}",
                directory.display()
            ));
        }
        expected = Some(signature);
        methods.insert(
            *variant,
            std::fs::read_to_string(output.join("method.txt")).map_err(|e| e.to_string())?,
        );
    }
    say_methods(&directory, methods.get("A"), methods.get("B"))?;
    println!(
        "A/B complete: {} (ABBA, {} samples per variant; compare matching cache/platform/case rows)",
        directory.display(),
        blocks * 2
    );
    Ok(())
}

/// What to say when the two sides measure differently (`Reading::method`):
/// a commit from before a change to the driver against one after it. Not a
/// refusal — the working set and the scroll rate are the same quantity on
/// both sides.
fn methods_apart(a: Option<&String>, b: Option<&String>) -> Option<String> {
    let (a, b) = (a?, b?);
    (a != b).then(|| {
        format!(
            "A and B do not measure the same way (A: {a}; B: {b}): their startup and frame \
             times are not of one kind — compare the working set and the scroll rate only"
        )
    })
}

/// Says it ([`methods_apart`]) to who watches the comparison and, in its
/// directory, to who reads the runs later.
fn say_methods(directory: &Path, a: Option<&String>, b: Option<&String>) -> Result<(), String> {
    let Some(note) = methods_apart(a, b) else {
        return Ok(());
    };
    println!("{note}");
    std::fs::write(directory.join(METHODS_APART), format!("{note}\n")).map_err(|e| e.to_string())
}

/// A build that says no method, in `method.txt`.
const NO_METHOD: &str = "not said";

/// The file of a comparison's directory that says its two sides measure
/// differently; one whose sides measure alike has none.
const METHODS_APART: &str = "methods-apart.txt";

fn freeze_corpus(opts: &mut Options, found: super::corpus::Corpus) -> Result<(), String> {
    if let Some(complaint) = super::corpus::mismatch(&found, &opts.corpus) {
        return Err(complaint);
    }
    opts.corpus = found.token;
    Ok(())
}

fn comparison_identity(output: &Path) -> Result<String, String> {
    let manifest =
        std::fs::read_to_string(output.join("manifest.txt")).map_err(|e| e.to_string())?;
    let mut identity = manifest
        .lines()
        .filter(|l| {
            [
                "os=",
                "arch=",
                "features=",
                "repo=",
                "screen=",
                "screen_hz=",
                "window=",
                "corpus=",
                "software=",
                "cache=",
            ]
            .iter()
            .any(|k| l.starts_with(k))
        })
        .collect::<Vec<_>>()
        .join("\n");
    identity.push_str(
        &std::fs::read_to_string(output.join("graphics.txt")).map_err(|e| e.to_string())?,
    );
    Ok(identity)
}

pub(super) fn prepare_cold(opts: &Options, binary: &Path, output: &Path) -> Result<(), String> {
    if opts.cache != "cold" {
        return Ok(());
    }
    // Nothing inspects the repository or calibrates between the operator's
    // executable and the launch.
    let log = std::fs::File::create(output.join("cold-prepare.log")).map_err(|e| e.to_string())?;
    let mut child = Command::new(&opts.cold_prepare)
        .arg(&opts.repo)
        .arg(binary)
        .stdin(Stdio::null())
        .stderr(log.try_clone().map_err(|e| e.to_string())?)
        .stdout(log)
        .spawn()
        .map_err(|e| format!("cold preparation: {e}"))?;
    let mut wait = crate::wait::Wait::new(
        "cold preparation",
        crate::wait::Budget::whole(Duration::from_millis(opts.watchdog_ms)),
        crate::wait::LOOK_AGAIN,
    );
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return if status.success() {
                Ok(())
            } else {
                Err(format!("cold preparation failed: {status}"))
            };
        }
        if let Err(expired) = wait.look_again("preparing repository and executable caches") {
            child.kill().map_err(|e| e.to_string())?;
            child.wait().map_err(|e| e.to_string())?;
            return Err(expired.to_string());
        }
    }
}

pub(super) fn save(output: &Path, opts: &Options, kept: &[Reading]) -> Result<(), String> {
    let mut summary =
        std::fs::File::create(output.join("measurements.tsv")).map_err(|e| e.to_string())?;
    writeln!(
        summary,
        "platform\tcache\trun\tcase\toperation\tmetric\tvalue\tunit"
    )
    .map_err(|e| e.to_string())?;
    for (run, reading) in kept.iter().enumerate() {
        for (name, value, unit) in [
            (
                "sampled-resident-peak",
                Some(reading.peak_working_set as f64),
                "bytes",
            ),
            (
                "os-resident-peak",
                reading.os_peak_working_set.map(|v| v as f64),
                "bytes",
            ),
            (
                "job-commit-peak",
                reading.job_peak_commit.map(|v| v as f64),
                "bytes",
            ),
            ("startup", reading.startup_ms.map(|v| v as f64), "ms"),
            ("first-idle", reading.idle_ms.map(|v| v as f64), "ms"),
            ("graph-fps", reading.fps, "fps"),
        ] {
            if let Some(value) = value {
                writeln!(
                    summary,
                    "{}\t{}\t{}\t-\t-\t{name}\t{value}\t{unit}",
                    platform(),
                    opts.cache,
                    run + 1
                )
                .map_err(|e| e.to_string())?;
            }
        }
        for e in &reading.events {
            if e.kind == "perf_diff_scroll_frame" {
                continue;
            }
            writeln!(
                summary,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\tms",
                platform(),
                opts.cache,
                run + 1,
                e.case,
                e.operation,
                e.kind,
                e.ms
            )
            .map_err(|e| e.to_string())?;
        }
        for line in &reading.diff_scrolls {
            let value = |key: &str| {
                super::reading::token(line, key)
                    .unwrap_or("")
                    .trim_matches('"')
            };
            for key in [
                "fps",
                "frame_p50_ms",
                "frame_p95_ms",
                "frame_p99_ms",
                "frame_max_ms",
                "over_16_ms",
                "over_100_ms",
            ] {
                let name = format!("{key}=");
                let unit = if key == "fps" {
                    "fps"
                } else if key.starts_with("over_") {
                    "frames"
                } else {
                    "ms"
                };
                writeln!(
                    summary,
                    "{}\t{}\t{}\t{}\t{}\tdiff-{key}\t{}\t{unit}",
                    platform(),
                    opts.cache,
                    run + 1,
                    value("case="),
                    value("operation="),
                    value(&name)
                )
                .map_err(|e| e.to_string())?;
            }
        }
    }
    save_method_and_graphics(output, kept)
}

/// What a comparison reads of each side beside its numbers: the graphics
/// stack it holds the two to (`comparison_identity`), and the measuring
/// method it says of them (`methods_apart`).
fn save_method_and_graphics(output: &Path, kept: &[Reading]) -> Result<(), String> {
    std::fs::write(
        output.join("method.txt"),
        kept.first()
            .and_then(|r| r.method.as_deref())
            .unwrap_or(NO_METHOD),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        output.join("graphics.txt"),
        kept.first()
            .map(|r| r.graphics.join("\n"))
            .unwrap_or_default(),
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparison_checks_the_requested_corpus_before_freezing_it() {
        let mut opts = super::super::options::parse(&["--repo", "x"].map(str::to_owned)).unwrap();
        let found = super::super::corpus::Corpus {
            token: "actual".into(),
            head: "head".into(),
            commits: 1,
            refs: 1,
            tags: 0,
            remotes: 0,
            dirty: 0,
        };
        opts.corpus = "requested".into();
        assert!(freeze_corpus(&mut opts, found.clone()).is_err());
        assert_eq!(opts.corpus, "requested");
        opts.corpus.clear();
        freeze_corpus(&mut opts, found.clone()).unwrap();
        assert_eq!(opts.corpus, "actual");
        freeze_corpus(&mut opts, found).unwrap();
    }

    #[test]
    fn two_sides_that_measure_differently_are_said_so() {
        let synced = "frames=synced start=idle".to_string();
        let silent = NO_METHOD.to_string();
        assert!(methods_apart(Some(&synced), Some(&synced)).is_none());
        assert!(methods_apart(Some(&synced), None).is_none());
        let note = methods_apart(Some(&silent), Some(&synced)).expect("two methods");
        assert!(note.contains(&synced), "{note}");
    }

    /// Who reads only the comparison's directory is told too, and a
    /// comparison of one method leaves nothing there to read.
    #[test]
    fn a_comparison_of_two_methods_says_so_beside_its_runs() {
        let synced = "frames=synced start=idle".to_string();
        let silent = NO_METHOD.to_string();
        let one = crate::yard::Yard::new("perf-one-method");
        say_methods(&one, Some(&synced), Some(&synced)).unwrap();
        assert!(!one.join(METHODS_APART).exists());
        let two = crate::yard::Yard::new("perf-two-methods");
        say_methods(&two, Some(&silent), Some(&synced)).unwrap();
        let left = std::fs::read_to_string(two.join(METHODS_APART)).expect("the sentence is kept");
        assert!(left.contains(&synced) && left.contains(&silent), "{left}");
    }

    #[test]
    fn every_block_balances_variant_and_position() {
        assert_eq!(super::order(2), ["A", "B", "B", "A", "A", "B", "B", "A"]);
    }

    #[test]
    fn saved_rows_keep_axes_and_comparison_rejects_environment_drift() {
        let output = crate::yard::Yard::new("perf-evidence");
        let opts = super::super::options::parse(&["--repo", "x"].map(str::to_owned)).unwrap();
        let mut reading = Reading {
            os_peak_working_set: Some(900),
            graphics: vec!["Adapter test".into()],
            ..Reading::default()
        };
        reading.events.push(
            super::super::interactions::read(
                "perf_colour_frame case=large operation=2 oid=abc fingerprint=f elapsed_ms=15",
            )
            .unwrap(),
        );
        reading.diff_scrolls.push("scroll_bench surface=\"diff\" case=\"large\" operation=2 fps=60 frame_p50_ms=16 frame_p95_ms=17 frame_p99_ms=18 frame_max_ms=19 over_16_ms=2 over_100_ms=0".into());
        save(&output, &opts, &[reading]).unwrap();
        let rows = std::fs::read_to_string(output.join("measurements.tsv")).unwrap();
        assert!(rows.contains(&format!(
            "{}\twarm\t1\tlarge\t2\tperf_colour_frame\t15\tms",
            platform()
        )));
        assert!(rows.contains("\tlarge\t2\tdiff-frame_p99_ms\t18\tms"));
        assert!(rows.contains("\tos-resident-peak\t900\tbytes"));
        let manifest = output.join("manifest.txt");
        std::fs::write(
            &manifest,
            "commit=A\nos=windows\ncache=warm\ncorpus=fixed\n",
        )
        .unwrap();
        let original = comparison_identity(&output).unwrap();
        std::fs::write(
            &manifest,
            "commit=B\nos=windows\ncache=warm\ncorpus=fixed\n",
        )
        .unwrap();
        assert_eq!(comparison_identity(&output).unwrap(), original);
        std::fs::write(&manifest, "commit=B\nos=linux\ncache=warm\ncorpus=fixed\n").unwrap();
        assert_ne!(comparison_identity(&output).unwrap(), original);
    }
}
