use super::contract::{Said, breaches, read};
use std::collections::BTreeSet;

fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_string).collect()
}

/// The page's operation that claims and dispatches, as the harness
/// says it: begun, then its two stages.
const ACT: [&str; 3] = [
    "INFO bench: begin run=r1 owner=page op=act gen=1 order=claimed,dispatched",
    "INFO bench: stage run=r1 owner=page op=act gen=1 from=start to=claimed seq=?",
    "INFO bench: stage run=r1 owner=page op=act gen=1 from=claimed to=dispatched seq=?",
];

/// A run as the harness says one, in order: the operations' stages,
/// the completion, then each picture saved, its claims read, and the
/// window walked and its census named at the app's.
const WELL: &str = "\
INFO bench: begin run=r1 owner=page op=act gen=1 order=claimed,dispatched
INFO bench: stage run=r1 owner=page op=act gen=1 from=start to=claimed seq=1
INFO bench: stage run=r1 owner=page op=act gen=1 from=claimed to=dispatched seq=2
INFO bench: begin run=r1 owner=page op=card_latch gen=1
INFO bench: stage run=r1 owner=page op=card_latch gen=1 from=start to=back seq=3
INFO bench: stage run=r1 owner=page op=card_latch gen=1 from=back to=complete seq=4
INFO bench: complete run=r1 verb=card-latch owner=page op=card_latch gen=1 stages=4 page=settled
INFO bench: pictures run=r1 wanted=app,overlay
screenshot saved=true ink=0 path=x/app.png
INFO bench: picture run=r1 artifact=app saved=true
INFO bench: pictured run=r1 artifact=app name=card_latch holds=true
INFO bench: pictured run=r1 artifact=app name=window holds=true gained=none lost=none page=settled
INFO bench: census run=r1 page=settled state=open keys=none unnamed=none
INFO bench: census=Main,RepoPage,AppCardFace
overlay saved=true popups=1 yield=false
INFO bench: picture run=r1 artifact=overlay saved=true
INFO bench: pictured run=r1 artifact=overlay name=card_latch holds=true
INFO bench: pictured run=r1 artifact=overlay name=window holds=true gained=none lost=none page=settled
";

/// The lines of `WELL` after its completion: the pictures.
fn pictures() -> String {
    WELL.split_once("INFO bench: complete ")
        .map(|(_, rest)| rest.split_once('\n').map_or("", |(_, after)| after))
        .unwrap_or("")
        .to_string()
}

fn declared(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| (*n).to_string()).collect()
}

/// One breach was found and no other, and it points at each of `named`.
#[track_caller]
pub(super) fn one_breach(found: &[String], named: &[&str]) {
    assert_eq!(found.len(), 1, "{found:?}");
    for name in named {
        assert!(found[0].contains(*name), "{name}: {found:?}");
    }
}

/// `WELL` with one of its lines moved to the front.
fn moved_first(line: &str) -> String {
    format!("{line}\n{}", WELL.replace(&format!("{line}\n"), ""))
}

#[test]
fn only_this_runs_completion_report_can_satisfy_a_judgment() {
    let report =
        "INFO bench: report run=r1 owner=page op=card_latch gen=1 text=card_latch was=true\n";
    let at_report = |extra: &str| {
        WELL.replace(
            "INFO bench: complete ",
            &format!("{extra}INFO bench: complete "),
        )
    };
    let valid = read(&lines(&at_report(report)), "r1");
    assert!(valid.sequence.is_empty(), "{:?}", valid.sequence);
    assert_eq!(valid.reports, ["card_latch was=true"]);
    assert!(valid.satisfies("card_latch was=true"));
    assert!(valid.satisfies("overlay saved=true popups=1 yield=false"));
    let wanted = "overlay saved=true popups=3 yield=true";
    for forged in [
        format!("INFO bench: note {wanted}\n"),
        report.replace("card_latch was=true", wanted),
    ] {
        assert!(
            !read(&lines(&at_report(&forged)), "r1").satisfies(wanted),
            "{forged}"
        );
    }
    for extra in [
        "INFO bench: card_latch was=true\n".to_string(),
        "INFO bench: said run=r1 owner=page op=card_latch gen=1 stage=back: card_latch was=true\n"
            .to_string(),
        report.replace("run=r1", "run=other"),
    ] {
        assert!(
            read(&lines(&at_report(&extra)), "r1").reports.is_empty(),
            "{extra}"
        );
    }
    let late = read(&lines(&format!("{WELL}{report}")), "r1");
    assert!(late.reports.is_empty());
    one_breach(&late.sequence, &[]);
}

#[test]
fn measurements_keep_their_observation_point_and_belong_to_perf_alone() {
    let result = "perf_colour_frame elapsed_ms=12";
    let measurement = format!("INFO bench: measurement run=r1 text={result}\n");
    let perf = WELL.replace("verb=card-latch", "verb=perf");
    let valid = read(&lines(&format!("{measurement}{perf}")), "r1");
    assert!(valid.sequence.is_empty(), "{:?}", valid.sequence);
    assert!(valid.satisfies(result));
    let ordinary = read(&lines(&format!("{measurement}{WELL}")), "r1");
    assert!(!ordinary.satisfies(result));
    for note in [
        format!("INFO bench: {result}\n"),
        measurement.replace("run=r1", "run=other"),
        format!("INFO bench: report run=r1 owner=act op=1 gen=1 text={result}\n"),
    ] {
        assert!(!read(&lines(&format!("{note}{perf}")), "r1").satisfies(result));
    }
    let late = read(&lines(&format!("{perf}\n{measurement}")), "r1");
    assert!(!late.satisfies(result));
    one_breach(&late.sequence, &[]);
}

/// A judgment is read word for word: a number another begins with, a value
/// that stands where the judgment says none, and a key another ends with
/// are none of it, and one that reads the head of a value says so.
#[test]
fn a_judgment_is_read_by_its_whole_words() {
    let says = |text: &str, wanted: &str| {
        let report =
            format!("INFO bench: report run=r1 owner=page op=card_latch gen=1 text={text}\n");
        let run = WELL.replace(
            "INFO bench: complete ",
            &format!("{report}INFO bench: complete "),
        );
        read(&lines(&run), "r1").satisfies(wanted)
    };
    let menu = "diff_menu open=true rows=20 copy=true why=Finish merging first";
    assert!(says(menu, "diff_menu open=true rows=20"));
    assert!(!says(menu, "diff_menu open=true rows=2"));
    assert!(says(menu, "rows=20 copy=true"));
    assert!(!says(menu, "open=true rows=20 copy=true why="));
    assert!(says("worktree_box mark= why=", "mark= why="));
    assert!(says("worktree_box why= tip=true", "why="));
    assert!(says(menu, "why=*"));
    assert!(says(menu, "why=Finish *"));
    assert!(!says(menu, "why=Settle *"));
    assert!(!says("peek reopen=true", "open=true"));
    assert!(says("peek reopen=true open=true", "open=true"));
}

/// A stage's own lines and the facts kept are the run's history — read
/// as such, never as a claim — and a completion names each witness its
/// report read as it was kept.
#[test]
fn history_is_read_as_history_and_a_completion_names_the_witnesses_it_read() {
    let run = WELL
        .replace(
            "INFO bench: stage run=r1 owner=page op=card_latch gen=1 from=start to=back seq=3\n",
            "INFO bench: witness run=r1 owner=page op=card_latch gen=1 stage=start name=was\n\
             INFO bench: stage run=r1 owner=page op=card_latch gen=1 from=start to=back seq=3\n\
             INFO bench: said run=r1 owner=page op=card_latch gen=1 stage=back: card_latch was=true\n",
        )
        .replace(
            "stages=4 page=settled\n",
            "stages=4 page=settled witnesses=page/card_latch/1/start/was\n",
        );
    let said = read(&lines(&run), "r1");
    assert!(said.sequence.is_empty(), "{:?}", said.sequence);
    assert!(said.reports.is_empty());
    let unkept = run.replace(
        "witnesses=page/card_latch/1/start/was",
        "witnesses=page/card_latch/1/back/was",
    );
    one_breach(
        &read(&lines(&unkept), "r1").sequence,
        &["page/card_latch/1/back/was"],
    );
}

#[test]
fn a_run_that_said_everything_its_row_asks_breaches_nothing() {
    let said = read(&lines(WELL), "r1");
    assert_eq!(said.completed.as_deref(), Some("card-latch"));
    assert_eq!(said.stages.said, 4);
    assert_eq!(said.saved.len(), 2);
    assert!(said.sequence.is_empty(), "{:?}", said.sequence);
    assert!(
        breaches(
            &said,
            &["card_latch"],
            Some(&declared(&["RepoPage", "AppCardFace"]))
        )
        .is_empty()
    );
}

#[test]
fn an_event_dropped_repeated_or_out_of_order_is_a_breach_that_stands() {
    let dropped = WELL.replace(
        "INFO bench: stage run=r1 owner=page op=card_latch gen=1 from=start to=back seq=3\n",
        "",
    );
    // The line after it is off its number and off its chain, and the
    // completion's count is one over.
    let found = read(&lines(&dropped), "r1").sequence;
    assert_eq!(found.len(), 3, "{found:?}");
    for name in ["seq=4", "page/card_latch"] {
        assert!(found.iter().any(|b| b.contains(name)), "{name}: {found:?}");
    }
    let twice = WELL.replace(
        "INFO bench: complete run=r1 verb=card-latch owner=page op=card_latch gen=1 stages=4 page=settled\n",
        "INFO bench: complete run=r1 verb=card-latch owner=page op=card_latch gen=1 stages=4 page=settled\n\
         INFO bench: complete run=r1 verb=other owner=page op=card_latch gen=1 stages=4 page=settled\n",
    );
    let said = read(&lines(&twice), "r1");
    one_breach(&said.sequence, &[]);
    assert_eq!(said.completed.as_deref(), Some("card-latch"));
    assert!(
        !breaches(&said, &[], None).is_empty(),
        "nothing after it takes a breach back"
    );
    let misnumbered = WELL.replace("to=complete seq=4", "to=complete seq=5");
    one_breach(&read(&lines(&misnumbered), "r1").sequence, &["seq=5"]);
    let late = format!(
        "{WELL}INFO bench: begin run=r1 owner=window op=late gen=1\n\
         INFO bench: stage run=r1 owner=window op=late gen=1 from=start to=pressed seq=5\n"
    );
    let found = read(&lines(&late), "r1").sequence;
    assert_eq!(found.len(), 2, "its beginning and its move: {found:?}");
    assert!(found.iter().all(|b| b.contains("window/late")), "{found:?}");
    let early_claim =
        moved_first("INFO bench: pictured run=r1 artifact=app name=card_latch holds=true");
    one_breach(
        &read(&lines(&early_claim), "r1").sequence,
        &["card_latch", "app.png"],
    );
    let early_picture = moved_first("screenshot saved=true ink=0 path=x/app.png");
    one_breach(&read(&lines(&early_picture), "r1").sequence, &["app.png"]);
    let early_walk =
        moved_first("INFO bench: census run=r1 page=settled state=open keys=none unnamed=none");
    // The walk ahead of the completion, its parts not behind it, and the
    // parts with no walk before them, which are no census.
    let said = read(&lines(&early_walk), "r1");
    assert_eq!(said.sequence.len(), 3, "{:?}", said.sequence);
    assert_eq!(said.census, None);
    let unnamed = WELL.replace("INFO bench: census=Main,RepoPage,AppCardFace\n", "");
    one_breach(&read(&lines(&unnamed), "r1").sequence, &[]);
}

/// Every picture's census says the controls hold no key their part was
/// not given (`keys=none`): a loose one is a breach, and so is a census
/// that says nothing of them.
#[test]
fn a_census_with_a_loose_key_or_no_word_on_keys_is_a_breach() {
    let census = "INFO bench: census run=r1 page=settled state=open keys=none unnamed=none";
    let loose = WELL.replace(
        census,
        &census.replace("keys=none", "keys=AppMenuItem:Alt+D"),
    );
    one_breach(&read(&lines(&loose), "r1").sequence, &["AppMenuItem:Alt+D"]);
    let silent = WELL.replace(census, &census.replace(" keys=none", ""));
    one_breach(&read(&lines(&silent), "r1").sequence, &[]);
}

/// Every picture's census says every button standing in it is named
/// (`unnamed=none`): a button saying no name is a breach, and so is a
/// census that says nothing of the names.
#[test]
fn a_census_with_an_unnamed_button_or_no_word_on_names_is_a_breach() {
    let census = "INFO bench: census run=r1 page=settled state=open keys=none unnamed=none";
    let unnamed = WELL.replace(
        census,
        &census.replace(
            "unnamed=none",
            "unnamed=CloseToolButton@TabPin/ToolButton@HashPlate",
        ),
    );
    one_breach(
        &read(&lines(&unnamed), "r1").sequence,
        &["CloseToolButton@TabPin/ToolButton@HashPlate"],
    );
    let silent = WELL.replace(census, &census.replace(" unnamed=none", ""));
    one_breach(&read(&lines(&silent), "r1").sequence, &[]);
}

/// A stage's move to `complete` and a breach whose reason names one
/// are never read as a completion.
#[test]
fn a_word_later_in_a_line_never_decides_its_kind() {
    let said = read(&lines(WELL), "r1");
    assert_eq!(said.completed.as_deref(), Some("card-latch"));
    let refused = WELL.replace(
        "INFO bench: complete run=r1",
        "INFO bench: stage_breach run=r1 owner=page op=x gen=1 stage=start why=complete run=r2 twice\n\
         INFO bench: complete run=r1",
    );
    let said = read(&lines(&refused), "r1");
    assert_eq!(said.of_another_run, 0);
    one_breach(
        &said.sequence,
        &["owner=page op=x gen=1 stage=start why=complete run=r2 twice"],
    );
}

#[test]
fn a_required_claim_never_read_is_a_breach_and_so_is_one_that_fell() {
    let without = WELL.replace("name=card_latch holds=true", "name=other holds=true");
    let breaches_ = breaches(&read(&lines(&without), "r1"), &["card_latch"], None);
    one_breach(&breaches_, &["card_latch", "app.png"]);
    let fell = WELL.replace(
        "artifact=overlay name=card_latch holds=true",
        "artifact=overlay name=card_latch holds=false",
    );
    let breaches_ = breaches(&read(&lines(&fell), "r1"), &["card_latch"], None);
    one_breach(&breaches_, &["card_latch", "overlay.png"]);
}

#[test]
fn a_picture_without_the_windows_claim_or_with_a_moved_window_is_a_breach() {
    let unread = WELL.replace(
        "INFO bench: pictured run=r1 artifact=overlay name=window holds=true gained=none lost=none page=settled\n",
        "",
    );
    one_breach(
        &breaches(&read(&lines(&unread), "r1"), &[], None),
        &["overlay.png"],
    );
    let moved = WELL.replace(
        "artifact=app name=window holds=true gained=none lost=none",
        "artifact=app name=window holds=false gained=none lost=AppCardFace",
    );
    one_breach(
        &breaches(&read(&lines(&moved), "r1"), &[], None),
        &["app.png", "lost=AppCardFace"],
    );
}

/// A completion is of an operation's own transition: from a
/// generation that is over, from one standing short of `complete`, or
/// the end a breach made, it is no completion of the verb's.
#[test]
fn a_completion_off_its_operations_chain_and_another_runs_lines_are_breaches() {
    let unmoved = WELL
        .replace(
            "INFO bench: stage run=r1 owner=page op=card_latch gen=1 from=back to=complete seq=4\n",
            "",
        )
        .replace("stages=4", "stages=3");
    one_breach(
        &read(&lines(&unmoved), "r1").sequence,
        &["page/card_latch", "back"],
    );
    let stale = WELL.replace(
        "INFO bench: complete run=r1",
        "INFO bench: begin run=r1 owner=page op=card_latch gen=2\nINFO bench: complete run=r1",
    );
    one_breach(&read(&lines(&stale), "r1").sequence, &["page/card_latch"]);
    let broken = WELL.replace(
        "owner=page op=card_latch gen=1 stages=4",
        "owner=none op=none gen=0 stages=4",
    );
    one_breach(&read(&lines(&broken), "r1").sequence, &[]);
    let other = format!("{WELL}INFO bench: pictured run=r0 artifact=app name=window holds=false\n");
    let said = read(&lines(&other), "r1");
    assert_eq!(said.of_another_run, 1);
    one_breach(&breaches(&said, &[], None), &[]);
}

/// Two operations with no join between them: every interleaving of
/// their lines, and every observation said between them, passes or
/// fails alike — here, every one passes.
#[test]
fn independent_operations_pass_alike_in_every_interleaving() {
    let window = [
        "INFO bench: begin run=r1 owner=window op=clear gen=1 order=pressed,cleared",
        "INFO bench: stage run=r1 owner=window op=clear gen=1 from=start to=pressed seq=?",
        "INFO bench: stage run=r1 owner=window op=clear gen=1 from=pressed to=cleared seq=?",
    ];
    let noise = "INFO bench: clear_ready waiting=page";
    let mut verdicts = BTreeSet::new();
    for mask in 0u32..(1 << 6) {
        if mask.count_ones() != 3 {
            continue;
        }
        let (mut a, mut w) = (ACT.iter(), window.iter());
        let mut said = Vec::new();
        for bit in 0..6 {
            let next = if mask & (1 << bit) != 0 {
                a.next()
            } else {
                w.next()
            };
            said.push(next.expect("three of each").to_string());
            // The observations between them: said or not, held or not.
            if bit % 2 == 0 {
                said.push(noise.to_string());
                said.push("INFO bench: clear_ready waiting=nothing".to_string());
            }
        }
        let mut seq = 0;
        for line in &mut said {
            if line.contains("seq=?") {
                seq += 1;
                *line = line.replace("seq=?", &format!("seq={seq}"));
            }
        }
        said.push(format!(
            "INFO bench: stage run=r1 owner=window op=clear gen=1 from=cleared to=complete seq={}",
            seq + 1
        ));
        said.push(format!(
            "INFO bench: complete run=r1 verb=commands-clear owner=window op=clear gen=1 stages={} \
             page=settled",
            seq + 1
        ));
        said.extend(lines(&pictures()));
        verdicts.insert(breaches(&read(&said, "r1"), &[], None));
    }
    assert_eq!(verdicts.len(), 1, "{verdicts:?}");
    assert!(verdicts.iter().all(Vec::is_empty), "{verdicts:?}");
}

#[test]
fn a_completion_on_an_arriving_page_is_a_breach_unless_the_verb_said_it_would() {
    let completion = "stages=4 page=settled";
    let arriving = WELL.replace(completion, "stages=4 page=arriving:graph,rows:wip0");
    let said = read(&lines(&arriving), "r1");
    assert_eq!(said.arriving, ["graph", "rows:wip0"]);
    one_breach(&breaches(&said, &[], None), &["(graph rows:wip0)"]);
    let declared = WELL.replace(
        completion,
        "stages=4 page=arriving:graph expected=graph,details",
    );
    assert!(breaches(&read(&lines(&declared), "r1"), &[], None).is_empty());
    let half = WELL.replace(
        completion,
        "stages=4 page=arriving:graph,details expected=graph",
    );
    one_breach(
        &breaches(&read(&lines(&half), "r1"), &[], None),
        &["(details)"],
    );
    let any = WELL.replace(
        completion,
        "stages=4 page=arriving:graph,details expected=*",
    );
    assert!(breaches(&read(&lines(&any), "r1"), &[], None).is_empty());
}

/// A picture is judged on the page as it stood then, as the completion is: settled, or arriving only in reads
/// the verb named — the parts agreeing says nothing of it. And a claim that says nothing of the page is one.
#[test]
fn a_picture_on_an_arriving_page_is_a_breach_unless_the_verb_said_it_would() {
    let overlay = "artifact=overlay name=window holds=true gained=none lost=none page=settled";
    let arriving = WELL.replace(
        overlay,
        "artifact=overlay name=window holds=true gained=none lost=none page=arriving:readings",
    );
    let said = read(&lines(&arriving), "r1");
    assert_eq!(
        said.pictured[3].page.as_deref(),
        Some(&["readings".to_string()][..])
    );
    one_breach(&breaches(&said, &[], None), &["overlay.png", "(readings)"]);
    let declared = arriving.replace(
        "stages=4 page=settled",
        "stages=4 page=settled expected=readings",
    );
    assert!(breaches(&read(&lines(&declared), "r1"), &[], None).is_empty());
    let unsaid = WELL.replace(
        overlay,
        "artifact=overlay name=window holds=true gained=none lost=none",
    );
    one_breach(
        &breaches(&read(&lines(&unsaid), "r1"), &[], None),
        &["overlay.png"],
    );
}

/// The pictures a run asks for are the pictures it has to save: one asked for and not saved, or saved
/// without being asked for, or never said, is a breach — and a save that failed is not taken back by the
/// pictures after it.
#[test]
fn the_pictures_asked_for_are_the_pictures_saved() {
    let scene_owed = WELL.replace("wanted=app,overlay", "wanted=app,overlay,scene");
    one_breach(
        &breaches(&read(&lines(&scene_owed), "r1"), &[], None),
        &["scene.png"],
    );
    let failed = WELL.replace(
        "INFO bench: picture run=r1 artifact=overlay saved=true",
        "INFO bench: picture run=r1 artifact=overlay saved=false",
    );
    let said = read(&lines(&failed), "r1");
    // The save that failed, and the disk's overlay.png that is not the run's.
    let breaches_ = breaches(&said, &[], None);
    assert_eq!(breaches_.len(), 2, "{breaches_:?}");
    assert!(
        breaches_.iter().all(|b| b.contains("overlay")),
        "{breaches_:?}"
    );
    let unasked = WELL.replace("wanted=app,overlay", "wanted=app");
    one_breach(
        &breaches(&read(&lines(&unasked), "r1"), &[], None),
        &["overlay.png"],
    );
    let unsaid = WELL.replace("INFO bench: pictures run=r1 wanted=app,overlay\n", "");
    one_breach(&breaches(&read(&lines(&unsaid), "r1"), &[], None), &[]);
    let twice = WELL.replace(
        "INFO bench: pictures run=r1 wanted=app,overlay\n",
        "INFO bench: pictures run=r1 wanted=app,overlay\nINFO bench: pictures run=r1 wanted=app\n",
    );
    let said = read(&lines(&twice), "r1");
    one_breach(&said.sequence, &[]);
    assert_eq!(
        said.wanted,
        Some(vec!["app".to_string(), "overlay".to_string()]),
        "the first asking stands"
    );
    let early = moved_first("INFO bench: pictures run=r1 wanted=app,overlay");
    one_breach(&read(&lines(&early), "r1").sequence, &[]);
}

#[test]
fn a_part_the_row_promises_and_the_picture_lacks_is_a_breach_and_an_unwalked_picture_too() {
    let said = read(&lines(WELL), "r1");
    let found = breaches(&said, &[], Some(&declared(&["RepoPage", "SettingsDialog"])));
    one_breach(&found, &["SettingsDialog"]);
    assert!(!found[0].contains("RepoPage"), "{found:?}");
    let unwalked: Vec<String> = lines(WELL)
        .into_iter()
        .filter(|l| !l.contains("census"))
        .collect();
    one_breach(&breaches(&read(&unwalked, "r1"), &[], None), &["app.png"]);
    assert!(
        breaches(&Said::default(), &["x"], None).is_empty(),
        "nothing pictured is the ceiling's red"
    );
}
