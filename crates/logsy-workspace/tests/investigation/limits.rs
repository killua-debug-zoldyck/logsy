use logsy_workspace::{
    MAX_SAVED_LABEL_LEN, MAX_SAVED_SOURCES, MAX_SAVED_TABS, SavedInvestigation, SavedSource,
    SavedTab, SavedTimelineView, Workspace, WorkspaceError,
};

use crate::support::{Folder, load, must, plain, position, saved};

fn refused(investigation: &SavedInvestigation, what: &str) {
    let folder = Folder::new();
    let mut workspace = must(Workspace::create(&folder.workspace()));
    let Err(error) = workspace.save_investigation(investigation) else {
        panic!("saved, although there are too many or too long {what}");
    };
    assert!(
        matches!(error, WorkspaceError::InvalidState { .. }),
        "{error}"
    );
    assert!(error.to_string().contains(what), "{what}: {error}");
    assert_eq!(
        must(workspace.investigation()),
        SavedInvestigation::default(),
        "nothing was saved"
    );
}

fn with_source(source: SavedSource) -> SavedInvestigation {
    SavedInvestigation {
        sources: vec![source],
        ..SavedInvestigation::default()
    }
}

#[test]
fn as_many_sources_and_tabs_as_allowed_are_saved() {
    let folder = Folder::new();
    let largest = SavedInvestigation {
        sources: (0..MAX_SAVED_SOURCES)
            .map(|number| plain(&format!(r"C:\{number}.log")))
            .collect(),
        tabs: (0..MAX_SAVED_TABS)
            .map(|source| SavedTab::Source {
                source,
                view: logsy_workspace::SavedSourceView::default(),
            })
            .collect(),
        active_tab: Some(MAX_SAVED_TABS - 1),
        bookmarks: Vec::new(),
    };
    saved(&folder.workspace(), &largest);
    assert!(load(&folder.workspace()) == largest);
}

#[test]
fn more_than_allowed_is_refused_before_anything_is_written() {
    refused(
        &SavedInvestigation {
            sources: vec![plain(r"C:\a.log"); MAX_SAVED_SOURCES + 1],
            ..SavedInvestigation::default()
        },
        "sources",
    );
    refused(
        &SavedInvestigation {
            tabs: vec![SavedTab::Timeline(SavedTimelineView::default()); MAX_SAVED_TABS + 1],
            ..SavedInvestigation::default()
        },
        "tabs",
    );
}

#[test]
fn a_text_above_its_limit_is_refused() {
    let long = "x".repeat(MAX_SAVED_LABEL_LEN + 1);
    let mut source = plain(r"C:\a.log");
    source.label = long.clone();
    refused(&with_source(source), "sources[0].label");

    let mut source = plain(r"C:\a.log");
    source.time_zone = Some(long);
    refused(&with_source(source), "sources[0].time_zone");

    let mut source = plain(r"C:\a.log");
    source.profile = Some("#".repeat(logsy_workspace::MAX_DOCUMENT_LEN + 1));
    refused(&with_source(source), "sources[0].profile");

    refused(
        &with_source(plain(&format!(r"C:\{}", "x".repeat(200_000)))),
        "sources[0].path",
    );

    let text = Some("#".repeat(logsy_workspace::MAX_SEARCH_PROFILE_LEN + 1));
    let view = SavedTimelineView {
        text,
        ..SavedTimelineView::default()
    };
    refused(
        &SavedInvestigation {
            tabs: vec![SavedTab::Timeline(view)],
            ..SavedInvestigation::default()
        },
        "tabs[0].text",
    );
}

#[test]
fn texts_that_are_too_long_together_are_refused() {
    let sources = (0..70).map(|number| {
        let mut source = plain(r"C:\a.log");
        source.profile = Some(format!("{number}{}", "#".repeat(1_000_000)));
        source
    });
    let investigation = SavedInvestigation {
        sources: sources.collect(),
        ..SavedInvestigation::default()
    };
    refused(&investigation, "the investigation: it has 70");
}

#[test]
fn a_number_that_the_file_cannot_hold_is_refused() {
    let view = |line, offset, lines_before| logsy_workspace::SavedSourceView {
        paused: Some(logsy_workspace::SavedPause {
            anchor: Some(position(0, line, offset)),
            stale: None,
            lines_before,
        }),
        selection: None,
    };
    let large = i64::MAX as u64 + 1;
    for (view, what) in [
        (view(large, 0, 0), "tabs[0].anchor_line"),
        (view(1, large, 0), "tabs[0].anchor_offset"),
        (view(1, 0, large), "tabs[0].lines_before"),
        (view(0, 0, 0), "tabs[0].anchor_line"),
    ] {
        let investigation = SavedInvestigation {
            sources: vec![plain(r"C:\a.log")],
            tabs: vec![SavedTab::Source { source: 0, view }],
            active_tab: None,
            bookmarks: Vec::new(),
        };
        refused(&investigation, what);
    }
}

#[test]
fn a_tab_must_show_a_source_that_is_saved() {
    let source_tab = |source| SavedTab::Source {
        source,
        view: logsy_workspace::SavedSourceView::default(),
    };
    let timeline = |sources| {
        SavedTab::Timeline(SavedTimelineView {
            sources: Some(sources),
            ..SavedTimelineView::default()
        })
    };
    for (tab, what) in [
        (source_tab(1), "tabs[0].source"),
        (timeline(vec![0, 1]), "tabs[0].sources"),
        (timeline(vec![0, 0]), "tabs[0].sources"),
    ] {
        let investigation = SavedInvestigation {
            sources: vec![plain(r"C:\a.log")],
            tabs: vec![tab],
            active_tab: None,
            bookmarks: Vec::new(),
        };
        refused(&investigation, what);
    }
    let investigation = SavedInvestigation {
        active_tab: Some(0),
        ..SavedInvestigation::default()
    };
    refused(&investigation, "active_tab");
}
