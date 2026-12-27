use logsy_io::PositionedReader;
use logsy_model::ByteOffset;

use crate::support::{TempDir, generated_fixture, open};

#[test]
fn reader_can_be_shared_between_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<PositionedReader>();
}

#[test]
fn concurrent_reads_from_one_reader_return_correct_bytes() {
    let dir = TempDir::new("concurrent");
    let (path, expected) = generated_fixture(&dir, 512 * 1024);
    let reader = open(&path);

    std::thread::scope(|scope| {
        for thread in 0..4_usize {
            let reader = &reader;
            let expected = &expected;
            scope.spawn(move || {
                let mut buf = vec![0_u8; 4093];
                for offset in (thread * 101..expected.len()).step_by(7919) {
                    let read = reader
                        .read_at(ByteOffset::new(offset as u64), &mut buf)
                        .unwrap();
                    let end = (offset + buf.len()).min(expected.len());
                    assert_eq!(&buf[..read], &expected[offset..end]);
                }
            });
        }
    });
}
