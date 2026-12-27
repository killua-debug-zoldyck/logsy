use logsy_document::{DocumentError, DocumentWriter, Section, read_document};

#[test]
fn what_is_written_reads_back_the_same() {
    let mut document = DocumentWriter::new(7);
    document.integer("low", i64::MIN);
    document.table("limits");
    document.integer("high", i64::MAX);
    let text = document.finish();
    assert_eq!(
        text,
        "schema_version = 7\nlow = -9223372036854775808\n\n[limits]\nhigh = 9223372036854775807\n"
    );

    let values = read_document(&text, 1024, 7, |root: &Section<'_, '_>| {
        let limits = root.table("limits")?.ok_or_else(|| panic!("table"))?;
        Ok::<_, DocumentError>((
            root.required_integer("low")?.value,
            limits.required_integer("high")?.value,
        ))
    });
    assert_eq!(values, Ok((i64::MIN, i64::MAX)));
}

#[test]
fn every_character_is_written_so_that_it_reads_back() {
    let every: String = (0..=0x2FF)
        .chain([0x2028, 0xFEFF, 0xFFFD, 0x1F50D])
        .filter_map(char::from_u32)
        .collect();
    let mut document = DocumentWriter::new(1);
    document.array_item("rows");
    document.string("text", &every);
    document.boolean("flag", true);
    document.array_item("rows");
    document.boolean("flag", false);
    let text = document.finish();
    assert!(
        text.lines().all(|line| !line.chars().any(char::is_control)),
        "no raw control character"
    );

    let rows = read_document(&text, 8192, 1, |root: &Section<'_, '_>| {
        let (rows, _) = root.tables("rows")?;
        rows.iter()
            .map(|row| {
                let text = row.string("text")?.map(|text| text.value.to_owned());
                Ok((text, row.boolean("flag")?.map(|flag| flag.value)))
            })
            .collect::<Result<Vec<_>, DocumentError>>()
    });
    assert_eq!(
        rows,
        Ok(vec![(Some(every), Some(true)), (None, Some(false))])
    );
}

#[test]
fn floats_read_back_bit_for_bit() {
    let values = [
        0.1 + 0.2,
        1.0,
        -0.0,
        1e16,
        f64::MAX,
        f64::MIN_POSITIVE,
        5e-324,
        1.0 / 3.0,
    ];
    let mut document = DocumentWriter::new(1);
    for value in values {
        document.array_item("rows");
        document.float("value", value);
    }
    document.table("all");
    document.floats("values", &values);
    document.floats("none", &[]);
    let text = document.finish();

    let read = read_document(&text, 4096, 1, |root: &Section<'_, '_>| {
        let mut read = Vec::new();
        for row in root.tables("rows")?.0 {
            read.push(row.required_float("value")?.value.to_bits());
        }
        let all = root.table("all")?.ok_or_else(|| panic!("table"))?;
        assert!(all.required_floats("none")?.value.is_empty());
        for value in all.required_floats("values")?.value {
            read.push(value.value.to_bits());
        }
        Ok::<_, DocumentError>(read)
    });
    let bits: Vec<_> = values.iter().chain(&values).map(|v| v.to_bits()).collect();
    assert_eq!(read, Ok(bits));
}
