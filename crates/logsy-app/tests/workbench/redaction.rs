//! Previewing and exporting redacted evidence of the bookmarks,
//! without a window: the spans shown, the bytes written, and when a redacted
//! export is refused.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use logsy_app::{
    EvidenceChoice, EvidenceStage, MAX_PREVIEWED_SPANS, RedactionDraft, RedactionStage,
    SearchLimits,
};
use logsy_model::ByteOffset;
use logsy_search::SearchConfig;
use logsy_workspace::PatternDisclosure;

use crate::support::{Bench, must, rotate, some};

const SECRET: &str = "hunter2";

/// One rule that finds `text`, whose pattern the manifest withholds.
fn draft(texts: &[&str]) -> RedactionDraft {
    let mut draft = RedactionDraft::default();
    for text in texts {
        draft.add();
        let rule = some(draft.rules.last_mut());
        rule.input.text = (*text).to_owned();
        rule.disclosure = Some(PatternDisclosure::Withhold);
    }
    draft
}

fn wait_for_preview(bench: &mut Bench) -> RedactionStage {
    bench.wait("the end of the preview", |bench| {
        bench
            .redaction_preview()
            .is_some_and(|one| one.stage() != &RedactionStage::Previewing)
    });
    some(bench.bench().redaction_preview()).stage().clone()
}

fn preview(bench: &mut Bench, draft: &RedactionDraft) -> RedactionStage {
    bench.bench().preview_redaction(draft);
    wait_for_preview(bench)
}

fn export(bench: &mut Bench, name: &str, choice: EvidenceChoice) -> (PathBuf, EvidenceStage) {
    let destination = bench.folder.join(name);
    bench.bench().export_bookmarks(destination.clone(), choice);
    bench.wait("the end of the export", |bench| {
        bench
            .evidence_export()
            .is_some_and(|one| one.stage() != &EvidenceStage::Exporting)
    });
    let stage = some(bench.bench().evidence_export()).stage().clone();
    (destination, stage)
}

/// Whether `needle` is in any file of `folder`, as bytes.
fn is_in_any_file(folder: &Path, needle: &[u8]) -> bool {
    let files = must(fs::read_dir(folder));
    files.into_iter().any(|file| {
        let bytes = must(fs::read(must(file).path()));
        bytes.windows(needle.len()).any(|window| window == needle)
    })
}

fn state_of(path: &Path) -> (Vec<u8>, u64, SystemTime) {
    let meta = must(fs::metadata(path));
    (must(fs::read(path)), meta.len(), must(meta.modified()))
}

/// The (record, line, start, end, rules from 0) of every replaced span that
/// the manifest lists.
fn manifest_spans(destination: &Path) -> Vec<(usize, u64, u64, u64, Vec<usize>)> {
    let text = must(fs::read_to_string(destination.join("manifest.jsonl")));
    let number = |line: &str, key: &str| -> u64 {
        let at = some(line.find(key)) + key.len();
        let digits: String = line[at..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        must(digits.parse::<u64>())
    };
    text.lines()
        .filter(|line| line.starts_with("{\"redaction_in_record\""))
        .map(|line| {
            let rules_at = some(line.find("\"rules\":[")) + 9;
            let rules_end = rules_at + some(line[rules_at..].find(']'));
            let rules = line[rules_at..rules_end]
                .split(',')
                .map(|rule| must(rule.parse::<usize>()))
                .collect();
            (
                number(line, "\"redaction_in_record\":") as usize,
                number(line, "\"line\":"),
                number(line, "\"start\":"),
                number(line, "\"end\":"),
                rules,
            )
        })
        .collect()
}

/// Two bookmarked CRLF lines with the secret, overlapping and adjacent
/// matches among them.
const LOG: &str = "user=alice password=hunter2 ok\r\n\
                   nothing here\r\n\
                   hunter2hunter2 and xhunter2y\r\n";

fn bench() -> Bench {
    let mut bench = Bench::showing(LOG);
    for start in [0, 46] {
        bench.bench().toggle_line(ByteOffset::new(start));
        assert_eq!(bench.bench().take_bookmark_notice(), None);
    }
    bench
}

#[test]
fn the_preview_lists_the_spans_that_the_export_replaces_and_no_secret_is_written() {
    let mut bench = bench();
    let log = bench.folder.join("app.log");
    let before = state_of(&log);
    // "ter2h" overlaps both of the adjacent secrets: one span covers all three.
    let rules = draft(&[SECRET, "ter2h"]);
    let RedactionStage::Previewed { spans, total } = preview(&mut bench, &rules) else {
        panic!("the preview did not end");
    };
    let shown: Vec<_> = spans
        .iter()
        .map(|one| (one.record, one.line, one.found.as_str(), one.rules.clone()))
        .collect();
    assert_eq!(
        shown,
        [
            (0, 1, SECRET, vec![1]),
            (1, 3, "hunter2hunter2", vec![1, 2]),
            (1, 3, SECRET, vec![1]),
        ]
    );
    assert_eq!(total, 3);
    assert!(
        spans
            .iter()
            .all(|one| one.replacement == "[REDACTED]" && !one.is_cut)
    );
    assert!(bench.bench().is_redaction_previewed(&rules));

    let (destination, stage) = export(&mut bench, "evidence", EvidenceChoice::Redacted(rules));
    let EvidenceStage::Exported { records_file, .. } = stage else {
        panic!("not exported: {stage:?}");
    };
    assert_eq!(records_file, destination.join("records.redacted"));
    assert!(!destination.join("records.raw").exists());
    assert_eq!(
        must(fs::read_to_string(&records_file)),
        "user=alice password=[REDACTED] ok\n[REDACTED] and x[REDACTED]y"
    );
    for needle in [SECRET, "hunter", "ter2", "unter2"] {
        assert!(!is_in_any_file(&destination, needle.as_bytes()), "{needle}");
    }
    let listed: Vec<_> = spans
        .iter()
        .map(|one| {
            let rules = one.rules.iter().map(|rule| rule - 1).collect();
            let span = (one.span.start().get(), one.span.end().get());
            (one.record, one.line, span.0, span.1, rules)
        })
        .collect();
    assert_eq!(
        manifest_spans(&destination),
        listed,
        "the preview and the export agree"
    );
    let manifest = must(fs::read_to_string(destination.join("manifest.jsonl")));
    assert!(manifest.contains("\"redacted\":true"));
    assert!(manifest.contains("\"pattern_withheld\":true"));
    assert_eq!(state_of(&log), before, "the source is only read");
}

#[test]
fn utf16_in_both_byte_orders_is_redacted_in_its_own_encoding() {
    for (mark, encode) in [
        ([0xFF, 0xFE], u16::to_le_bytes as fn(u16) -> [u8; 2]),
        ([0xFE, 0xFF], u16::to_be_bytes as fn(u16) -> [u8; 2]),
    ] {
        let utf16 = |text: &str| -> Vec<u8> { text.encode_utf16().flat_map(encode).collect() };
        let mut bytes = mark.to_vec();
        bytes.extend(utf16("key=hunter2;\r\n"));
        let mut bench = Bench::showing(&bytes);
        bench.bench().toggle_line(ByteOffset::new(2));
        assert_eq!(bench.bench().take_bookmark_notice(), None);
        let rules = draft(&[SECRET]);
        let stage = preview(&mut bench, &rules);
        let RedactionStage::Previewed { spans, .. } = &stage else {
            panic!("{stage:?}");
        };
        assert_eq!(spans[0].found, SECRET);
        let (destination, stage) = export(&mut bench, "evidence", EvidenceChoice::Redacted(rules));
        assert!(matches!(stage, EvidenceStage::Exported { .. }), "{stage:?}");
        assert_eq!(
            must(fs::read(destination.join("records.redacted"))),
            utf16("key=[REDACTED];")
        );
        assert!(!is_in_any_file(&destination, &utf16(SECRET)));
    }
}

#[test]
fn a_line_too_long_to_search_stops_the_preview_and_the_export() {
    let reading = must(SearchConfig::new(64, 64));
    let limits = SearchLimits {
        reading,
        ..SearchLimits::default()
    };
    let long = format!("{}{SECRET}\r\nshort\r\n", "x".repeat(100));
    let mut bench = Bench::showing_with(limits, long);
    bench.bench().toggle_line(ByteOffset::new(0));
    let rules = draft(&[SECRET]);
    let RedactionStage::Failed(why) = preview(&mut bench, &rules) else {
        panic!("a line too long was previewed");
    };
    assert!(why.contains("longer than the 64 bytes"), "{why}");
    assert!(!bench.bench().is_redaction_previewed(&rules));
    let (destination, stage) = export(&mut bench, "evidence", EvidenceChoice::Redacted(rules));
    let EvidenceStage::Failed(why) = stage else {
        panic!("exported without a preview: {stage:?}");
    };
    assert!(why.contains("Preview the redaction"), "{why}");
    assert!(!destination.exists());
}

#[test]
fn rules_that_cannot_be_used_say_why() {
    let mut bench = bench();
    let mut undecided = draft(&[SECRET]);
    undecided.rules[0].disclosure = None;
    let RedactionStage::Failed(why) = preview(&mut bench, &undecided) else {
        panic!("a rule without a disclosure");
    };
    assert_eq!(
        why,
        "Rule 1: choose whether the manifest shows its pattern."
    );

    let mut wrong = draft(&[SECRET, "(unclosed"]);
    wrong.rules[1].input.is_regex = true;
    let RedactionStage::Failed(why) = preview(&mut bench, &wrong) else {
        panic!("a pattern that does not compile");
    };
    assert!(why.starts_with("redaction rule 2: "), "{why}");

    let RedactionStage::Failed(why) = preview(&mut bench, &RedactionDraft::default()) else {
        panic!("no rule at all");
    };
    assert!(why.contains("there is no redaction rule"), "{why}");
}

#[test]
fn a_redacted_export_needs_a_preview_of_the_same_rules_and_bookmarks() {
    let mut bench = bench();
    let rules = draft(&[SECRET]);
    let (first, stage) = export(&mut bench, "none", EvidenceChoice::Redacted(rules.clone()));
    assert_eq!(
        stage,
        EvidenceStage::Failed("Preview the redaction before exporting it.".to_owned())
    );
    assert!(!first.exists());

    assert!(matches!(
        preview(&mut bench, &rules),
        RedactionStage::Previewed { .. }
    ));
    let changed = draft(&["alice"]);
    assert!(!bench.bench().is_redaction_previewed(&changed));
    let (other, stage) = export(&mut bench, "other", EvidenceChoice::Redacted(changed));
    let EvidenceStage::Failed(why) = stage else {
        panic!("other rules: {stage:?}");
    };
    assert!(why.contains("changed since the preview"), "{why}");
    assert!(!other.exists());

    // Another bookmark: the preview does not show its spans.
    bench.bench().toggle_line(ByteOffset::new(32));
    assert!(!bench.bench().is_redaction_previewed(&rules));
    let (more, stage) = export(&mut bench, "more", EvidenceChoice::Redacted(rules));
    assert!(matches!(stage, EvidenceStage::Failed(_)), "{stage:?}");
    assert!(!more.exists());
}

#[test]
fn a_rotated_file_makes_the_preview_out_of_date() {
    let mut bench = bench();
    let rules = draft(&[SECRET]);
    assert!(matches!(
        preview(&mut bench, &rules),
        RedactionStage::Previewed { .. }
    ));
    rotate(&bench.folder.join("app.log"), "another file\r\n");
    bench.wait("the rotation", |bench| {
        bench.listed_bookmarks().iter().all(|one| one.stale)
    });
    assert!(!bench.bench().is_redaction_previewed(&rules));
}

#[test]
fn a_cancelled_preview_finds_nothing_and_no_late_answer_replaces_it() {
    let mut bench = bench();
    let rules = draft(&[SECRET]);
    bench.bench().preview_redaction(&rules);
    bench.bench().cancel_redaction_preview();
    assert_eq!(
        some(bench.bench().redaction_preview()).stage(),
        &RedactionStage::Cancelled
    );
    // The task is quick: what it would have answered has come by then.
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(300) {
        bench.frame();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        some(bench.bench().redaction_preview()).stage(),
        &RedactionStage::Cancelled
    );
    assert!(!bench.bench().is_redaction_previewed(&rules));
    // A new one runs.
    assert!(matches!(
        preview(&mut bench, &rules),
        RedactionStage::Previewed { .. }
    ));
}

#[test]
fn nothing_else_starts_while_a_preview_runs() {
    let mut bench = bench();
    let rules = draft(&[SECRET]);
    bench.bench().preview_redaction(&rules);
    let destination = bench.folder.join("raw");
    bench
        .bench()
        .export_bookmarks(destination.clone(), EvidenceChoice::Raw);
    assert!(bench.bench().evidence_export().is_none());
    assert!(matches!(
        wait_for_preview(&mut bench),
        RedactionStage::Previewed { .. }
    ));
    assert!(!destination.exists());
}

#[test]
fn the_preview_shows_its_first_spans_and_counts_all() {
    let many = format!("{}\r\n", "a".repeat(MAX_PREVIEWED_SPANS + 50));
    let mut bench = Bench::showing(&many);
    bench.bench().toggle_line(ByteOffset::new(0));
    let RedactionStage::Previewed { spans, total } = preview(&mut bench, &draft(&["a"])) else {
        panic!("the preview did not end");
    };
    assert_eq!(spans.len(), MAX_PREVIEWED_SPANS);
    assert_eq!(total, (MAX_PREVIEWED_SPANS + 50) as u64);
    assert_eq!(spans[999].span.start().get(), 999);
}

#[test]
fn a_long_span_is_shown_cut() {
    let line = format!("k={}\r\n", "s".repeat(300));
    let mut bench = Bench::showing(&line);
    bench.bench().toggle_line(ByteOffset::new(0));
    let mut rules = draft(&["s+"]);
    rules.rules[0].input.is_regex = true;
    let RedactionStage::Previewed { spans, .. } = preview(&mut bench, &rules) else {
        panic!("the preview did not end");
    };
    assert!(spans[0].is_cut);
    assert_eq!(spans[0].found.len(), 256);
    assert_eq!(spans[0].span.len(), 300);
}
