//! Two Logsy processes that save at once, simulated by two threads: each
//! save uses its own temporary file, as two processes' do.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use logsy_platform::{RecentFiles, save_recent_files};

use crate::support::{Folder, loaded, must, used};

fn list(writer: &str) -> RecentFiles {
    let paths: Vec<_> = (0..10)
        .map(|number| format!(r"C:\{writer}\{number}.log"))
        .collect();
    let paths: Vec<_> = paths.iter().map(String::as_str).collect();
    used(20, &paths)
}

#[test]
fn the_file_stays_whole_and_the_last_save_wins() {
    const SAVES: u32 = 150;
    let folder = Folder::new();
    let path = folder.recent();
    let (first, second) = (list("first"), list("second"));
    must(save_recent_files(&path, &first));
    let done = AtomicBool::new(false);

    let refused = thread::scope(|scope| {
        let reader = scope.spawn(|| {
            while !done.load(Ordering::Acquire) {
                let seen = loaded(&path);
                assert!(seen == first || seen == second, "a mixed list: {seen:?}");
            }
        });
        let save = |list| {
            let path = &path;
            move || {
                (0..SAVES)
                    .filter(|_| save_recent_files(path, list).is_err())
                    .count()
            }
        };
        let writers = [scope.spawn(save(&first)), scope.spawn(save(&second))];
        let refused: usize = writers
            .into_iter()
            .map(|writer| writer.join().unwrap_or_else(|_| panic!("a writer failed")))
            .sum();
        done.store(true, Ordering::Release);
        reader
            .join()
            .unwrap_or_else(|_| panic!("the reader failed"));
        refused
    });

    // Windows can refuse a rename while the other one runs. That save then
    // reports an error and changes nothing; most succeed.
    assert!(refused < SAVES as usize, "{refused} saves were refused");
    must(save_recent_files(&path, &second));
    assert_eq!(loaded(&path), second);
    assert_eq!(folder.names(), ["recent.toml"]);
}
