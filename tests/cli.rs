// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

use std::process::{Command, Output};

fn garmin(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_garmin"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn version_goes_to_stdout() {
    let out = garmin(&["--version"]);
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        concat!("garmin ", env!("CARGO_PKG_VERSION"))
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn help_says_the_tool_is_unofficial() {
    for flag in ["-h", "--help"] {
        let out = garmin(&[flag]);
        assert!(out.status.success());
        let help = String::from_utf8(out.stdout).unwrap();
        assert!(
            help.contains("not affiliated with Garmin"),
            "{flag}: {help}"
        );
    }
}

#[test]
fn invalid_usage_exits_2_and_keeps_stdout_empty() {
    for args in [&[][..], &["--nope"], &["nope"]] {
        let out = garmin(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
        assert!(!out.stderr.is_empty(), "{args:?}");
    }
}

#[test]
fn completion_scripts_name_the_commands() {
    for shell in ["bash", "zsh", "fish", "powershell", "elvish"] {
        let out = garmin(&["completion", shell]);
        assert!(out.status.success(), "{shell}");
        let script = String::from_utf8(out.stdout).unwrap();
        for word in ["garmin", "activities", "download", "doctor", "completion"] {
            assert!(script.contains(word), "{shell} lacks {word}");
        }
    }
    assert_eq!(garmin(&["completion", "cmd"]).status.code(), Some(2));
}

#[test]
fn completion_works_with_a_damaged_config() {
    let dir = std::env::temp_dir().join(format!("garmin-completion-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.json"), "{not json").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_garmin"))
        .args(["completion", "bash"])
        .env("GARMIN_CLI_CONFIG_DIR", &dir)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
