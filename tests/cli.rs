use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn yoo(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_yoo"))
        .args(arguments)
        .current_dir(directory)
        .output()
        .expect("yoo should run")
}

fn temporary_directory(name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after UNIX epoch")
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "yoo-cli-test-{name}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&directory).expect("test directory should be created");
    directory
}

#[test]
fn version_command_and_flag_report_the_package_version() {
    for arguments in [["version"], ["--version"], ["-V"]] {
        let output = yoo(&std::env::temp_dir(), &arguments);

        assert!(output.status.success());
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            format!("yoo {}", env!("CARGO_PKG_VERSION"))
        );
    }
}

#[test]
fn readme_version_example_matches_the_package_version() {
    let readme = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md"))
        .expect("README should be readable");

    assert!(readme.contains(&format!("yoo {}", env!("CARGO_PKG_VERSION"))));
}

#[test]
fn invalid_arguments_exit_with_usage_error() {
    let output = yoo(&std::env::temp_dir(), &["project", "--unknown"]);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr.contains("unknown project option"));
    assert!(stderr.contains("USAGE:"));
}

#[test]
fn edit_reports_when_the_requested_editor_cannot_be_launched() {
    let output = yoo(
        &std::env::temp_dir(),
        &["edit", "--editor", "yoo-editor-that-does-not-exist"],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(1));
    assert!(stderr.contains("could not launch editor `yoo-editor-that-does-not-exist`"));
}

#[test]
fn completion_commands_generate_shell_scripts() {
    for (shell, marker) in [
        ("bash", "complete -F _yoo yoo"),
        ("zsh", "#compdef yoo"),
        ("fish", "complete -c yoo"),
        ("powershell", "Register-ArgumentCompleter"),
    ] {
        let output = yoo(&std::env::temp_dir(), &["completions", shell]);
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains(marker));
    }
}

#[test]
fn redirected_display_output_does_not_contain_ansi_codes() {
    let output = yoo(&std::env::temp_dir(), &["fetch", "--no-art"]);

    assert!(output.status.success());
    assert!(!output.stdout.windows(2).any(|bytes| bytes == b"\x1b["));
}

#[test]
fn project_json_reads_cargo_package_metadata() {
    let directory = temporary_directory("cargo");
    fs::create_dir_all(directory.join("src")).expect("source directory should be created");
    fs::write(
        directory.join("Cargo.toml"),
        r#"
[workspace.package]
name = "wrong-section"

[package]
name = 'lean-demo'
version = "7.2.0" # inline comments are allowed
edition = "2024"
license = "MIT"
"#,
    )
    .expect("manifest should be written");
    fs::write(directory.join("src/main.rs"), "fn main() {}\n").expect("source should be written");

    let output = yoo(&directory, &["project", "--json"]);
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("project output should be JSON");

    assert!(output.status.success());
    assert_eq!(report["project"]["name"], "lean-demo");
    assert_eq!(report["project"]["version"], "7.2.0");
    assert_eq!(report["project"]["edition"], "2024");
    assert_eq!(report["project"]["license"], "MIT");
    assert_eq!(report["source"]["files"], 1);

    fs::remove_dir_all(directory).expect("test directory should be removed");
}

#[test]
fn fetch_json_detects_python_without_parsing_extra_metadata() {
    let directory = temporary_directory("python");
    fs::write(
        directory.join("pyproject.toml"),
        r#"
[project]
name = "python-demo"
version = "4.3.2"
"#,
    )
    .expect("manifest should be written");

    let output = yoo(&directory, &["fetch", "--json"]);
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("fetch output should be JSON");

    assert!(output.status.success());
    assert!(
        report["project"]["name"]
            .as_str()
            .is_some_and(|name| name.starts_with("yoo-cli-test-python-"))
    );
    assert_eq!(report["project"]["kind"], "Python");
    assert!(report["project"]["version"].is_null());

    fs::remove_dir_all(directory).expect("test directory should be removed");
}

#[cfg(unix)]
fn fake_tool(directory: &Path, name: &str, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    let path = directory.join(name);
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn doctor_exit_status_distinguishes_failures_from_advisory_warnings() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\n",
    )
    .unwrap();
    let bin = root.path().join("bin");
    fs::create_dir(&bin).unwrap();
    for tool in ["rustc", "cargo", "rustfmt"] {
        fake_tool(&bin, tool, "echo 'tool 1.0'");
    }
    fake_tool(
        &bin,
        "git",
        "if [ \"$1\" = rev-parse ]; then echo 'fatal: not a git repository (or any of the parent directories): .git' >&2; exit 128; fi; echo 'git 1.0'",
    );
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_yoo"))
            .arg("doctor")
            .current_dir(root.path())
            .env("PATH", &bin)
            .env("HOME", root.path())
            .env("USERPROFILE", root.path())
            .env("XDG_CONFIG_HOME", root.path())
            .output()
            .unwrap()
    };
    let success = run();
    assert!(
        success.status.success(),
        "{}",
        String::from_utf8_lossy(&success.stderr)
    );
    assert!(String::from_utf8_lossy(&success.stdout).contains("0 failed"));
    fake_tool(&bin, "rustc", "echo 'compiler broken' >&2; exit 7");
    let failed = run();
    assert_eq!(failed.status.code(), Some(1));
    let report = String::from_utf8_lossy(&failed.stdout);
    assert!(report.contains("1 failed"));
    assert!(report.contains("compiler broken"));
    assert!(String::from_utf8_lossy(&failed.stderr).contains("doctor check(s) failed"));
}

#[cfg(unix)]
#[test]
fn git_failure_in_json_mode_is_an_error_not_a_clean_report() {
    let root = tempfile::tempdir().unwrap();
    fake_tool(root.path(), "git", "echo 'git is broken' >&2; exit 128");
    for command in ["project", "fetch", "status"] {
        let output = Command::new(env!("CARGO_BIN_EXE_yoo"))
            .args([command, "--json"])
            .env("PATH", root.path())
            .current_dir(root.path())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("git is broken"));
    }
}

#[cfg(unix)]
#[test]
fn git_status_timeout_is_reported_and_exits_nonzero() {
    let root = tempfile::tempdir().unwrap();
    let path_directories = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    let sleep = path_directories
        .into_iter()
        .map(|directory| directory.join("sleep"))
        .find(|path| path.is_file())
        .expect("sleep should be available on Unix");
    let sleep = sleep.to_string_lossy().replace('\'', "'\\''");
    fake_tool(
        root.path(),
        "git",
        &format!(
            "case \"$1\" in rev-parse) echo .git;; symbolic-ref) echo main;; status) '{sleep}' 30;; esac"
        ),
    );
    let start = std::time::Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_yoo"))
        .args(["project", "--json"])
        .env("PATH", root.path())
        .current_dir(root.path())
        .output()
        .unwrap();
    assert!(start.elapsed() < std::time::Duration::from_secs(10));
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("git status"));
    assert!(error.contains("timed out"));
}

#[test]
fn snapshot_comparison_selects_ids_and_rejects_missing_snapshots() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join(".yoo/snapshots");
    fs::create_dir_all(&directory).unwrap();
    for (id, lines, commit) in [(10, 5, "abc"), (20, 8, "def"), (30, 100, "ghi")] {
        let value = serde_json::json!({
            "timestamp": id, "working_directory": root.path().display().to_string(),
            "project_name": "demo", "project_type": "Rust", "project_version": null,
            "git_branch": "main", "git_changed_files": 0,
            "latest_commit_hash": commit, "latest_commit_message": "example",
            "source_file_count": 1, "source_line_count": lines,
            "tools": {"rustc": null, "cargo": null, "git": null}
        });
        fs::write(
            directory.join(format!("{id}.json")),
            serde_json::to_vec(&value).unwrap(),
        )
        .unwrap();
    }
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_yoo"))
            .args(args)
            .current_dir(root.path())
            .env("HOME", root.path())
            .env("USERPROFILE", root.path())
            .env("XDG_CONFIG_HOME", root.path())
            .output()
            .unwrap()
    };
    let selected = run(&["snapshot", "compare", "10", "20"]);
    assert!(
        selected.status.success(),
        "{}",
        String::from_utf8_lossy(&selected.stderr)
    );
    let output = String::from_utf8_lossy(&selected.stdout);
    assert!(output.contains("+3"));
    assert!(output.contains("abc → def"));
    assert!(!output.contains("ghi"));
    let missing = run(&["snapshot", "compare", "10", "999"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("cannot read snapshot 999"));
    let invalid = run(&["snapshot", "compare", "../10", "20"]);
    assert_eq!(invalid.status.code(), Some(2));
    let current = run(&["snapshot", "compare", "10", "--current"]);
    assert!(
        current.status.success(),
        "{}",
        String::from_utf8_lossy(&current.stderr)
    );
    let latest_current = run(&["snapshot", "compare", "--current"]);
    assert!(
        latest_current.status.success(),
        "{}",
        String::from_utf8_lossy(&latest_current.stderr)
    );
    assert!(String::from_utf8_lossy(&latest_current.stdout).contains("ghi"));
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 3);
}

#[cfg(unix)]
#[test]
fn node_doctor_does_not_require_rust() {
    let root = tempfile::tempdir().unwrap();
    let bin = root.path().join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(root.path().join("package.json"), "{}").unwrap();
    for tool in ["node", "npm"] {
        fake_tool(&bin, tool, "echo 'tool 1.0'");
    }
    fake_tool(
        &bin,
        "git",
        "if [ \"$1\" = rev-parse ]; then echo 'fatal: not a git repository (or any of the parent directories): .git' >&2; exit 128; fi; echo 'git 1.0'",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_yoo"))
        .arg("doctor")
        .current_dir(root.path())
        .env("PATH", &bin)
        .env("HOME", root.path())
        .env("USERPROFILE", root.path())
        .env("XDG_CONFIG_HOME", root.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = String::from_utf8_lossy(&output.stdout);
    assert!(report.contains("Node.js"));
    assert!(!report.contains("Rust compiler"));
}

#[test]
fn new_project_types_report_manifests_managers_and_source_counts() {
    for (manifest, language, manager, extension, generated) in [
        ("build.zig", "Zig", "Zig", "zig", ".zig-cache"),
        ("build.zig.zon", "Zig", "Zig", "zig", "zig-out"),
        ("Gemfile", "Ruby", "Bundler", "rb", "vendor"),
        ("composer.json", "PHP", "Composer", "php", "vendor"),
        (
            "Package.swift",
            "Swift",
            "Swift Package Manager",
            "swift",
            ".build",
        ),
        ("pubspec.yaml", "Dart", "pub", "dart", ".dart_tool"),
        ("mix.exs", "Elixir", "Mix", "ex", "_build"),
        ("CMakeLists.txt", "C/C++", "CMake", "cxx", "build"),
        ("requirements.txt", "Python", "pip", "py", ".venv"),
        ("Pipfile", "Python", "Pipenv", "py", ".venv"),
        ("setup.py", "Python", "pip", "py", ".venv"),
        ("setup.cfg", "Python", "pip", "py", ".venv"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(manifest), "").unwrap();
        fs::write(
            dir.path().join(format!("main.{extension}")),
            "first\nsecond\n",
        )
        .unwrap();
        fs::create_dir(dir.path().join(generated)).unwrap();
        fs::write(
            dir.path()
                .join(generated)
                .join(format!("generated.{extension}")),
            "ignored\n",
        )
        .unwrap();
        let output = yoo(dir.path(), &["project", "--json"]);
        assert!(
            output.status.success(),
            "{manifest}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["project"]["language"], language);
        assert_eq!(report["project"]["manifest"], manifest);
        assert_eq!(report["project"]["package_manager"], manager);
        assert_eq!(report["source"]["lines"], 2);
        let manifest_is_source =
            ["build.zig", "Package.swift", "mix.exs", "setup.py"].contains(&manifest);
        assert_eq!(
            report["source"]["files"],
            1 + usize::from(manifest_is_source)
        );
        let output = yoo(dir.path(), &["fetch", "--json"]);
        assert!(output.status.success());
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["project"]["kind"], language);
    }
}

#[test]
fn snapshots_ignore_themselves_without_changing_project_ignore_rules() {
    let root = tempfile::tempdir().unwrap();
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(root.path())
            .status()
            .unwrap()
            .success()
    );
    let project = root.path().join("nested");
    fs::create_dir(&project).unwrap();
    let existing = "# project rules\n*.log\n";
    fs::write(root.path().join(".gitignore"), existing).unwrap();
    for _ in 0..2 {
        let output = Command::new(env!("CARGO_BIN_EXE_yoo"))
            .args(["snapshot"])
            .env("XDG_CONFIG_HOME", root.path().join("config"))
            .env("HOME", root.path())
            .env("USERPROFILE", root.path())
            .current_dir(&project)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let status = Command::new("git")
        .args(["status", "--porcelain", "--untracked-files=all"])
        .current_dir(root.path())
        .output()
        .unwrap();
    assert!(status.status.success());
    assert_eq!(
        String::from_utf8(status.stdout).unwrap().trim(),
        "?? .gitignore"
    );
    assert_eq!(
        fs::read_to_string(root.path().join(".gitignore")).unwrap(),
        existing
    );
    let snapshots: Vec<_> = fs::read_dir(project.join(".yoo/snapshots"))
        .unwrap()
        .map(Result::unwrap)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .collect();
    assert_eq!(snapshots.len(), 2);
    for entry in snapshots {
        let snapshot: serde_json::Value =
            serde_json::from_slice(&fs::read(entry.path()).unwrap()).unwrap();
        assert_eq!(snapshot["git_changed_files"], 1);
    }
}

#[test]
fn directory_selection_and_workspace_discovery_are_consistent() {
    let root = tempfile::tempdir().unwrap();
    let nested = root.path().join("workspace with spaces");
    fs::create_dir_all(nested.join("web")).unwrap();
    fs::create_dir_all(nested.join("node_modules/hidden")).unwrap();
    fs::create_dir_all(nested.join("ignored")).unwrap();
    fs::write(
        nested.join("Cargo.toml"),
        "[package]\nname='demo'\nversion='0.1.0'\n",
    )
    .unwrap();
    fs::write(nested.join("package.json"), r#"{"name":"root-js"}"#).unwrap();
    fs::write(nested.join("web/package.json"), r#"{"name":"web"}"#).unwrap();
    fs::write(nested.join("node_modules/hidden/package.json"), "{}").unwrap();
    fs::write(nested.join("ignored/package.json"), "{}").unwrap();
    fs::write(nested.join(".ignore"), "ignored/\n").unwrap();
    for arguments in [
        vec!["-C", "workspace with spaces", "project", "--all", "--json"],
        vec![
            "project",
            "--all",
            "--directory=workspace with spaces",
            "--json",
        ],
    ] {
        let output = yoo(root.path(), &arguments);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["schema_version"], 1);
        let projects = report["projects"].as_array().unwrap();
        assert_eq!(projects.len(), 3);
        assert_eq!(projects[0]["project"]["language"], "Rust");
        assert_eq!(projects[1]["project"]["language"], "Node.js");
    }
    let output = yoo(
        root.path(),
        &[
            "-C",
            "workspace with spaces",
            "-C",
            "web",
            "project",
            "--json",
        ],
    );
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["project"]["name"], "web");
    for arguments in [
        vec!["-C"],
        vec!["doctor", "--directory="],
        vec!["doctor", "--unknown"],
    ] {
        assert_eq!(yoo(root.path(), &arguments).status.code(), Some(2));
    }
    assert_eq!(
        yoo(root.path(), &["-C", "missing", "project"])
            .status
            .code(),
        Some(1)
    );
}

#[cfg(unix)]
#[test]
fn runtime_requirements_and_snapshot_json_cover_multiple_languages() {
    let root = tempfile::tempdir().unwrap();
    let bin = root.path().join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(
        root.path().join("package.json"),
        r#"{"engines":{"node":">=24 <25"}}"#,
    )
    .unwrap();
    fs::write(
        root.path().join("pyproject.toml"),
        "[project]\nrequires-python='>=3.12,<4'\n",
    )
    .unwrap();
    fs::write(
        root.path().join("go.mod"),
        "module example.com/demo\ngo 1.24\n",
    )
    .unwrap();
    fake_tool(&bin, "node", "echo v22.0.0");
    fake_tool(&bin, "npm", "echo 11.0.0");
    fake_tool(&bin, "python3", "echo 'Python 3.14.0'");
    fake_tool(&bin, "go", "echo 'go version go1.25.0 linux/amd64'");
    fake_tool(
        &bin,
        "git",
        "if [ \"$1\" = --version ]; then echo 'git version 2.50.0'; else echo 'fatal: not a git repository (or any of the parent directories): .git' >&2; exit 128; fi",
    );
    let run = |arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_yoo"))
            .args(arguments)
            .current_dir(root.path())
            .env("PATH", &bin)
            .env("HOME", root.path())
            .env("USERPROFILE", root.path())
            .env("XDG_CONFIG_HOME", root.path())
            .output()
            .unwrap()
    };
    let output = run(&["doctor", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["summary"]["failed"], 1);
    assert!(report["checks"].as_array().unwrap().iter().any(|c| {
        c["status"] == "fail"
            && c["detail"]
                .as_str()
                .unwrap()
                .contains("package.json engines.node")
    }));
    fake_tool(&bin, "node", "echo v24.10.0");
    for arguments in [vec!["doctor", "--json"], vec!["doctor", "--all", "--json"]] {
        let output = run(&arguments);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap();
    }
    let output = run(&["snapshot", "--json"]);
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["action"], "save");
    assert_eq!(report["data"]["tools"]["node"], "v24.10.0");
    assert_eq!(report["data"]["tools"]["python"], "Python 3.14.0");
    assert!(report["data"]["tools"]["rustc"].is_null());
    fake_tool(&bin, "node", "echo v24.11.0");
    let output = run(&["snapshot", "compare", "--current", "--json"]);
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        report["data"]["comparison"]
            .to_string()
            .contains("v24.11.0")
    );
    let output = run(&["snapshot", "list", "--json"]);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["data"].as_array().unwrap().len(), 1);
    fs::write(root.path().join(".node-version"), "lts/*\n").unwrap();
    let output = run(&["doctor", "--json"]);
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["checks"].as_array().unwrap().iter().any(
        |c| c["status"] == "warn" && c["detail"].as_str().unwrap().contains("cannot evaluate")
    ));
}
