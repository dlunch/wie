use std::io::{Cursor, Write};

use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use wie_backend::extract_zip;

#[test]
fn keeps_complete_entry_with_mismatched_crc() {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .start_file("resource", SimpleFileOptions::default().compression_method(CompressionMethod::Stored))
        .unwrap();
    writer.write_all(b"abc").unwrap();
    let mut bytes = writer.finish().unwrap().into_inner();
    let start = ZipArchive::new(Cursor::new(&bytes)).unwrap().by_index(0).unwrap().data_start().unwrap();
    bytes[start as usize] = b'x';

    assert_eq!(extract_zip(&bytes).unwrap()["resource"], b"xbc");
}
