use logsy_document::{DocumentError, DocumentErrorKind, Section, read_document};

/// Maps the document `text` (its version line is added) with `map`.
fn mapped<T>(
    text: &str,
    map: impl FnOnce(&Section<'_, '_>) -> Result<T, DocumentError>,
) -> Result<T, DocumentError> {
    read_document(&format!("schema_version = 1\n{text}"), 4096, 1, map)
}

#[test]
fn unknown_keys_are_named_with_their_path_and_place() {
    let error = mapped("[search]\nresult_cpa = 3\n", |root| {
        let search = root.table("search")?.ok_or_else(|| panic!("table"))?;
        search.reject_unknown_keys(&["result_cap", "context"])
    })
    .expect_err("unknown key");
    assert_eq!(error.location.key, "search.result_cpa");
    let at = error.location.at.expect("located");
    assert_eq!((at.line, at.column), (3, 1));
    assert!(error.to_string().contains("result_cap, context"), "{error}");
}

#[test]
fn values_are_typed_and_located() {
    let text = "count = 0x1F\nname = \"a\"\n[[rows]]\nid = 1\n[[rows]]\nid = 'x'\n";
    let (count, name) = mapped(text, |root| {
        Ok((
            root.required_integer("count")?.value,
            root.required_string("name")?.value.to_owned(),
        ))
    })
    .expect("valid");
    assert_eq!((count, name.as_str()), (31, "a"));
    assert_eq!(
        mapped(text, |root| Ok(root.integer("absent")?.is_none())),
        Ok(true)
    );

    let error = mapped(text, |root| {
        let (rows, _) = root.tables("rows")?;
        assert_eq!(rows.len(), 2);
        rows.iter()
            .map(|row| Ok(row.required_integer("id")?.value))
            .collect::<Result<Vec<_>, DocumentError>>()
    })
    .expect_err("wrong type");
    assert_eq!(error.location.key, "rows[1].id");
    assert_eq!(error.location.at.map(|at| at.line), Some(7));
    assert_eq!(
        error.kind,
        DocumentErrorKind::WrongType {
            expected: "integer",
            found: "string"
        }
    );
}

#[test]
fn booleans_are_typed() {
    let text = "on = true\noff = false\nword = \"true\"\n";
    let read =
        |key: &'static str| mapped(text, |root| Ok(root.boolean(key)?.map(|value| value.value)));
    assert_eq!(read("on"), Ok(Some(true)));
    assert_eq!(read("off"), Ok(Some(false)));
    assert_eq!(read("absent"), Ok(None));
    assert_eq!(
        read("word").map_err(|error| error.kind),
        Err(DocumentErrorKind::WrongType {
            expected: "boolean",
            found: "string"
        })
    );
}

#[test]
fn floats_are_never_read_from_integers() {
    let text =
        "half = 0.5\nbig = 1e300\nodd = nan\none = 1\nlist = [0.25, -1.5e-7]\nmixed = [0.5, 1]\n";
    let read = |key: &'static str| {
        mapped(text, |root| Ok(root.required_float(key)?.value)).map_err(|error| error.kind)
    };
    assert_eq!(read("half"), Ok(0.5));
    assert_eq!(read("big"), Ok(1e300));
    assert!(read("odd").is_ok_and(f64::is_nan));
    assert_eq!(read("absent"), Err(DocumentErrorKind::MissingKey));
    let wrong = DocumentErrorKind::WrongType {
        expected: "float",
        found: "integer",
    };
    assert_eq!(read("one"), Err(wrong.clone()));

    let list = |key: &'static str| {
        mapped(text, |root| {
            let values = root.required_floats(key)?.value;
            Ok(values.iter().map(|value| value.value).collect::<Vec<_>>())
        })
    };
    assert_eq!(list("list"), Ok(vec![0.25, -1.5e-7]));
    let error = list("mixed").expect_err("an integer in the list");
    assert_eq!(error.location.key, "mixed[1]");
    assert_eq!(error.kind, wrong);
    assert_eq!(
        list("absent").map_err(|error| error.kind),
        Err(DocumentErrorKind::MissingKey)
    );
}

#[test]
fn integers_beyond_64_bits_are_refused() {
    let error = mapped("count = 9223372036854775808\n", |root| {
        root.required_integer("count")
    })
    .expect_err("overflow");
    assert_eq!(error.kind, DocumentErrorKind::IntegerOverflow);
    assert_eq!(
        mapped("count = -9223372036854775808\n", |root| Ok(root
            .required_integer("count")?
            .value)),
        Ok(i64::MIN)
    );
}

#[test]
fn tables_and_arrays_of_tables_are_checked() {
    assert_eq!(
        mapped("", |root| Ok((
            root.table("t")?.is_none(),
            root.tables("a")?.0.len()
        ))),
        Ok((true, 0))
    );
    for (text, expected) in [("t = 1\n", "table"), ("t = [1]\n", "table")] {
        let error = mapped(text, |root| root.table("t").map(drop)).expect_err(text);
        assert!(error.to_string().contains(expected), "{error}");
    }
    for text in ["a = 1\n", "a = [1]\n"] {
        let error = mapped(text, |root| root.tables("a").map(drop)).expect_err(text);
        assert!(error.to_string().contains("array of tables"), "{error}");
    }
}
