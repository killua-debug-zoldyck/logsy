//! The examples of the user guide, run through the code they
//! describe. Each test reads its table from the guide's HTML pages, so a
//! changed example is checked again and a wrong one fails here.

use std::ops::ControlFlow;
use std::path::PathBuf;

use logsy_parser::{
    BuiltinProfile, ParsedTimestamp, ParserProfile, ProfileLimits, SeverityExtraction,
    SourceTimeZone, TimestampExtraction,
};
use logsy_search::{
    CaseSensitivity, LiteralPattern, Matcher, RegexLimits, RegexPattern, compile_regex,
};

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// The text of a page of the guide.
fn page(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/user-guide")
        .join(name);
    must(std::fs::read_to_string(path))
}

/// The cells of each row of the table `<table data-examples="<name>">`,
/// without its heading row, each as [`text`] gives it.
fn table(page: &str, name: &str) -> Vec<Vec<String>> {
    let marker = format!("<table data-examples=\"{name}\">");
    let start = page.find(&marker).unwrap_or_else(|| panic!("no {marker}"));
    let end = start
        + page[start..]
            .find("</table>")
            .unwrap_or_else(|| panic!("{name} ends"));
    let rows: Vec<Vec<String>> = page[start..end]
        .split("<tr>")
        .skip(1)
        .filter(|row| !row.contains("<th>"))
        .map(|row| {
            let cells = row.split("<td>").skip(1);
            cells
                .map(|cell| text(cell.split("</td>").next().unwrap_or(cell)))
                .collect()
        })
        .collect();
    assert!(!rows.is_empty(), "the table {name} is empty");
    rows
}

/// The text of the element with `data-check="<name>"`, as [`text`] gives it.
fn checked(page: &str, name: &str) -> String {
    let marker = format!("data-check=\"{name}\"");
    let at = page.find(&marker).unwrap_or_else(|| panic!("no {marker}"));
    let open = page[..at]
        .rfind('<')
        .unwrap_or_else(|| panic!("{marker} is in no tag"));
    let tag: String = page[open + 1..]
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    let start = at
        + page[at..]
            .find('>')
            .unwrap_or_else(|| panic!("{marker} ends"))
        + 1;
    let close = format!("</{tag}>");
    let end = start
        + page[start..]
            .find(&close)
            .unwrap_or_else(|| panic!("no {close}"));
    text(&page[start..end])
}

/// The text of a piece of the guide's HTML: code between backticks, as the
/// helpers below read it, other tags left out and entities read.
fn text(html: &str) -> String {
    let html = html.replace("<code>", "`").replace("</code>", "`");
    let mut plain = String::new();
    let mut in_tag = false;
    for next in html.chars() {
        match next {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            other if !in_tag => plain.push(other),
            _ => {}
        }
    }
    let entities = [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&amp;", "&"),
    ];
    let read = entities.iter().fold(plain, |text, (entity, character)| {
        text.replace(entity, character)
    });
    read.trim().to_owned()
}

/// The text between the backticks of `cell`.
fn code(cell: &str) -> &str {
    cell.strip_prefix('`')
        .and_then(|rest| rest.strip_suffix('`'))
        .unwrap_or_else(|| panic!("not code: {cell}"))
}

/// Every text in backticks in `cell`, in order.
fn codes(cell: &str) -> Vec<&str> {
    cell.split('`').skip(1).step_by(2).collect()
}

fn switch(cell: &str) -> bool {
    match cell {
        "on" | "yes" => true,
        "off" | "no" => false,
        other => panic!("not a switch: {other}"),
    }
}

#[test]
fn every_search_example_finds_what_the_guide_says() {
    let page = page("search.html");
    for row in table(&page, "search") {
        let [pattern, is_regex, case, whole_word, line, finds] = row.as_slice() else {
            panic!("a row of six cells: {row:?}");
        };
        let (pattern, line) = (code(pattern), code(line));
        let case = if switch(case) {
            CaseSensitivity::Sensitive
        } else {
            CaseSensitivity::Insensitive
        };
        let matcher = if switch(is_regex) {
            let regex = RegexPattern {
                pattern: pattern.to_owned(),
                case,
            };
            Matcher::regex(&regex, &RegexLimits::default())
        } else {
            let literal = LiteralPattern {
                text: pattern.to_owned(),
                case,
                whole_word: switch(whole_word),
            };
            Matcher::literal(&literal)
        };
        let matcher = must(matcher);
        let mut found = Vec::new();
        let _ = matcher.for_each_match(line, |range| {
            found.push(line[range].to_owned());
            ControlFlow::<()>::Continue(())
        });
        assert_eq!(found, codes(finds), "{pattern} in {line}");
    }
}

#[test]
fn every_metric_capture_reads_the_value_the_guide_says() {
    let page = page("metrics-chart.html");
    for row in table(&page, "metric captures") {
        let [pattern, line, value] = row.as_slice() else {
            panic!("a row of three cells: {row:?}");
        };
        let (pattern, line, value) = (code(pattern), code(line), code(value));
        let regex = RegexPattern {
            pattern: pattern.to_owned(),
            case: CaseSensitivity::Sensitive,
        };
        let regex = must(compile_regex(&regex, &RegexLimits::default()));
        let names: Vec<&str> = regex.capture_names().flatten().collect();
        let [name] = names.as_slice() else {
            panic!("one named capture in {pattern}");
        };
        let captured = regex
            .captures(line)
            .and_then(|found| found.name(name))
            .map(|found| found.as_str());
        assert_eq!(captured, Some(value), "{pattern} in {line}");
    }
}

#[test]
fn every_builtin_profile_reads_its_example_as_the_guide_says() {
    let page = page("set-up-a-source.html");
    let limits = ProfileLimits::default();
    let rows = table(&page, "builtin profiles");
    assert_eq!(rows.len(), BuiltinProfile::ALL.len(), "one row per profile");
    for row in rows {
        let [name, line, level, zone] = row.as_slice() else {
            panic!("a row of four cells: {row:?}");
        };
        let line = code(line);
        let profile: ParserProfile = BuiltinProfile::ALL
            .into_iter()
            .map(|builtin| must(builtin.load(&limits)))
            .find(|profile| profile.name() == name)
            .unwrap_or_else(|| panic!("no built-in profile {name}"));
        let rule = profile
            .timestamp()
            .unwrap_or_else(|| panic!("{name} reads times"));
        let has_offset = match rule.extract(line) {
            TimestampExtraction::Parsed(ParsedTimestamp::Utc(_)) => true,
            TimestampExtraction::Parsed(ParsedTimestamp::Civil { offset, .. }) => offset.is_some(),
            other => panic!("{name} does not read the time of {line}: {other:?}"),
        };
        let expected_zone = match (has_offset, rule.timezone()) {
            (true, _) => "from the line".to_owned(),
            (false, Some(zone)) => format!("{zone}, from the profile"),
            (false, None) => "you choose it".to_owned(),
        };
        assert_eq!(zone, &expected_zone, "{name}: {line}");
        let read_level = match profile.severity().map(|rule| rule.extract(line)) {
            None | Some(SeverityExtraction::Missing) => "—",
            Some(SeverityExtraction::Parsed(severity)) => severity.name(),
            Some(other) => panic!("{name} does not read the level of {line}: {other:?}"),
        };
        assert_eq!(level, read_level, "{name}: {line}");
    }
}

#[test]
fn every_time_zone_the_guide_names_can_be_used() {
    let page = page("set-up-a-source.html");
    let line = checked(&page, "time zones");
    let zones = codes(&line);
    assert_eq!(zones.len(), 3, "{line}");
    for zone in zones {
        must(SourceTimeZone::from_name(zone));
    }
}

#[test]
fn a_profile_the_guide_says_needs_a_fraction_does_not_read_a_time_without_one() {
    let page = page("set-up-a-source.html");
    let line = checked(&page, "fraction");
    // The profile in quotes, the time in backticks.
    let name = line.split('"').nth(1).unwrap_or_else(|| panic!("{line}"));
    let [time] = codes(&line)[..] else {
        panic!("one time in backticks: {line}");
    };
    let limits = ProfileLimits::default();
    let profile = BuiltinProfile::ALL
        .into_iter()
        .map(|builtin| must(builtin.load(&limits)))
        .find(|profile| profile.name() == name)
        .unwrap_or_else(|| panic!("no built-in profile {name}"));
    let rule = profile
        .timestamp()
        .unwrap_or_else(|| panic!("{name} reads times"));
    let with_fraction = time.replace("00Z", "00.000Z");
    assert!(matches!(
        rule.extract(&with_fraction),
        TimestampExtraction::Parsed(_)
    ));
    assert!(
        !matches!(rule.extract(time), TimestampExtraction::Parsed(_)),
        "{name} reads {time}"
    );
}

/// `shortcut` as the guide's table of keys writes it, such as
/// `Ctrl + Shift + S`.
fn written(shortcut: &eframe::egui::KeyboardShortcut) -> String {
    let mut parts = Vec::new();
    if shortcut.modifiers.ctrl || shortcut.modifiers.command {
        parts.push("Ctrl".to_owned());
    }
    if shortcut.modifiers.shift {
        parts.push("Shift".to_owned());
    }
    if shortcut.modifiers.alt {
        parts.push("Alt".to_owned());
    }
    parts.push(match shortcut.logical_key {
        eframe::egui::Key::Tab => "Tab".to_owned(),
        key => key.name().to_owned(),
    });
    parts.join(" + ")
}

/// Every shortcut of the window is in the guide's table of every key
///, and a row of its keys alone says what the command list says.
#[test]
fn every_shortcut_is_in_the_guides_table_of_keys() {
    let rows = table(&page("keyboard.html"), "keys");
    for (shortcut, _, does) in logsy_app::ui::shortcuts() {
        let keys = written(&shortcut);
        let listed = rows
            .iter()
            .any(|row| row[0].split(", ").any(|part| part.trim() == keys));
        assert!(
            listed,
            "{keys} ({does}) is not in the guide's table of keys"
        );
        if let Some(row) = rows.iter().find(|row| row[0] == keys) {
            assert_eq!(row[1], does, "{keys}");
        }
    }
}
