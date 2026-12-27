use std::collections::HashSet;

use logsy_workspace::HighlightStyle;

#[test]
fn every_style_differs_by_name_label_and_by_a_cue_other_than_colour() {
    let count = HighlightStyle::ALL.len();
    let names: HashSet<_> = HighlightStyle::ALL
        .iter()
        .map(|style| style.name())
        .collect();
    let labels: HashSet<_> = HighlightStyle::ALL
        .iter()
        .map(|style| style.label())
        .collect();
    let cues: HashSet<_> = HighlightStyle::ALL
        .iter()
        .map(|style| style.cue())
        .collect();
    assert_eq!(
        (names.len(), labels.len(), cues.len()),
        (count, count, count)
    );
}

#[test]
fn a_style_is_found_by_its_name_only() {
    for style in HighlightStyle::ALL {
        assert_eq!(HighlightStyle::from_name(style.name()), Some(style));
    }
    for other in ["", "Critical", "red", "#FB923C"] {
        assert_eq!(HighlightStyle::from_name(other), None);
    }
}
