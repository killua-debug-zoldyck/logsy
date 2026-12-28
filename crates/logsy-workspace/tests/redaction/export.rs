use std::fs;

use logsy_model::CancellationToken;
use logsy_workspace::{EvidenceContent, ExportOutcome, export_evidence};

use crate::support::{Source, all_bytes, contains, literal, must, record, regex, rules};

const TEXT: &str = "09:15 pay card=4111 for alice\r\n  at Pay.run(card=4111)\r\n09:16 done\r\n";

fn records() -> [logsy_model::EventRef; 2] {
    let first_end = TEXT.find("\r\n09:16").unwrap_or(0);
    [
        record(0, first_end, 1, 2),
        record(first_end + 2, TEXT.len() - 2, 3, 1),
    ]
}

#[test]
fn the_redacted_bytes_and_the_manifest_are_exact() {
    let source = Source::new(TEXT.as_bytes());
    let rules = rules(vec![
        regex("card=\\d+", "card=#"),
        literal("alice", "[NAME]"),
    ]);

    let outcome = must(source.export(&records(), &rules));

    let expected = "09:15 pay card=# for [NAME]\r\n  at Pay.run(card=#)\n09:16 done";
    assert_eq!(
        String::from_utf8_lossy(&source.exported("records.redacted")),
        expected
    );
    let ExportOutcome::Completed(summary) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(
        (summary.records, summary.bytes, summary.redactions),
        (2, expected.len() as u64, 3)
    );
    let path = source.path.display().to_string().replace('\\', "\\\\");
    assert_eq!(
        source.manifest(),
        format!(
            r#"{{"format":"logsy-evidence","version":2,"redacted":true,"records_file":"records.redacted"}}
{{"rule":0,"name":"rule <card=#>","kind":"regex","ignore_case":false,"replacement":"card=#","pattern":"card=\\d+"}}
{{"rule":1,"name":"rule <[NAME]>","kind":"literal","ignore_case":false,"whole_word":false,"replacement":"[NAME]","pattern_withheld":true}}
{{"redaction_in_record":0,"line":1,"span":{{"start":10,"end":19}},"rules":[0],"export_span":{{"start":10,"end":16}}}}
{{"redaction_in_record":0,"line":1,"span":{{"start":24,"end":29}},"rules":[1],"export_span":{{"start":21,"end":27}}}}
{{"redaction_in_record":0,"line":2,"span":{{"start":44,"end":53}},"rules":[0],"export_span":{{"start":42,"end":48}}}}
{{"record":0,"source":1,"path":"{path}","generation":0,"span":{{"start":0,"end":54}},"lines":{{"first":1,"count":2}},"redactions":3,"byte_exact":false,"export_span":{{"start":0,"end":49}}}}
{{"record":1,"source":1,"path":"{path}","generation":0,"span":{{"start":56,"end":66}},"lines":{{"first":3,"count":1}},"redactions":0,"byte_exact":true,"export_span":{{"start":50,"end":60}}}}
{{"complete":true,"records":2,"bytes":60,"redactions":3}}
"#
        )
    );
    // Never a file that could be taken for raw evidence.
    assert!(!source.folder.join("export").join("records.raw").exists());
}

#[test]
fn no_exported_file_contains_the_secret_or_a_withheld_pattern() {
    let source = Source::new(TEXT.as_bytes());
    let rules = rules(vec![literal("4111", "#"), literal("alice", "[NAME]")]);
    must(source.export(&records(), &rules));
    let exported = all_bytes(&source.folder.join("export"));
    assert!(contains(&exported, b"[NAME]"));
    for secret in ["4111", "alice"] {
        assert!(!contains(&exported, secret.as_bytes()), "{secret} leaked");
    }
}

#[test]
fn no_part_of_overlapping_matches_survives() {
    let source = Source::new(b"key=secret-value-extra;\n");
    let rules = rules(vec![
        literal("value-extra", "[LATER]"),
        literal("secret-value", "[FIRST]"),
    ]);
    must(source.export(&[record(0, 23, 1, 1)], &rules));
    // The match that starts first gives the replacement.
    assert_eq!(source.exported("records.redacted"), b"key=[FIRST];");
}

#[test]
fn the_export_replaces_exactly_what_the_preview_showed() {
    let source = Source::new(TEXT.as_bytes());
    let rules = rules(vec![
        regex("card=\\d+", "card=#"),
        literal("alice", "[NAME]"),
    ]);
    let listed = source.preview(&records(), &rules);
    must(source.export(&records(), &rules));
    let manifest = source.manifest();
    for (record, line, start, end, _) in &listed {
        let entry = format!(
            "{{\"redaction_in_record\":{record},\"line\":{line},\"span\":{{\"start\":{start},\"end\":{end}}}"
        );
        assert!(manifest.contains(&entry), "{entry}");
    }
    assert_eq!(
        manifest.matches("redaction_in_record").count(),
        listed.len()
    );
}

#[test]
fn the_original_is_unchanged() {
    let source = Source::new(TEXT.as_bytes());
    let before = must(fs::metadata(&source.path));
    let rules = rules(vec![literal("alice", "[NAME]")]);
    must(source.export(&records(), &rules));
    let after = must(fs::metadata(&source.path));
    assert_eq!(must(fs::read(&source.path)), TEXT.as_bytes());
    assert_eq!(after.len(), before.len());
    assert_eq!(must(after.modified()), must(before.modified()));
}

#[test]
fn an_unredacted_export_has_to_be_asked_for_and_says_so() {
    // There is no default and no shorter call: the content is a required
    // argument whose raw variant says what it does.
    let source = Source::new(TEXT.as_bytes());
    let target = source.folder.join("export");
    must(export_evidence(
        &target,
        &[source.evidence()],
        &records(),
        EvidenceContent::UnredactedRaw,
        &CancellationToken::new(),
    ));
    let header = source.manifest();
    let header = header.lines().next().expect("header");
    assert_eq!(
        header,
        r#"{"format":"logsy-evidence","version":2,"redacted":false,"records_file":"records.raw"}"#
    );
    assert!(contains(&source.exported("records.raw"), b"alice"));
}

#[test]
fn rules_that_match_nothing_are_visible_in_the_result() {
    let source = Source::new(TEXT.as_bytes());
    let rules = rules(vec![literal("bob", "[NAME]")]);
    let outcome = must(source.export(&records(), &rules));
    assert!(
        matches!(outcome, ExportOutcome::Completed(summary) if summary.redactions == 0),
        "{outcome:?}"
    );
    assert!(source.manifest().contains("\"redacted\":true"));
}
