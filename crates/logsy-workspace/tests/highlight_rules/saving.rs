use std::fs;

use logsy_io::{
    EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding, read_text_prefix,
};
use logsy_model::{ByteOffset, ByteSpan};
use logsy_search::{HighlightLimit, RegexLimits};
use logsy_workspace::{
    DocumentKind, HighlightRulesError, HighlightStyle, IfPresent, Workspace,
    export_highlight_rules, import_highlight_rules,
};

use crate::support::{Folder, example, literal, must, rules};

#[test]
fn exported_rules_import_the_same_and_never_replace_a_file() {
    let folder = Folder::new();
    let path = folder.0.join("payments.toml");
    must(export_highlight_rules(&path, &example()));
    let imported = must(import_highlight_rules(&path, &RegexLimits::default()));
    assert_eq!(imported.rules(), example().rules());

    let before = must(fs::read(&path));
    let error = export_highlight_rules(&path, &example()).expect_err("exists");
    assert!(matches!(error, HighlightRulesError::File(_)), "{error}");
    assert_eq!(must(fs::read(&path)), before);
}

#[test]
fn rules_are_saved_in_a_workspace_and_validated_when_loaded() {
    let folder = Folder::new();
    let path = folder.0.join("incident.logsy");
    let limits = RegexLimits::default();
    let mut workspace = must(Workspace::create(&path));
    must(workspace.save_highlight_rules(&example(), IfPresent::Refuse));
    assert!(
        workspace
            .save_highlight_rules(&example(), IfPresent::Refuse)
            .is_err()
    );
    let changed = rules("Payments", vec![literal("new", HighlightStyle::Muted)]);
    must(workspace.save_highlight_rules(&changed, IfPresent::Replace));
    drop(workspace);

    let mut workspace = must(Workspace::open(&path));
    let names = must(workspace.document_names(DocumentKind::HighlightRules));
    assert_eq!(names, ["Payments"]);
    let loaded = must(must(workspace.highlight_rules("Payments", &limits)).ok_or("saved"));
    assert_eq!(loaded.rules(), changed.rules());
    assert!(must(workspace.highlight_rules("absent", &limits)).is_none());

    must(workspace.save_document(
        DocumentKind::HighlightRules,
        "later",
        "schema_version = 2\n",
        IfPresent::Refuse,
    ));
    let error = workspace
        .highlight_rules("later", &limits)
        .expect_err("newer");
    assert!(error.to_string().contains("newer"), "{error}");
}

#[test]
fn saved_rules_highlight_a_line_with_their_styles() {
    let folder = Folder::new();
    let path = folder.0.join("app.log");
    let text = "payment TIMEOUT: took 12345ms";
    must(fs::write(&path, text));
    let reader = must(PositionedReader::open(&path, ReadLimits::default()));
    let encoding = must(detect_source_encoding(&reader, EncodingChoice::Detect));
    let end = ByteOffset::new(text.len() as u64);
    let span = must(ByteSpan::new(ByteOffset::new(0), end));
    let line = must(read_text_prefix(&reader, span, encoding.encoding, 1_000));

    let rules = example();
    let highlighter = must(rules.highlighter(HighlightLimit::default()));
    let highlights = must(highlighter.highlight(&line));

    let styled: Vec<_> = highlights
        .spans
        .iter()
        .map(|found| {
            let (start, end) = (found.span.start().get(), found.span.end().get());
            (
                &text[start as usize..end as usize],
                rules.rules()[found.rule].style,
            )
        })
        .collect();
    assert_eq!(
        styled,
        [
            ("TIMEOUT", HighlightStyle::Critical),
            ("took 12345ms", HighlightStyle::Important)
        ]
    );
}

#[test]
fn a_search_profile_of_the_same_name_is_another_document() {
    let folder = Folder::new();
    let mut workspace = must(Workspace::create(&folder.0.join("incident.logsy")));
    must(workspace.save_highlight_rules(&example(), IfPresent::Refuse));
    assert!(must(workspace.document_names(DocumentKind::SearchProfile)).is_empty());
    must(workspace.save_document(
        DocumentKind::SearchProfile,
        "Payments",
        "a search",
        IfPresent::Refuse,
    ));
    let limits = RegexLimits::default();
    assert!(must(workspace.highlight_rules("Payments", &limits)).is_some());
}
