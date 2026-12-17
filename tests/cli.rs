use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

fn gonavo_in(language: &str, args: &[&str]) -> Output {
    static RUN: AtomicUsize = AtomicUsize::new(0);
    let appdata = std::env::temp_dir().join(format!(
        "gonavo-cli-{language}-{}-{}",
        std::process::id(),
        RUN.fetch_add(1, Ordering::Relaxed)
    ));
    let file = appdata.join("Gonavo").join("settings.ini");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, format!("language={language}\n")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_gonavo"))
        .args(args)
        .env("APPDATA", &appdata)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&appdata).unwrap();
    output
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn prints_version_and_usage_when_started_without_arguments() {
    for language in ["vi", "en"] {
        let output = gonavo_in(language, &[]);
        assert!(output.status.success());
        let text = String::from_utf8_lossy(&output.stdout);
        assert_eq!(
            text.lines().next(),
            Some(concat!("Gonavo ", env!("CARGO_PKG_VERSION")))
        );
        assert!(text.contains("gonavo query"));
    }
}

#[test]
fn rejects_paths_in_place_of_drive_letters() {
    let args = ["search", "D:\\Projects", "cargo"];
    let output = gonavo_in("vi", &args);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("ổ đĩa"));
    let output = gonavo_in("en", &args);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("drive"));
}

#[test]
fn help_lists_the_index_and_search_commands() {
    let output = Command::new(env!("CARGO_BIN_EXE_gonavo"))
        .arg("--help")
        .output()
        .unwrap();
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(help.contains("index D:"));
    assert!(help.contains("search D:"));
}

#[test]
fn help_exposes_service_install_and_regular_query() {
    let output = Command::new(env!("CARGO_BIN_EXE_gonavo"))
        .arg("--help")
        .output()
        .unwrap();
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(help.contains("gonavo install"));
    assert!(help.contains("gonavo uninstall"));
    assert!(help.contains("gonavo disable <"));
    assert!(help.contains("web-suggestions"));
    assert!(help.contains("dictionary"));
    assert!(help.contains("update-check"));
    assert!(help.contains("query ["));
    assert!(help.contains("launch [Alt+Space]"));
}

#[test]
fn enable_and_disable_change_only_the_named_network_features() {
    let appdata = std::env::temp_dir().join(format!("gonavo-cli-features-{}", std::process::id()));
    let file = appdata.join("Gonavo").join("settings.ini");
    let gonavo = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_gonavo"))
            .args(args)
            .env("APPDATA", &appdata)
            .output()
            .unwrap()
    };
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "hotkey=Ctrl+Space\nlanguage=ru\n").unwrap();

    assert!(
        gonavo(&["disable", "web-suggestions", "update-check"])
            .status
            .success()
    );
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains("hotkey=Ctrl+Space\n"));
    assert!(written.contains("language=ru\n"));
    assert!(written.contains("web_suggestions=0\n"));
    assert!(written.contains("update_check=0\n"));

    assert!(gonavo(&["enable", "update-check"]).status.success());
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains("web_suggestions=0\n"));
    assert!(written.contains("update_check=1\n"));

    let rejected = gonavo(&["disable", "update-check", "telemetry"]);
    assert_eq!(rejected.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("telemetry"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), written);
    assert_eq!(gonavo(&["disable"]).status.code(), Some(2));

    std::fs::remove_dir_all(&appdata).unwrap();
}

#[test]
fn rejects_blank_queries_before_contacting_the_service() {
    let output = Command::new(env!("CARGO_BIN_EXE_gonavo"))
        .args(["query", "  "])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn query_either_answers_or_names_the_missing_service() {
    for (language, service) in [("vi", "Dịch vụ Gonavo"), ("en", "Gonavo service")] {
        let output = gonavo_in(language, &["q", "cargo", "toml"]);
        match output.status.code() {
            Some(0 | 1) => {}
            Some(2) => assert!(stderr(&output).contains(service)),
            other => panic!("unexpected exit status {other:?}"),
        }
    }
}

#[test]
fn query_rejects_bad_options_before_contacting_the_service() {
    for args in [
        &["q", "-x"][..],
        &["q", "report", "-n", "0"],
        &["q", "--files", "--folders", "x"],
        &["q", "-n"],
        &["q", "in:", "a"],
        &["q", "--sort", "bogus"],
        &["q", "--min-size", "10XB"],
        &["q", "--max-depth", "0"],
        &["q", "--older-than", "notadate"],
        &["q", "--exact", "--folders"],
        &["q", "--min-size", "20MB", "--max-size", "5MB"],
        &["q", "in:", "hello", "--sort", "size"],
    ] {
        let output = gonavo_in("en", args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(!stderr(&output).trim().is_empty(), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
    assert!(stderr(&gonavo_in("en", &["q", "-x"])).contains("--"));
}

#[test]
fn query_help_lists_its_options() {
    let output = gonavo_in("en", &["query", "--help"]);
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    for option in [
        "--in",
        "--exclude",
        "--limit",
        "--files",
        "--folders",
        "--exact",
        "--no-nested",
        "--max-depth",
        "--min-size",
        "--max-size",
        "--older-than",
        "--newer-than",
        "--sort",
        "--reverse",
        "--json",
        "in:",
    ] {
        assert!(help.contains(option), "{option}");
    }
}

#[test]
fn query_rejects_invalid_in_scope_before_contacting_the_service() {
    let root = std::env::temp_dir().join(format!("gonavo-cli-in-bad-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("file.txt");
    std::fs::write(&file, "x").unwrap();
    let missing = root.join("does-not-exist");

    let file_str = file.to_string_lossy().into_owned();
    let missing_str = missing.to_string_lossy().into_owned();
    for args in [
        vec!["q", "--in"],
        vec!["q", "--in=", "x"],
        vec!["q", "--in", &file_str, "x"],
        vec!["q", "--in", &missing_str, "x"],
    ] {
        let output = gonavo_in("en", &args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(!stderr(&output).trim().is_empty(), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn query_content_with_in_scope_searches_only_the_given_folder() {
    let root = std::env::temp_dir().join(format!("gonavo-cli-in-content-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("sub")).unwrap();
    let target = root.join("sub").join("needle.rs");
    std::fs::write(&target, "const UNIQUE_SCOPED_TOKEN_9482: u32 = 1;").unwrap();

    let scope = root.to_string_lossy().into_owned();
    let exclude = root.join("sub").to_string_lossy().into_owned();
    let output = gonavo_in(
        "en",
        &[
            "q",
            "--in",
            &scope,
            "in:",
            "UNIQUE_SCOPED_TOKEN_9482",
            ".rs",
        ],
    );
    let excluded = gonavo_in(
        "en",
        &[
            "q",
            "--in",
            &scope,
            "--exclude",
            &exclude,
            "in:",
            "UNIQUE_SCOPED_TOKEN_9482",
            ".rs",
        ],
    );
    let _ = std::fs::remove_dir_all(&root);

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("needle.rs"), "stdout: {stdout}");
    assert_eq!(excluded.status.code(), Some(1));
}

#[test]
fn rejects_hotkeys_without_a_supported_modifier_before_opening_a_window() {
    let output = gonavo_in("vi", &["launch", "Space"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("Phím tắt"));
    let output = gonavo_in("en", &["launch", "Space"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("shortcut"));
}
