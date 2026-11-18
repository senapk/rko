use std::io;
use tko::error::{ErrorKind, TkoError};

#[test]
fn typed_errors_keep_kind_and_exit_code() {
    let compile = TkoError::new(ErrorKind::Compilation, "compiler failed");
    assert_eq!(compile.code(), 2);
    assert_eq!(compile.to_string(), "compiler failed");
    let payload = compile.payload();
    assert_eq!(payload.kind, "compilation");
    assert_eq!(payload.code, 2);
    assert_eq!(
        serde_json::to_string(&payload).expect("error payload is serializable"),
        r#"{"kind":"compilation","message":"compiler failed","code":2}"#
    );

    let missing: TkoError = io::Error::new(io::ErrorKind::NotFound, "file missing").into();
    assert_eq!(missing.kind, ErrorKind::NotFound);
    assert_eq!(missing.code(), 1);
}
