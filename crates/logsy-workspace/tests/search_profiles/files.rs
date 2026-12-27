use std::fs;

use logsy_search::RegexLimits;
use logsy_workspace::{
    DocumentFileError, MAX_SEARCH_PROFILE_LEN, SearchProfileError, export_search_profile,
    import_search_profile,
};

use crate::support::{Folder, every_option, must};

#[test]
fn an_exported_profile_imports_the_same() {
    let folder = Folder::new();
    let path = folder.0.join("slow-payments.toml");
    let original = every_option();

    must(export_search_profile(&path, &original));

    assert_eq!(must(fs::read_to_string(&path)), original.to_text());
    let imported = must(import_search_profile(&path, &RegexLimits::default()));
    assert_eq!(imported.include(), original.include());
    assert_eq!(imported.exclude(), original.exclude());
}

#[test]
fn exporting_never_replaces_anything() {
    let folder = Folder::new();
    let path = folder.0.join("mine.toml");
    must(fs::write(&path, "mine"));
    for target in [&path, &folder.0] {
        let error = export_search_profile(target, &every_option()).expect_err("exists");
        assert!(
            matches!(
                error,
                SearchProfileError::File(DocumentFileError::AlreadyExists { .. })
            ),
            "{error}"
        );
    }
    assert_eq!(must(fs::read_to_string(&path)), "mine");
    assert!(
        export_search_profile(&folder.0.join("absent").join("x.toml"), &every_option()).is_err()
    );
}

#[test]
fn files_that_cannot_be_used_are_refused_with_their_name() {
    let folder = Folder::new();
    let path = folder.0.join("odd.toml");
    let import = || {
        import_search_profile(&path, &RegexLimits::default())
            .expect_err("refused")
            .to_string()
    };
    let missing = import();
    assert!(missing.contains("odd.toml"), "{missing}");

    must(fs::write(&path, b"schema_version = 1\n# \xFF\n"));
    let not_text = import();
    assert!(
        not_text.contains("odd.toml") && not_text.contains("UTF-8"),
        "{not_text}"
    );

    // Too large wins over not UTF-8: the end of the file is not read.
    let mut large = vec![b'#'; MAX_SEARCH_PROFILE_LEN];
    large.extend("é".repeat(10).bytes());
    must(fs::write(&path, large));
    let too_large = import();
    assert!(too_large.contains("limit"), "{too_large}");
}
