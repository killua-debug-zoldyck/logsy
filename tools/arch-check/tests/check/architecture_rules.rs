//! The architecture check accepts the allowed graph and rejects each kind of
//! violation with a message that names the offending edge.

use arch_check::check;

use crate::support::{Kind, Metadata};

fn messages(metadata: &Metadata, allowlist: &str) -> Vec<String> {
    check(&metadata.to_json(), allowlist)
        .unwrap_or_else(|error| panic!("inputs should be valid: {error}"))
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn engine_graph() -> Metadata {
    Metadata::new()
        .member("logsy-model")
        .member("logsy-io")
        .member("logsy-app")
        .edge("logsy-io", "logsy-model")
        .edge("logsy-app", "logsy-io")
        .edge("logsy-app", "logsy-model")
}

const ENGINE_ALLOWLIST: &str = "\
logsy-model ->
logsy-io -> logsy-model
logsy-app -> logsy-io, logsy-model
";

#[test]
fn allowed_graph_passes() {
    assert_eq!(
        messages(&engine_graph(), ENGINE_ALLOWLIST),
        Vec::<String>::new()
    );
}

#[test]
fn forbidden_edge_fails_naming_the_edge() {
    let metadata = engine_graph().edge("logsy-model", "logsy-io");
    let found = messages(&metadata, ENGINE_ALLOWLIST);

    assert!(
        found
            .iter()
            .any(|message| message.contains("logsy-model -> logsy-io")
                && message.contains("not in the allowlist")),
        "messages were: {found:?}"
    );
}

#[test]
fn dev_dependency_edges_are_checked_too() {
    let metadata = engine_graph().edge_of_kind("logsy-model", "logsy-app", Kind::Dev);
    let found = messages(&metadata, ENGINE_ALLOWLIST);

    assert!(
        found
            .iter()
            .any(|message| message.contains("logsy-model -> logsy-app")),
        "messages were: {found:?}"
    );
}

#[test]
fn cycle_fails_naming_its_edges() {
    let metadata = Metadata::new()
        .member("logsy-io")
        .member("logsy-index")
        .edge("logsy-io", "logsy-index")
        .edge("logsy-index", "logsy-io");
    // Both edges are allowlisted, so only the cycle itself is wrong.
    let allowlist = "logsy-io -> logsy-index\nlogsy-index -> logsy-io\n";
    let found = messages(&metadata, allowlist);

    assert!(
        found.iter().any(|message| message.contains("cycle")
            && message.contains("logsy-index -> logsy-io -> logsy-index")),
        "messages were: {found:?}"
    );
}

#[test]
fn ui_crate_in_core_crate_fails_naming_the_path() {
    let metadata = engine_graph()
        .external("helper")
        .external("egui")
        .edge("logsy-io", "helper")
        .edge("helper", "egui");
    let found = messages(&metadata, ENGINE_ALLOWLIST);

    assert!(
        found
            .iter()
            .any(|message| message.contains("egui")
                && message.contains("logsy-io -> helper -> egui")),
        "messages were: {found:?}"
    );
}

#[test]
fn ui_crates_are_allowed_in_the_app_crate() {
    let metadata = engine_graph()
        .external("eframe")
        .external("winit")
        .edge("logsy-app", "eframe")
        .edge("eframe", "winit");

    assert_eq!(messages(&metadata, ENGINE_ALLOWLIST), Vec::<String>::new());
}

#[test]
fn ui_crate_only_as_dev_dependency_is_allowed() {
    let metadata = engine_graph()
        .external("glow")
        .edge_of_kind("logsy-io", "glow", Kind::Dev);

    assert_eq!(messages(&metadata, ENGINE_ALLOWLIST), Vec::<String>::new());
}

#[test]
fn ui_crate_as_build_dependency_is_not_a_normal_dependency() {
    let metadata = engine_graph()
        .external("winit")
        .edge_of_kind("logsy-io", "winit", Kind::Build);

    assert_eq!(messages(&metadata, ENGINE_ALLOWLIST), Vec::<String>::new());
}

#[test]
fn another_renderer_than_glow_fails_in_the_app_crate_too() {
    for renderer in ["wgpu", "naga"] {
        for kind in [Kind::Normal, Kind::Build, Kind::Dev] {
            let metadata = engine_graph()
                .external("eframe")
                .external("egui-backend")
                .external(renderer)
                .edge_of_kind("logsy-app", "eframe", kind)
                .edge("eframe", "egui-backend")
                .edge("egui-backend", renderer);
            let found = messages(&metadata, ENGINE_ALLOWLIST);

            let path = format!("logsy-app -> eframe -> egui-backend -> {renderer}");
            assert!(
                found.iter().any(|message| message.contains(&path)),
                "messages were: {found:?}"
            );
        }
    }
}

#[test]
fn a_renderer_that_nothing_in_the_windows_build_needs_is_no_violation() {
    let metadata = engine_graph().external("wgpu");

    assert_eq!(messages(&metadata, ENGINE_ALLOWLIST), Vec::<String>::new());
}

#[test]
fn member_missing_from_allowlist_fails() {
    let metadata = engine_graph().member("logsy-search");
    let found = messages(&metadata, ENGINE_ALLOWLIST);

    assert!(
        found
            .iter()
            .any(|message| message.contains("logsy-search") && message.contains("allowlist")),
        "messages were: {found:?}"
    );
}

#[test]
fn allowlist_entry_for_crate_that_does_not_exist_fails() {
    let allowlist = format!("{ENGINE_ALLOWLIST}logsy-search -> logsy-model\n");
    let found = messages(&engine_graph(), &allowlist);

    assert!(
        found.iter().any(|message| message.contains("logsy-search")
            && message.contains("not a workspace member")),
        "messages were: {found:?}"
    );
}

#[test]
fn external_dependencies_are_not_internal_edges() {
    let metadata = engine_graph()
        .external("serde_json")
        .edge("logsy-model", "serde_json");

    assert_eq!(messages(&metadata, ENGINE_ALLOWLIST), Vec::<String>::new());
}
