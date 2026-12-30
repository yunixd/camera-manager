use camera_core::camera_name;

fn path(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cameras-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("cameras.json")
}

const MODEL: &str = "Canon EOS Kiss X4";

#[test]
fn keeps_the_model_name_for_the_first_body_and_numbers_the_next() {
    let path = path("numbers");
    assert_eq!(camera_name(&path, MODEL, "AAA").unwrap(), MODEL);
    assert_eq!(
        camera_name(&path, MODEL, "BBB").unwrap(),
        format!("{MODEL} (2)")
    );
    assert_eq!(camera_name(&path, MODEL, "AAA").unwrap(), MODEL);
    assert_eq!(
        camera_name(&path, MODEL, "BBB").unwrap(),
        format!("{MODEL} (2)")
    );
    assert_eq!(
        camera_name(&path, "Canon EOS 7D", "CCC").unwrap(),
        "Canon EOS 7D"
    );
}

#[test]
fn uses_the_model_when_there_is_no_serial_number() {
    let path = path("none");
    assert_eq!(camera_name(&path, MODEL, "").unwrap(), MODEL);
    assert!(!path.exists());
}

#[test]
fn does_not_quote_a_damaged_list_in_the_error() {
    let path = path("damaged");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, r#"["SECRET-SERIAL"]"#).unwrap();
    let error = camera_name(&path, MODEL, "AAA").unwrap_err().to_string();
    assert!(!error.contains("SECRET-SERIAL"), "{error}");
}
