use super::*;

const SHA_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const SHA_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const SHA_T: &str = "1111111111111111111111111111111111111111";

fn line(fields: [&str; 8]) -> Vec<u8> {
    let mut v = [&fields[..], &["", ""]].concat().join("\u{0}").into_bytes();
    v.push(b'\n');
    v
}

#[test]
fn parses_the_three_namespaces() {
    let mut bytes = line([
        "refs/heads/main",
        "commit",
        SHA_A,
        "",
        "refs/remotes/origin/main",
        "*",
        "1700000100",
        "",
    ]);
    bytes.extend(line([
        "refs/remotes/origin/main",
        "commit",
        SHA_A,
        "",
        "",
        "",
        "1700000100",
        "",
    ]));
    bytes.extend(line([
        "refs/tags/v1.0",
        "tag",
        SHA_T,
        SHA_B,
        "",
        "",
        "1700000200",
        "",
    ]));

    let refs = parse_refs(&bytes);
    assert_eq!(refs.len(), 3);

    let main = &refs[0];
    assert_eq!(main.kind, RefNamespace::LocalBranch);
    assert_eq!(main.short, "main");
    assert!(main.is_head);
    assert_eq!(main.upstream.as_deref(), Some("refs/remotes/origin/main"));
    assert_eq!(main.commit_oid().to_hex(), SHA_A);
    assert_eq!(main.created_unix, 1_700_000_100);

    let remote = &refs[1];
    assert_eq!(remote.kind, RefNamespace::RemoteBranch);
    assert_eq!(remote.short, "origin/main");
    assert!(!remote.is_head);

    let tag = &refs[2];
    assert_eq!(tag.kind, RefNamespace::Tag);
    assert_eq!(tag.short, "v1.0");
    assert_eq!(tag.target.to_hex(), SHA_T, "annotated tag object");
    assert_eq!(tag.commit_oid().to_hex(), SHA_B, "peeled commit");
}

#[test]
fn skips_remote_head_symref() {
    let bytes = line([
        "refs/remotes/origin/HEAD",
        "commit",
        SHA_A,
        "",
        "",
        "",
        "0",
        "",
    ]);
    assert!(parse_refs(&bytes).is_empty());
}

#[test]
fn skips_malformed_lines_but_keeps_the_rest() {
    let mut bytes = b"garbage-without-fields\n".to_vec();
    bytes.extend(line([
        "refs/heads/ok",
        "commit",
        SHA_A,
        "",
        "",
        "",
        "1",
        "",
    ]));
    let refs = parse_refs(&bytes);
    assert_eq!(refs.len(), 1);
    assert_eq!(refs[0].short, "ok");
}

#[test]
fn a_ref_requires_exactly_ten_fields_including_an_empty_last_one() {
    let fields = [
        "refs/heads/main",
        "commit",
        SHA_A,
        "",
        "",
        "",
        "1",
        "",
        "",
        "",
    ];
    let valid = fields.join("\0");
    assert!(parse_line(valid.as_bytes()).unwrap().is_some());

    for malformed in [fields[..9].join("\0"), format!("{valid}\0")] {
        assert_eq!(
            parse_line(malformed.as_bytes()),
            Err(RefsParseError(malformed)),
        );
    }
}

#[test]
fn branch_with_slash_in_name_keeps_full_short_name() {
    let bytes = line([
        "refs/heads/feature/deep/name",
        "commit",
        SHA_A,
        "",
        "",
        "",
        "1",
        "",
    ]);
    let refs = parse_refs(&bytes);
    assert_eq!(refs[0].short, "feature/deep/name");
}

/// The five `%(upstream:track)` shapes, spelled as git 2.55 writes them.
#[test]
fn a_branch_reads_how_far_it_stands_from_its_upstream() {
    let fixture = |short: &str, track: &str| {
        let name = format!("refs/heads/{short}");
        line([
            name.as_str(),
            "commit",
            SHA_A,
            "",
            "refs/remotes/origin/main",
            "",
            "1",
            track,
        ])
    };
    let mut bytes = fixture("ahead", "[ahead 2]");
    bytes.extend(fixture("behind", "[behind 1]"));
    bytes.extend(fixture("diverged", "[ahead 1, behind 1]"));
    bytes.extend(fixture("gone", "[gone]"));
    bytes.extend(fixture("level", ""));

    let counts: Vec<(u32, u32)> = parse_refs(&bytes)
        .iter()
        .map(|entry| (entry.counts.ahead, entry.counts.behind))
        .collect();
    assert_eq!(counts, vec![(2, 0), (0, 1), (1, 1), (0, 0), (0, 0)]);
}

fn entry(kind: RefNamespace, name: &str, short: &str, upstream: Option<&str>) -> RefEntry {
    RefEntry {
        name: crate::Name::from(name),
        short: crate::Name::from(short),
        kind,
        target: Oid::from_hex_str(SHA_A).expect("valid test sha"),
        peeled: None,
        upstream: upstream.map(crate::Name::from),
        is_head: false,
        created_unix: 0,
        counts: crate::AheadBehind::default(),
        tracks: None,
        merge: None,
    }
}

/// A same-named remote branch is a different branch, as git reads
/// `branch.<name>.merge`.
#[test]
fn remote_state_comes_from_the_upstream_and_nowhere_else() {
    let refs = vec![
        // upstream configured and alive
        entry(
            RefNamespace::LocalBranch,
            "refs/heads/main",
            "main",
            Some("refs/remotes/origin/main"),
        ),
        // upstream configured but the remote branch is gone
        entry(
            RefNamespace::LocalBranch,
            "refs/heads/dead",
            "dead",
            Some("refs/remotes/origin/dead"),
        ),
        // no upstream, though origin does have a same-named branch
        entry(
            RefNamespace::LocalBranch,
            "refs/heads/feature/x",
            "feature/x",
            None,
        ),
        // truly local
        entry(RefNamespace::LocalBranch, "refs/heads/local", "local", None),
        entry(
            RefNamespace::RemoteBranch,
            "refs/remotes/origin/main",
            "origin/main",
            None,
        ),
        entry(
            RefNamespace::RemoteBranch,
            "refs/remotes/origin/feature/x",
            "origin/feature/x",
            None,
        ),
    ];
    let remotes = RemoteBranches::index(&refs);
    let with_remote: HashSet<&str> = refs
        .iter()
        .filter(|r| r.kind == RefNamespace::LocalBranch)
        .filter(|r| remotes.has_counterpart(r))
        .map(|r| r.name.as_str())
        .collect();
    assert!(with_remote.contains("refs/heads/main"));
    assert!(!with_remote.contains("refs/heads/dead"), "[gone] upstream");
    assert!(
        !with_remote.contains("refs/heads/feature/x"),
        "origin/feature/x is a branch of the same name, not this branch's"
    );
    assert!(!with_remote.contains("refs/heads/local"));
}

fn at(mut e: RefEntry, sha: &str) -> RefEntry {
    e.target = Oid::from_hex_str(sha).expect("valid test sha");
    e
}

#[test]
fn folds_the_upstream_sharing_the_commit() {
    let refs = vec![
        entry(
            RefNamespace::LocalBranch,
            "refs/heads/main",
            "main",
            Some("refs/remotes/origin/main"),
        ),
        entry(
            RefNamespace::RemoteBranch,
            "refs/remotes/origin/main",
            "origin/main",
            None,
        ),
    ];
    let folded = RemoteBranches::index(&refs).folded_into_local(&refs);
    assert!(folded.contains("refs/remotes/origin/main"));
}

#[test]
fn keeps_an_upstream_left_behind_on_another_commit() {
    let refs = vec![
        entry(
            RefNamespace::LocalBranch,
            "refs/heads/topic",
            "topic",
            Some("refs/remotes/origin/topic"),
        ),
        at(
            entry(
                RefNamespace::RemoteBranch,
                "refs/remotes/origin/topic",
                "origin/topic",
                None,
            ),
            SHA_B,
        ),
    ];
    assert!(
        RemoteBranches::index(&refs)
            .folded_into_local(&refs)
            .is_empty(),
        "a drifted upstream is another row's chip"
    );
}

#[test]
fn keeps_a_second_remote_that_is_not_the_upstream() {
    let refs = vec![
        entry(
            RefNamespace::LocalBranch,
            "refs/heads/main",
            "main",
            Some("refs/remotes/origin/main"),
        ),
        entry(
            RefNamespace::RemoteBranch,
            "refs/remotes/origin/main",
            "origin/main",
            None,
        ),
        entry(
            RefNamespace::RemoteBranch,
            "refs/remotes/fork/main",
            "fork/main",
            None,
        ),
    ];
    let folded = RemoteBranches::index(&refs).folded_into_local(&refs);
    assert!(folded.contains("refs/remotes/origin/main"));
    assert!(!folded.contains("refs/remotes/fork/main"), "not the badge");
}

#[test]
fn folds_nothing_without_an_upstream() {
    let alone = vec![
        entry(
            RefNamespace::LocalBranch,
            "refs/heads/feature/x",
            "feature/x",
            None,
        ),
        entry(
            RefNamespace::RemoteBranch,
            "refs/remotes/origin/feature/x",
            "origin/feature/x",
            None,
        ),
    ];
    assert!(
        RemoteBranches::index(&alone)
            .folded_into_local(&alone)
            .is_empty(),
        "one same-named remote is still not this branch's"
    );

    let several = vec![
        entry(RefNamespace::LocalBranch, "refs/heads/main", "main", None),
        entry(
            RefNamespace::RemoteBranch,
            "refs/remotes/origin/main",
            "origin/main",
            None,
        ),
        entry(
            RefNamespace::RemoteBranch,
            "refs/remotes/fork/main",
            "fork/main",
            None,
        ),
    ];
    assert!(
        RemoteBranches::index(&several)
            .folded_into_local(&several)
            .is_empty(),
        "and neither of two is"
    );
}

#[test]
fn a_remote_ref_splits_at_the_remote_name_not_the_first_slash() {
    let names = ["origin", "my", "my/fork"];
    assert_eq!(
        split_remote_ref("origin/main", names),
        Some(("origin", "main"))
    );
    assert_eq!(
        split_remote_ref("origin/feature/x", names),
        Some(("origin", "feature/x"))
    );
    // The longest configured name wins; `my/fork` carries a slash.
    assert_eq!(
        split_remote_ref("my/fork/main", names),
        Some(("my/fork", "main"))
    );
    assert_eq!(split_remote_ref("my/other", names), Some(("my", "other")));
}

#[test]
fn a_name_no_remote_owns_does_not_split() {
    let names = ["origin"];
    assert_eq!(split_remote_ref("fork/main", names), None);
    // The bare remote name is not a remote branch.
    assert_eq!(split_remote_ref("origin", names), None);
    assert_eq!(split_remote_ref("", names), None);
    assert_eq!(split_remote_ref("origin/main", []), None);
}

#[test]
fn the_first_slash_answers_where_no_configured_remote_does() {
    // The configured list wins where it speaks…
    assert_eq!(
        split_remote_ref_or_first_slash("my/fork/main", ["my", "my/fork"]),
        Some(("my/fork", "main"))
    );
    // …and the first slash where it does not.
    assert_eq!(
        split_remote_ref_or_first_slash("fork/main", ["origin"]),
        Some(("fork", "main"))
    );
    assert_eq!(
        split_remote_ref_or_first_slash("fork/feature/x", []),
        Some(("fork", "feature/x"))
    );
    // No slash at all is still not a remote branch.
    assert_eq!(split_remote_ref_or_first_slash("main", []), None);
}

/// What a branch tracks rides the listing as git writes it — `.` for this
/// repository and a merge outside `refs/heads/` among it (git 2.55's
/// `%(upstream:remotename)` / `%(upstream:remoteref)`) — and nothing where
/// git names no upstream: a branch that tracks nothing, or whose keys
/// lead to none.
#[test]
fn a_branch_reads_what_it_tracks_off_the_listing() {
    let fixture = |short: &str, upstream: &str, remote: &str, merge: &str| {
        let name = format!("refs/heads/{short}");
        let fields = [
            name.as_str(),
            "commit",
            SHA_A,
            "",
            upstream,
            "",
            "1",
            "",
            remote,
            merge,
        ];
        let mut v = fields.join("\u{0}").into_bytes();
        v.push(b'\n');
        v
    };
    let mut bytes = fixture(
        "main",
        "refs/remotes/origin/main",
        "origin",
        "refs/heads/main",
    );
    bytes.extend(fixture("local", "refs/heads/main", ".", "refs/heads/main"));
    bytes.extend(fixture(
        "pr",
        "refs/remotes/origin/pr/12",
        "origin",
        "refs/pull/12/head",
    ));
    bytes.extend(fixture("none", "", "", ""));
    let refs = parse_refs(&bytes);
    let tracks: Vec<(Option<&str>, Option<&str>)> = refs
        .iter()
        .map(|entry| (entry.tracks.as_deref(), entry.merge.as_deref()))
        .collect();
    assert_eq!(
        tracks,
        [
            (Some("origin"), Some("refs/heads/main")),
            (Some("."), Some("refs/heads/main")),
            (Some("origin"), Some("refs/pull/12/head")),
            (None, None),
        ]
    );
}

/// A branch's upstream is a branch here by the name git gives it, which
/// the row draws; its push stays here by the remote key `.`, which the
/// press reads. The two part on a remote-tracking ref set by hand (git 2.55
/// lists `refs/remotes/origin/main` under `remotename` `.`): drawn as the
/// remote branch, pushed nowhere.
#[test]
fn an_upstream_is_here_by_its_name_and_its_push_by_the_key() {
    let entry = |upstream: &str, tracks: &str| RefEntry {
        name: "refs/heads/topic".into(),
        short: "topic".into(),
        kind: RefNamespace::LocalBranch,
        target: Oid::from_hex(SHA_A.as_bytes()).expect("an oid"),
        peeled: None,
        upstream: Some(upstream.into()),
        is_head: false,
        created_unix: 1,
        counts: crate::AheadBehind::default(),
        tracks: Some(tracks.into()),
        merge: Some(upstream.into()),
    };
    let here = |upstream: &str, tracks: &str| {
        let entry = entry(upstream, tracks);
        (entry.upstream_is_here(), entry.tracks_here())
    };
    assert_eq!(here("refs/heads/base", "."), (true, true));
    assert_eq!(here("refs/heads/origin/main", "."), (true, true));
    assert_eq!(
        here("refs/remotes/origin/main", "."),
        (false, true),
        "set by hand"
    );
    assert_eq!(here("refs/remotes/origin/main", "origin"), (false, false));
}
