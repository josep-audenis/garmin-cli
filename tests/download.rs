//! All values are invented.

// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

mod common;

use std::{fs, io::Write, path::PathBuf};

use common::{Garmin, reply, stderr, token};

/// A ZIP with these files, compressed as Garmin's are.
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, data) in files {
        writer.start_file(*name, options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn folder(garmin: &Garmin) -> PathBuf {
    let dir = garmin.state_dir.join("out");
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn download(garmin: &Garmin, args: &[&str]) -> std::process::Output {
    let dir = folder(garmin);
    let dir = dir.to_str().unwrap();
    garmin.run(&[&["activities", "download", "--dir", dir], args].concat())
}

#[test]
fn files_are_taken_out_of_the_zip() {
    let body = zip(&[("7_ACTIVITY.fit", b"invented fit")]);
    let garmin = Garmin::new("download", vec![token("a", 86400), reply(200, body)]);
    let out = download(&garmin, &["7"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let path = folder(&garmin).join("7_ACTIVITY.fit");
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("{}\n", path.display())
    );
    assert_eq!(fs::read(&path).unwrap(), b"invented fit");
    // Nothing else, such as a temporary file.
    assert_eq!(fs::read_dir(folder(&garmin)).unwrap().count(), 1);
    let request = garmin.request_lines().pop().unwrap();
    assert!(
        request.starts_with("GET /download-service/files/activity/7 "),
        "{request}"
    );
}

#[test]
fn existing_files_are_kept() {
    let body = zip(&[("7_ACTIVITY.fit", b"new")]);
    let garmin = Garmin::new("download-kept", vec![token("a", 86400), reply(200, body)]);
    fs::write(folder(&garmin).join("7_ACTIVITY.fit"), "mine").unwrap();
    let out = download(&garmin, &["7"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(out.stdout.is_empty());
    assert!(stderr(&out).contains("already exists"), "{}", stderr(&out));
    assert_eq!(
        fs::read_to_string(folder(&garmin).join("7_ACTIVITY.fit")).unwrap(),
        "mine"
    );

    // With --zip the name is known first, so no request is sent.
    let garmin = Garmin::new("download-kept-zip", vec![]);
    fs::write(folder(&garmin).join("7.zip"), "mine").unwrap();
    let out = download(&garmin, &["--zip", "7"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(garmin.count(), 0);
    assert_eq!(
        fs::read_to_string(folder(&garmin).join("7.zip")).unwrap(),
        "mine"
    );
}

#[test]
fn zip_saves_garmins_file_as_it_is() {
    let body = zip(&[("7_ACTIVITY.fit", b"invented fit")]);
    let replies = vec![token("a", 86400), reply(200, body.clone())];
    let garmin = Garmin::new("download-zip", replies);
    let out = download(&garmin, &["--zip", "7"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(fs::read(folder(&garmin).join("7.zip")).unwrap(), body);
}

#[test]
fn each_id_is_one_request() {
    let replies = vec![
        token("a", 86400),
        reply(200, zip(&[("1_ACTIVITY.fit", b"one")])),
        reply(200, zip(&[("folder/2_ACTIVITY.fit", b"two")])),
        reply(200, ""),
    ];
    let garmin = Garmin::new("download-many", replies);
    let out = download(&garmin, &["1", "2", "3"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        fs::read(folder(&garmin).join("1_ACTIVITY.fit")).unwrap(),
        b"one"
    );
    // Only the file name of an entry is used.
    assert_eq!(
        fs::read(folder(&garmin).join("2_ACTIVITY.fit")).unwrap(),
        b"two"
    );
    assert!(
        stderr(&out).contains("No file for activity 3."),
        "{}",
        stderr(&out)
    );
    assert_eq!(garmin.count(), 4);
}

#[test]
fn a_bad_zip_writes_nothing() {
    let unsafe_zip = zip(&[("../escaped.fit", b"x")]);
    let replies = vec![
        token("a", 86400),
        reply(200, unsafe_zip),
        reply(200, "not a zip"),
    ];
    let garmin = Garmin::new("download-bad", replies);

    let out = download(&garmin, &["7"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("unsafe file name"),
        "{}",
        stderr(&out)
    );
    assert!(!garmin.state_dir.join("escaped.fit").exists());

    let out = download(&garmin, &["8"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("activity 8"), "{}", stderr(&out));
    assert_eq!(fs::read_dir(folder(&garmin)).unwrap().count(), 0);
}
