use std::fs;

use logsy_parser::RegexLimits;
use logsy_workspace::{
    ChartConfigurationError, DocumentFileError, DocumentKind, IfPresent, Workspace, WorkspaceError,
    export_chart_configuration, import_chart_configuration,
};

use crate::support::{Folder, aggregation, capture_metric, configuration, field_metric, must};

#[test]
fn an_exported_configuration_imports_identical_and_never_replaces_a_file() {
    let folder = Folder::new();
    let path = folder.0.join("queue.toml");
    let chart = configuration(capture_metric(), aggregation(0.02, &[0.9]));
    must(export_chart_configuration(&path, &chart));
    assert_eq!(
        must(import_chart_configuration(&path, &RegexLimits::default())),
        chart
    );
    let other = configuration(field_metric(), aggregation(0.02, &[]));
    assert!(matches!(
        export_chart_configuration(&path, &other),
        Err(ChartConfigurationError::File(
            DocumentFileError::AlreadyExists { .. }
        ))
    ));
    assert_eq!(must(fs::read_to_string(&path)), chart.to_text());
}

#[test]
fn a_configuration_saved_in_a_workspace_is_restored_identical() {
    let folder = Folder::new();
    let path = folder.0.join("incident.logsy");
    let limits = RegexLimits::default();
    let chart = configuration(capture_metric(), aggregation(1.0 / 30.0, &[0.999]));
    let mut workspace = must(Workspace::create(&path));
    must(workspace.save_chart_configuration(&chart, IfPresent::Refuse));
    assert!(matches!(
        workspace.save_chart_configuration(&chart, IfPresent::Refuse),
        Err(ChartConfigurationError::Workspace(
            WorkspaceError::NameTaken { .. }
        ))
    ));
    drop(workspace);

    let workspace = must(Workspace::open(&path));
    assert_eq!(
        must(workspace.document_names(DocumentKind::ChartConfiguration)),
        [chart.name()]
    );
    assert_eq!(
        must(workspace.chart_configuration(chart.name(), &limits)),
        Some(chart)
    );
    assert_eq!(must(workspace.chart_configuration("absent", &limits)), None);
}
