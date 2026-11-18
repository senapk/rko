use std::{fs, path::PathBuf};
use tko::file_io::read_utf8;

#[test]
fn utf8_reader_preserves_newlines_and_unicode_form() {
    let path: PathBuf = std::env::temp_dir().join(format!("tko-utf8-{}.txt", std::process::id()));
    fs::write(&path, "cafe\u{301}\r\nlinha sem final").unwrap();
    assert_eq!(read_utf8(&path).unwrap(), "cafe\u{301}\r\nlinha sem final");
    fs::remove_file(path).unwrap();
}

#[test]
fn utf8_reader_rejects_latin1_bytes() {
    let path: PathBuf = std::env::temp_dir().join(format!("tko-latin1-{}.txt", std::process::id()));
    fs::write(&path, *b"caf\xe9").unwrap();
    let error = read_utf8(&path).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    fs::remove_file(path).unwrap();
}
