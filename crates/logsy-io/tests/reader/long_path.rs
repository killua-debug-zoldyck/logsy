use logsy_model::ByteOffset;

use crate::support::{TempDir, open};

#[test]
fn reads_a_file_whose_path_exceeds_max_path() {
    let dir = TempDir::new("long-path");
    let mut nested = dir.path().to_path_buf();
    for index in 0..6 {
        nested.push(format!("{index}-{}", "d".repeat(60)));
    }
    std::fs::create_dir_all(&nested).unwrap();
    let path = nested.join("source.log");
    std::fs::write(&path, b"long path contents").unwrap();
    assert!(
        path.as_os_str().len() > 300,
        "path must exceed MAX_PATH (260)"
    );

    let reader = open(&path);
    let mut buf = [0_u8; 4];

    assert_eq!(reader.read_at(ByteOffset::new(5), &mut buf).unwrap(), 4);
    assert_eq!(&buf, b"path");
}
