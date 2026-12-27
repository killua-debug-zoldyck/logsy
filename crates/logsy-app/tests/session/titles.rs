use std::fs;

use crate::support::{Folder, must, open, session, some};

fn titles(session: &logsy_app::Session) -> Vec<String> {
    session.tab_titles().into_iter().map(|(_, t)| t).collect()
}

#[test]
fn files_of_the_same_name_show_as_much_of_their_folder_as_they_need() {
    let folder = Folder::new();
    for path in ["web1/logs", "web2/logs", "db"] {
        must(fs::create_dir_all(folder.0.join(path)));
    }
    let paths = ["web1/logs/app.log", "web2/logs/APP.log", "db/other.log"]
        .map(|name| folder.write(&name.replace('/', "\\"), ""));
    let mut session = session();
    let tabs = open(&mut session, &paths.iter().collect::<Vec<_>>());
    assert_eq!(
        titles(&session),
        [r"app.log (web1\logs)", r"APP.log (web2\logs)", "other.log"]
    );
    session.close(tabs[0]);
    assert_eq!(titles(&session), ["APP.log", "other.log"]);
}

#[test]
fn a_second_tab_on_the_same_file_has_a_number() {
    let folder = Folder::new();
    let path = folder.write("a.log", "");
    let mut session = session();
    let tab = open(&mut session, &[&path])[0];
    some(must(session.another_tab(tab)));
    some(must(session.another_tab(tab)));
    assert_eq!(titles(&session), ["a.log", "a.log #2", "a.log #3"]);
}
