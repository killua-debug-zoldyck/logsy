//! Exporting the Events chart: the chosen buckets or those in view,
//! as CSV with its aggregation disclosed, with a picture if one is given.

use std::fs;

use logsy_app::{ChartExportStage, ChartShot, ExportedChart};

use crate::support::{
    Bench, about, csv_rows, forty_minutes_for, must, some, text_in_utc, text_line, wait_for_export,
};

/// A counted chart of one log: events at 0 s, 9 s, 10 s and 25 s, in the
/// first three buckets of 10 s.
fn counted() -> Bench {
    let mut bench = Bench::new();
    let lines = [(0, "a"), (9, "b"), (10, "c"), (25, "d")]
        .map(|(second, message)| text_line(second, "INFO", message))
        .concat();
    bench.log("a.log", &lines, text_in_utc());
    bench.count_with(forty_minutes_for(Some("c")));
    bench.counted();
    bench
}

#[test]
fn the_chosen_buckets_are_exported_with_what_the_others_hold() {
    let mut bench = counted();
    let active = some(bench.bench().frequency_mut());
    active.selection_mut().select(1, 240);
    active.selection_mut().extend_to(2, 240);
    let destination = bench.folder.join("export");
    bench
        .bench()
        .export_chart(ExportedChart::Events, destination.clone(), None);
    let stage = wait_for_export(&mut bench);
    assert_eq!(stage, ChartExportStage::Exported { rows: 2 });
    let export = some(bench.bench().chart_export());
    assert_eq!(export.destination(), destination.as_path());
    assert_eq!(export.chart(), ExportedChart::Events);

    let data = csv_rows(&destination.join("data.csv"));
    let total = some(data[0].iter().position(|name| name == "total"));
    let query = some(data[0].iter().position(|name| name == "query_1"));
    assert_eq!(data.len(), 3, "the header and two buckets");
    assert_eq!(
        (data[1][total].as_str(), data[2][total].as_str()),
        ("1", "1")
    );
    assert_eq!(
        (data[1][query].as_str(), data[2][query].as_str()),
        ("1", "0")
    );

    let about = about(&destination);
    for (key, value) in [
        ("kind", "event_frequency"),
        ("title", "Events"),
        ("query_1", "c"),
        ("buckets", "2"),
        ("charted_buckets", "240"),
        ("events_in_range", "2"),
        ("events_in_buckets_not_exported", "2"),
        ("complete", "true"),
    ] {
        assert_eq!(about.get(key).map(String::as_str), Some(value), "{key}");
    }
    let log = bench.folder.join("a.log");
    let paths: Vec<_> = about
        .iter()
        .filter(|(key, _)| key.ends_with("_path"))
        .collect();
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0].1, &log.to_string_lossy());
    let read = about.iter().find(|(key, _)| key.ends_with("_read"));
    assert_eq!(read.map(|(_, value)| value.as_str()), Some("complete"));
    assert!(
        !destination.join("chart.png").exists(),
        "no picture was given"
    );
}

#[test]
fn without_a_choice_the_buckets_in_view_are_exported() {
    let mut bench = counted();
    let active = some(bench.bench().frequency_mut());
    active.window_mut().zoom_in(0);
    active.window_mut().zoom_in(0);
    assert_eq!(active.window().range(), 0..60);
    let destination = bench.folder.join("export");
    bench
        .bench()
        .export_chart(ExportedChart::Events, destination.clone(), None);
    assert_eq!(
        wait_for_export(&mut bench),
        ChartExportStage::Exported { rows: 60 }
    );
    assert_eq!(about(&destination)["buckets"], "60");
}

#[test]
fn a_picture_goes_with_the_numbers_as_png() {
    let mut bench = counted();
    let stamp = some(bench.bench().chart_stamp(ExportedChart::Events));
    // A screen of 3 by 2 pixels, of which the chart is the right column.
    let screen: Vec<u8> = (0..24).collect();
    let shot = some(ChartShot::cut(
        stamp,
        "=Aggregated: each bar counts a bucket.".to_owned(),
        (&screen, 3, 2),
        (2, 0, 3, 2),
    ));
    let destination = bench.folder.join("export");
    bench
        .bench()
        .export_chart(ExportedChart::Events, destination.clone(), Some(shot));
    assert!(matches!(
        wait_for_export(&mut bench),
        ChartExportStage::Exported { .. }
    ));
    let png = must(fs::File::open(destination.join("chart.png")));
    let mut reader = must(png::Decoder::new(std::io::BufReader::new(png)).read_info());
    let mut pixels = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = must(reader.next_frame(&mut pixels));
    assert_eq!((info.width, info.height), (1, 2));
    assert_eq!(pixels, [8, 9, 10, 11, 20, 21, 22, 23]);
    let about = about(&destination);
    assert_eq!(about["picture"], "chart.png");
    assert_eq!(
        about["picture_drawn"],
        "'=Aggregated: each bar counts a bucket."
    );
}

#[test]
fn a_picture_is_cut_at_the_screens_edge_and_nothing_is_none() {
    let mut bench = counted();
    let stamp = some(bench.bench().chart_stamp(ExportedChart::Events));
    // 3 by 2 pixels, each byte its own index.
    let screen: Vec<u8> = (0..24).collect();
    let cut = |screen: (&[u8], usize, usize), part| {
        ChartShot::cut(stamp.clone(), String::new(), screen, part)
    };
    let shot = some(cut((&screen, 3, 2), (1, 1, 9, 9)));
    let png = bench.folder.join("edge");
    bench
        .bench()
        .export_chart(ExportedChart::Events, png.clone(), Some(shot));
    assert!(matches!(
        wait_for_export(&mut bench),
        ChartExportStage::Exported { .. }
    ));
    let file = must(fs::File::open(png.join("chart.png")));
    let mut reader = must(png::Decoder::new(std::io::BufReader::new(file)).read_info());
    let mut pixels = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = must(reader.next_frame(&mut pixels));
    assert_eq!((info.width, info.height), (2, 1));
    assert_eq!(pixels, (16..24).collect::<Vec<u8>>());
    for part in [(3, 0, 4, 1), (1, 1, 1, 2), (2, 0, 1, 2)] {
        assert!(cut((&screen, 3, 2), part).is_none(), "{part:?}");
    }
    // Bytes that are not a screen of that size.
    assert!(cut((&screen, 3, 3), (0, 0, 1, 1)).is_none());
    assert!(cut((&screen, usize::MAX, 2), (0, 0, 1, 1)).is_none());
}

#[test]
fn a_picture_of_another_state_of_the_chart_is_refused() {
    let mut bench = counted();
    let stamp = some(bench.bench().chart_stamp(ExportedChart::Events));
    let screen = [0u8; 4];
    let shot = some(ChartShot::cut(
        stamp,
        String::new(),
        (&screen, 1, 1),
        (0, 0, 1, 1),
    ));
    // Another choice of buckets than when the picture was asked for.
    some(bench.bench().frequency_mut())
        .selection_mut()
        .select(5, 240);
    let destination = bench.folder.join("export");
    bench
        .bench()
        .export_chart(ExportedChart::Events, destination.clone(), Some(shot));
    let ChartExportStage::Failed(why) = wait_for_export(&mut bench) else {
        panic!("a picture of other buckets");
    };
    assert!(why.contains("changed"), "{why}");
    assert!(!destination.exists());

    // A new count, with the same buckets chosen.
    let stamp = some(bench.bench().chart_stamp(ExportedChart::Events));
    let shot = some(ChartShot::cut(
        stamp,
        String::new(),
        (&screen, 1, 1),
        (0, 0, 1, 1),
    ));
    bench.bench().count_now();
    bench.wait_for_end();
    some(bench.bench().frequency_mut())
        .selection_mut()
        .select(5, 240);
    bench
        .bench()
        .export_chart(ExportedChart::Events, destination.clone(), Some(shot));
    assert!(matches!(
        wait_for_export(&mut bench),
        ChartExportStage::Failed(_)
    ));
    assert!(!destination.exists());
}

#[test]
fn an_existing_folder_is_refused_and_what_is_running_is_not_replaced() {
    let mut bench = counted();
    let mine = bench.folder.join("mine");
    must(fs::create_dir(&mine));
    bench
        .bench()
        .export_chart(ExportedChart::Events, mine.clone(), None);
    let ChartExportStage::Failed(why) = wait_for_export(&mut bench) else {
        panic!("it exists");
    };
    assert!(why.contains("already exists"), "{why}");
    assert_eq!(must(fs::read_dir(&mine)).count(), 0);

    // A second export while one runs is not started.
    let first = bench.folder.join("first");
    let second = bench.folder.join("second");
    bench
        .bench()
        .export_chart(ExportedChart::Events, first.clone(), None);
    bench
        .bench()
        .export_chart(ExportedChart::Events, second.clone(), None);
    assert!(matches!(
        wait_for_export(&mut bench),
        ChartExportStage::Exported { .. }
    ));
    assert_eq!(some(bench.bench().chart_export()).destination(), first);
    bench.frames_for_a_while();
    assert!(!second.exists());
}

#[test]
fn a_cancelled_export_stays_cancelled() {
    let mut bench = counted();
    let destination = bench.folder.join("export");
    bench
        .bench()
        .export_chart(ExportedChart::Events, destination, None);
    bench.bench().cancel_chart_export();
    let export = some(bench.bench().chart_export());
    assert_eq!(export.stage(), &ChartExportStage::Cancelled);
    // A late answer does not replace it.
    bench.frames_for_a_while();
    let export = some(bench.bench().chart_export());
    assert_eq!(export.stage(), &ChartExportStage::Cancelled);
}

#[test]
fn nothing_counted_is_nothing_to_export() {
    let mut bench = Bench::new();
    let destination = bench.folder.join("export");
    bench
        .bench()
        .export_chart(ExportedChart::Events, destination.clone(), None);
    let ChartExportStage::Failed(why) = wait_for_export(&mut bench) else {
        panic!("no chart");
    };
    assert!(why.contains("nothing to export"), "{why}");
    assert!(!destination.exists());
}
