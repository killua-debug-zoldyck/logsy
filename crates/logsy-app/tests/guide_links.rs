//! The pages of the user guide and of the technical reference hold together:
//! every link and picture of a page names a file of the docs, every page is in
//! the list that `nav.js` draws for its section, and every entry there is a
//! page.

use std::fs;
use std::path::{Path, PathBuf};

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

fn guide() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/user-guide")
}

fn reference() -> PathBuf {
    guide().join("../how-it-works")
}

/// The file names of the guide's pages.
fn pages() -> Vec<String> {
    pages_in(&guide())
}

/// The file names of the HTML pages in `folder`.
fn pages_in(folder: &Path) -> Vec<String> {
    let mut pages: Vec<String> = must(fs::read_dir(folder))
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".html"))
        .collect();
    pages.sort();
    pages
}

/// The values of `attribute="…"` in `text`.
fn values<'a>(text: &'a str, attribute: &str) -> Vec<&'a str> {
    let marker = format!("{attribute}=\"");
    text.match_indices(&marker)
        .filter_map(|(at, _)| {
            let start = at + marker.len();
            text[start..].find('"').map(|end| &text[start..start + end])
        })
        .collect()
}

/// Whether `target` leaves the guide: a web address or a mail address.
fn is_outside(target: &str) -> bool {
    target.contains("://") || target.starts_with("mailto:")
}

#[test]
fn every_link_and_picture_names_a_file_of_the_guide() {
    let pages = pages();
    assert!(pages.len() > 10, "{pages:?}");
    for page in &pages {
        let text = must(fs::read_to_string(guide().join(page)));
        let targets = values(&text, "href")
            .into_iter()
            .chain(values(&text, "src"));
        for target in targets.filter(|target| !is_outside(target)) {
            let file = target.split('#').next().unwrap_or(target);
            if file.is_empty() {
                continue;
            }
            assert!(
                guide().join(Path::new(file)).is_file(),
                "{page}: {target} is not a file of the guide"
            );
        }
        for shared in ["guide.css", "nav.js"] {
            assert!(text.contains(shared), "{page} does not use {shared}");
        }
    }
}

/// The pages that `nav.js` lists in its array `name`, sorted, each once.
fn listed(name: &str) -> Vec<String> {
    let nav = must(fs::read_to_string(guide().join("nav.js")));
    let start = nav
        .find(&format!("const {name}"))
        .unwrap_or_else(|| panic!("no {name}"));
    let list = &nav[start..];
    let list = &list[..list.find("];").unwrap_or(list.len())];
    let mut listed: Vec<String> = list
        .split('"')
        .filter(|part| part.ends_with(".html"))
        .map(str::to_owned)
        .collect();
    listed.sort();
    let before = listed.len();
    listed.dedup();
    assert_eq!(listed.len(), before, "{name}: a page is listed twice");
    listed
}

#[test]
fn the_list_of_tasks_has_every_page_once() {
    assert_eq!(listed("GUIDE_TASKS"), pages());
}

#[test]
fn the_start_page_links_to_every_task_and_sample() {
    let home = must(fs::read_to_string(guide().join("index.html")));
    let links = values(&home, "href");
    for task in pages().iter().filter(|name| *name != "index.html") {
        assert!(links.contains(&task.as_str()), "missing {task}");
    }
    for file in must(fs::read_dir(guide().join("samples"))) {
        let path = format!("samples/{}", must(file).file_name().to_string_lossy());
        assert!(links.contains(&path.as_str()), "missing {path}");
    }
}

#[test]
fn each_chapter_selects_an_existing_illustration() {
    let artwork = must(fs::read_to_string(guide().join("images/chapters.svg")));
    let ids = values(&artwork, "id");
    for folder in [guide(), reference()] {
        for file in pages_in(&folder) {
            if folder == guide() && file == "index.html" {
                continue;
            }
            let text = must(fs::read_to_string(folder.join(&file)));
            let scenes: Vec<_> = values(&text, "src")
                .into_iter()
                .filter_map(|url| url.split_once("chapters.svg#").map(|(_, id)| id))
                .collect();
            assert!(!scenes.is_empty(), "{file} has no illustration");
            for scene in scenes {
                assert!(ids.contains(&scene), "{file} uses missing scene {scene}");
            }
        }
    }
}

#[test]
fn the_banner_resolves_its_svg_layers_and_clipping_masks() {
    let home = must(fs::read_to_string(guide().join("index.html")));
    let (_, banner) = home
        .split_once(r#"<svg class="log-explorer""#)
        .expect("missing banner");
    let (drawing, _) = banner.split_once("</svg>").expect("unclosed banner");
    let ids = values(drawing, "id");
    for target in values(drawing, "href") {
        assert!(
            ids.contains(&target.trim_start_matches('#')),
            "missing layer {target}"
        );
    }
    for url in drawing.split("url(#").skip(1) {
        let (id, _) = url.split_once(')').expect("unclosed SVG reference");
        assert!(ids.contains(&id), "missing SVG resource {id}");
    }
}

#[test]
fn the_outage_chart_matches_the_sample_logs_minute_by_minute() {
    let home = must(fs::read_to_string(guide().join("index.html")));
    for (source, level) in [
        ("payments", "ERROR"),
        ("shop-api", "ERROR"),
        ("worker", "WARN"),
    ] {
        let log = must(fs::read_to_string(
            guide().join(format!("samples/{source}.log")),
        ));
        let (_, series) = home
            .split_once(&format!("data-source=\"{source}\""))
            .unwrap_or_else(|| panic!("missing chart for {source}"));
        let counts = values(
            series.split("</figure>").next().unwrap_or_default(),
            "value",
        );
        assert_eq!(counts.len(), 4);
        for (offset, value) in counts.iter().enumerate() {
            let start = format!("2026-12-24T10:{}:", 18 + offset);
            let expected = log
                .lines()
                .filter(|line| {
                    line.starts_with(&start) && line.split_whitespace().nth(1) == Some(level)
                })
                .count();
            assert_eq!(*value, expected.to_string(), "{source} at {start}");
        }
    }
}

#[test]
fn the_reference_list_has_every_page_once() {
    assert_eq!(listed("REFERENCE"), pages_in(&reference()));
}

#[test]
fn the_reference_map_reaches_real_sections() {
    let home = must(fs::read_to_string(reference().join("index.html")));
    let destinations = values(&home, "href");
    for name in [
        "architecture.html",
        "parser-profiles.html",
        "performance.html",
        "security.html",
        "file-formats.html",
        "glossary.html",
    ] {
        assert!(destinations.contains(&name), "missing {name}");
    }
    assert!(destinations.contains(&"architecture.html#file-to-screen"));
    for page in pages_in(&reference()) {
        let text = must(fs::read_to_string(reference().join(&page)));
        for target in values(&text, "href")
            .into_iter()
            .filter(|target| !is_outside(target))
        {
            if let Some((file, id)) = target.split_once('#') {
                let file = if file.is_empty() { &page } else { file };
                let destination = must(fs::read_to_string(reference().join(file)));
                assert!(values(&destination, "id").contains(&id), "{page}: {target}");
            }
        }
    }
}

#[test]
fn every_link_of_the_reference_names_a_file_of_the_docs() {
    let pages = pages_in(&reference());
    assert!(pages.len() > 4, "{pages:?}");
    for page in &pages {
        let text = must(fs::read_to_string(reference().join(page)));
        let targets = values(&text, "href")
            .into_iter()
            .chain(values(&text, "src"));
        for target in targets.filter(|target| !is_outside(target)) {
            let file = target.split('#').next().unwrap_or(target);
            if file.is_empty() {
                continue;
            }
            assert!(
                reference().join(Path::new(file)).is_file(),
                "{page}: {target} is not a file of the docs"
            );
        }
        for shared in ["guide.css", "nav.js"] {
            assert!(text.contains(shared), "{page} does not use {shared}");
        }
    }
}

#[test]
fn every_picture_has_a_description() {
    for page in pages() {
        let text = must(fs::read_to_string(guide().join(&page)));
        for image in text.split("<img").skip(1) {
            let tag = image.split('>').next().unwrap_or(image);
            let alt = values(tag, "alt");
            assert!(
                alt.first().is_some_and(|alt| !alt.trim().is_empty()),
                "{page}: a picture without alt text: {tag}"
            );
        }
    }
}

/// The home of the documentation website, which sends visitors on to the guide.
#[test]
fn the_site_home_links_to_files_of_the_docs() {
    let docs = guide().join("..");
    let text = must(fs::read_to_string(docs.join("index.html")));
    let refresh = values(&text, "content")
        .into_iter()
        .find_map(|content| content.strip_prefix("0; url="));
    assert_eq!(refresh, Some("user-guide/index.html"));
    let targets: Vec<&str> = values(&text, "href").into_iter().chain(refresh).collect();
    assert!(targets.contains(&"how-it-works/index.html"), "{targets:?}");
    for target in targets {
        assert!(
            docs.join(Path::new(target)).is_file(),
            "index.html: {target} is not a file of the docs"
        );
    }
}
