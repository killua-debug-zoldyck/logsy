use logsy_document::{
    DocumentError, DocumentErrorKind, Section, read_document, read_versioned_document,
};

fn read(text: &str, max_len: usize, version: u32) -> Result<(), DocumentError> {
    read_document(text, max_len, version, |root: &Section<'_, '_>| {
        root.reject_unknown_keys(&["schema_version", "name"])
    })
}

fn refused(text: &str) -> DocumentError {
    match read(text, 1024, 2) {
        Ok(()) => panic!("accepted: {text}"),
        Err(error) => error,
    }
}

#[test]
fn a_document_of_the_supported_version_is_mapped() {
    assert_eq!(read("schema_version = 2\nname = \"x\"\n", 1024, 2), Ok(()));
    // Windows line endings are TOML line breaks too.
    assert_eq!(
        read("schema_version = 2\r\nname = \"x\"\r\n", 1024, 2),
        Ok(())
    );
}

#[test]
fn text_above_the_limit_is_refused_before_parsing() {
    let text = "this is not TOML at all";
    assert_eq!(
        read(text, text.len() - 1, 2).expect_err("refused").kind,
        DocumentErrorKind::TooLarge {
            len: text.len(),
            max: text.len() - 1
        }
    );
    assert!(matches!(
        read(text, text.len(), 2).expect_err("refused").kind,
        DocumentErrorKind::Syntax { .. }
    ));
}

#[test]
fn a_syntax_error_is_located() {
    let error = refused("schema_version = 2\nname = \n");
    assert!(matches!(error.kind, DocumentErrorKind::Syntax { .. }));
    assert_eq!(error.location.at.map(|at| at.line), Some(2));
}

#[test]
fn the_version_is_checked_before_unknown_keys() {
    // A newer document may use keys this version does not know.
    let newer = refused("brand_new = true\nschema_version = 3\n");
    assert_eq!(
        newer.kind,
        DocumentErrorKind::UnsupportedSchemaVersion {
            found: 3,
            supported: 2
        }
    );
    assert_eq!(newer.location.key, "schema_version");
    let message = newer.to_string();
    assert!(message.starts_with("line 2, column 18: "), "{message}");
    assert!(message.contains("newer"), "{message}");

    let never = refused("schema_version = 0\n").to_string();
    assert!(never.contains("does not exist"), "{never}");
}

#[test]
fn the_version_is_required_and_is_an_integer() {
    let missing = refused("name = \"x\"\n");
    assert_eq!(missing.kind, DocumentErrorKind::MissingKey);
    assert_eq!(missing.location.key, "schema_version");
    assert_eq!(
        refused("schema_version = \"2\"\n").kind,
        DocumentErrorKind::WrongType {
            expected: "integer",
            found: "string"
        }
    );
}

fn read_versions(text: &str) -> Result<u32, DocumentError> {
    read_versioned_document(text, 1024, 2..=3, |root: &Section<'_, '_>, version| {
        root.reject_unknown_keys(&["schema_version", "name"])?;
        Ok(version)
    })
}

#[test]
fn a_reader_of_several_versions_is_told_which_one_it_reads() {
    assert_eq!(read_versions("schema_version = 2\n"), Ok(2));
    assert_eq!(read_versions("schema_version = 3\nname = \"x\"\n"), Ok(3));
}

#[test]
fn versions_outside_the_range_are_refused_naming_the_newest() {
    for found in [1, 4] {
        let error = read_versions(&format!("schema_version = {found}\n")).expect_err("refused");
        assert_eq!(
            error.kind,
            DocumentErrorKind::UnsupportedSchemaVersion {
                found,
                supported: 3
            }
        );
    }
}
