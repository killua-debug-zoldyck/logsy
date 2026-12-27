use std::fs;

use logsy_parser::{BuiltinProfile, ProfileErrorKind, ProfileLimits};
use logsy_workspace::{
    DocumentFileError, DocumentKind, IfPresent, ParserProfileError, SavedParserProfile, Workspace,
    export_parser_profile, import_parser_profile,
};

use crate::support::{Folder, must};

/// A profile with comments and Windows line endings, which must survive.
const TEXT: &str = "# our gateway\r\nschema_version = 1\r\nname = \"Gateway\"\r\n\r\n\
                    [[fields]]\r\nname = \"depth\"   # queue\r\npattern = 'depth=(?<depth>\\d+)'\r\n\
                    type = \"integer\"\r\n";

#[test]
fn a_profile_is_kept_as_it_was_written() {
    let folder = Folder::new();
    let limits = ProfileLimits::default();
    let saved = must(SavedParserProfile::parse(TEXT, &limits));
    assert_eq!(saved.profile().name(), "Gateway");
    assert_eq!(saved.profile().fields().len(), 1);

    let path = folder.0.join("gateway.toml");
    must(export_parser_profile(&path, &saved));
    assert_eq!(must(fs::read(&path)), TEXT.as_bytes());
    assert_eq!(must(import_parser_profile(&path, &limits)).text(), TEXT);
    assert!(matches!(
        export_parser_profile(&path, &saved),
        Err(ParserProfileError::File(
            DocumentFileError::AlreadyExists { .. }
        ))
    ));

    let mut workspace = must(Workspace::create(&folder.0.join("incident.logsy")));
    must(workspace.save_parser_profile(&saved, IfPresent::Refuse));
    assert_eq!(
        must(workspace.document_names(DocumentKind::ParserProfile)),
        ["Gateway"]
    );
    let restored = must(must(workspace.parser_profile("Gateway", &limits)).ok_or("saved"));
    assert_eq!(restored.text(), TEXT);
    assert!(must(workspace.parser_profile("absent", &limits)).is_none());
}

#[test]
fn every_built_in_profile_can_be_saved() {
    let folder = Folder::new();
    let limits = ProfileLimits::default();
    let mut workspace = must(Workspace::create(&folder.0.join("incident.logsy")));
    for builtin in BuiltinProfile::ALL {
        let saved = must(SavedParserProfile::parse(builtin.text(), &limits));
        must(workspace.save_parser_profile(&saved, IfPresent::Refuse));
    }
    assert_eq!(
        must(workspace.document_names(DocumentKind::ParserProfile)).len(),
        BuiltinProfile::ALL.len()
    );
}

#[test]
fn an_invalid_or_newer_profile_is_refused_with_its_place() {
    let limits = ProfileLimits::default();
    let newer = TEXT.replace("schema_version = 1", "schema_version = 9");
    let typo = TEXT.replace("type =", "tpye =");
    for (text, key, line) in [(newer, "schema_version", 2), (typo, "fields[0].tpye", 8)] {
        let error = SavedParserProfile::parse(&text, &limits).expect_err(key);
        let location = must(error.location().ok_or("located"));
        assert_eq!(location.key, key);
        assert_eq!(location.at.map(|at| at.line), Some(line));
        assert!(
            matches!(
                error.problem(),
                Some(
                    ProfileErrorKind::UnsupportedSchemaVersion { found: 9, .. }
                        | ProfileErrorKind::UnknownKey { .. }
                )
            ),
            "{error}"
        );
    }
}
