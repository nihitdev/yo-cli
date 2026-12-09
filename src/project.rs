use std::{collections::BTreeSet, fs, io, path::Path};

use serde::Serialize;

use crate::{fetch, git, ui::Ui};

#[derive(Debug, Clone, Serialize)]
pub struct ProjectReport {
    pub yoo_version: String,
    pub project: ProjectDetails,
    pub source: SourceSummary,
    pub git: Option<GitProjectSummary>,
    pub files: ProjectFiles,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectDetails {
    pub name: String,
    pub language: String,
    pub package_manager: Option<String>,
    pub manifest: Option<String>,
    pub version: Option<String>,
    pub edition: Option<String>,
    pub license: Option<String>,
    pub directory: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SourceSummary {
    pub files: usize,
    pub lines: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct GitProjectSummary {
    pub branch: String,
    pub changed_files: usize,
    pub diagnostics: git::GitDiagnostics,
    pub commits: Option<usize>,
    pub latest_tag: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectFiles {
    pub readme: bool,
    pub license: bool,
    pub changelog: bool,
    pub gitignore: bool,
    pub ci: bool,
}

pub fn collect(directory: &Path) -> Result<ProjectReport, crate::process::CommandError> {
    collect_detected(directory, fetch::detect_project(directory))
}

fn collect_detected(
    directory: &Path,
    detected: fetch::ProjectInfo,
) -> Result<ProjectReport, crate::process::CommandError> {
    let manifest_contents = detected
        .manifest
        .as_deref()
        .and_then(|manifest| fs::read_to_string(directory.join(manifest)).ok());

    let edition = if detected.kind == "Rust" {
        manifest_contents
            .as_deref()
            .and_then(|contents| fetch::find_toml_string(contents, "edition"))
    } else {
        None
    };

    let license = if detected.kind == "Rust" {
        manifest_contents
            .as_deref()
            .and_then(|contents| fetch::find_toml_string(contents, "license"))
            .or_else(|| find_license_file(directory))
    } else {
        find_license_file(directory)
    };

    let git = if let Some(info) = git::inspect(directory)? {
        let commits = git::commit_count(directory)?;
        let latest_tag = if commits.is_some() {
            git::latest_tag(directory)?
        } else {
            None
        };
        Some(GitProjectSummary {
            branch: info.branch,
            changed_files: info.changed_files,
            diagnostics: info.diagnostics,
            commits,
            latest_tag,
        })
    } else {
        None
    };

    Ok(ProjectReport {
        yoo_version: env!("CARGO_PKG_VERSION").to_owned(),
        project: ProjectDetails {
            name: detected.name,
            language: detected.kind.clone(),
            package_manager: package_manager(directory, &detected.kind),
            manifest: detected.manifest,
            version: detected.version,
            edition,
            license,
            directory: detected.directory,
        },
        source: count_source(directory),
        git,
        files: ProjectFiles {
            readme: any_file_exists(directory, &["README.md", "README", "readme.md"]),
            license: any_file_exists(
                directory,
                &["LICENSE", "LICENSE.md", "LICENCE", "LICENCE.md"],
            ),
            changelog: any_file_exists(directory, &["CHANGELOG.md", "CHANGELOG", "HISTORY.md"]),
            gitignore: directory.join(".gitignore").is_file(),
            ci: has_ci_workflow(directory),
        },
    })
}

#[derive(Debug, Serialize)]
pub struct WorkspaceReport {
    pub schema_version: u8,
    pub yoo_version: String,
    pub root: String,
    pub projects: Vec<ProjectReport>,
    pub errors: Vec<String>,
}

/// Find manifests without following symlinks or entering ignored/build directories.
pub fn discover(directory: &Path) -> (Vec<fetch::ProjectInfo>, Vec<String>) {
    let mut directories = BTreeSet::from([directory.to_path_buf()]);
    let mut errors = Vec::new();
    let walker = ignore::WalkBuilder::new(directory)
        .hidden(false)
        .require_git(false)
        .follow_links(false)
        .filter_entry(|entry| {
            entry.depth() == 0
                || !entry
                    .file_type()
                    .is_some_and(|kind| kind.is_dir() && should_skip_directory(entry.path()))
        })
        .build();
    for entry in walker {
        match entry {
            Ok(entry)
                if entry.file_type().is_some_and(|kind| kind.is_file())
                    && fetch::is_project_manifest(entry.path()) =>
            {
                if let Some(parent) = entry.path().parent() {
                    directories.insert(parent.to_owned());
                }
            }
            Err(error) => errors.push(error.to_string()),
            _ => {}
        }
    }
    let projects = directories
        .into_iter()
        .flat_map(|dir| fetch::detect_projects(&dir))
        .collect();
    (projects, errors)
}

pub fn collect_workspace(directory: &Path) -> WorkspaceReport {
    let (detected, mut errors) = discover(directory);
    let mut projects = Vec::new();
    for info in detected {
        let path = std::path::PathBuf::from(&info.directory);
        match collect_detected(&path, info) {
            Ok(report) => projects.push(report),
            Err(error) => errors.push(format!("{}: {error}", path.display())),
        }
    }
    WorkspaceReport {
        schema_version: 1,
        yoo_version: env!("CARGO_PKG_VERSION").into(),
        root: directory.display().to_string(),
        projects,
        errors,
    }
}

pub fn to_json(report: &ProjectReport) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(report)
}

pub fn print(report: &ProjectReport, ui: &Ui) -> io::Result<()> {
    ui.heading("yoo project — project overview")?;
    ui.blank_line()?;

    ui.divider()?;
    ui.info("📦", "Name:", &report.project.name)?;
    ui.info("🔧", "Language:", &report.project.language)?;

    if let Some(package_manager) = report.project.package_manager.as_deref() {
        ui.info("📦", "Package manager:", package_manager)?;
    }

    if let Some(manifest) = report.project.manifest.as_deref() {
        ui.info("📄", "Manifest:", manifest)?;
    }

    if let Some(version) = report.project.version.as_deref() {
        ui.info("🏷", "Version:", version)?;
    }

    if let Some(edition) = report.project.edition.as_deref() {
        ui.info("🦀", "Edition:", edition)?;
    }

    if let Some(license) = report.project.license.as_deref() {
        ui.info("⚖", "License:", license)?;
    }

    ui.divider()?;
    ui.info("📁", "Source files:", &format_number(report.source.files))?;
    ui.info("📏", "Source lines:", &format_number(report.source.lines))?;

    ui.divider()?;

    if let Some(git) = report.git.as_ref() {
        ui.info("🌿", "Git branch:", &git.branch)?;
        ui.info(
            "✏️",
            "Working tree:",
            &git::change_status(git.changed_files),
        )?;
        let diagnostics = git.diagnostics.summary();
        if !diagnostics.is_empty() {
            ui.info("!", "Git diagnostics:", &diagnostics)?;
        }

        if let Some(commits) = git.commits {
            ui.info("📜", "Commits:", &format_number(commits))?;
        }

        if let Some(tag) = git.latest_tag.as_deref() {
            ui.info("🏷", "Latest tag:", tag)?;
        }
    } else {
        ui.info("🌿", "Git:", "not a repository")?;
    }

    ui.divider()?;
    print_check(ui, "README", report.files.readme)?;
    print_check(ui, "LICENSE", report.files.license)?;
    print_check(ui, "CHANGELOG", report.files.changelog)?;
    print_check(ui, ".gitignore", report.files.gitignore)?;
    print_check(ui, "GitHub Actions CI", report.files.ci)?;

    ui.divider()?;
    ui.info(
        "⚡",
        "yoo:",
        &format!(
            "v{} · try `yoo project --json` for automation",
            report.yoo_version
        ),
    )?;

    Ok(())
}

fn print_check(ui: &Ui, label: &str, present: bool) -> io::Result<()> {
    let (icon, status) = if present {
        ("✓", "found")
    } else {
        ("○", "not found")
    };

    ui.info(icon, label, status)
}

fn package_manager(directory: &Path, language: &str) -> Option<String> {
    match language {
        "Rust" => Some("Cargo".to_owned()),
        "Node.js" => {
            if directory.join("pnpm-lock.yaml").is_file() {
                Some("pnpm".to_owned())
            } else if directory.join("yarn.lock").is_file() {
                Some("Yarn".to_owned())
            } else if directory.join("bun.lockb").is_file() || directory.join("bun.lock").is_file()
            {
                Some("Bun".to_owned())
            } else {
                Some("npm".to_owned())
            }
        }
        "Python" => {
            if directory.join("uv.lock").is_file() {
                Some("uv".to_owned())
            } else if directory.join("poetry.lock").is_file() {
                Some("Poetry".to_owned())
            } else if directory.join("Pipfile").is_file() {
                Some("Pipenv".to_owned())
            } else {
                Some("pip".to_owned())
            }
        }
        "Go" => Some("Go modules".to_owned()),
        "Java" => {
            if directory.join("pom.xml").is_file() {
                Some("Maven".to_owned())
            } else {
                Some("Gradle".to_owned())
            }
        }
        ".NET" => Some(".NET SDK".to_owned()),
        "Zig" => Some("Zig".to_owned()),
        "Ruby" => Some("Bundler".to_owned()),
        "PHP" => Some("Composer".to_owned()),
        "Swift" => Some("Swift Package Manager".to_owned()),
        "Dart" => Some("pub".to_owned()),
        "Elixir" => Some("Mix".to_owned()),
        "C/C++" => Some("CMake".to_owned()),
        _ => None,
    }
}

const SOURCE_EXTENSIONS: &[&str] = &[
    "rs", "js", "cjs", "mjs", "jsx", "ts", "tsx", "py", "go", "java", "kt", "kts", "cs", "fs",
    "vb", "c", "cpp", "h", "hpp", "cc", "cxx", "hxx", "zig", "rb", "php", "swift", "dart", "ex",
    "exs",
];

fn count_source(directory: &Path) -> SourceSummary {
    use std::io::{BufRead, Read};
    let mut summary = SourceSummary { files: 0, lines: 0 };
    // The ignore crate handles nested rules, negation, parent rules, global Git
    // excludes, and .git/info/exclude without starting a process per directory.
    let walker = ignore::WalkBuilder::new(directory)
        .hidden(false)
        .require_git(false)
        .follow_links(false)
        .filter_entry(|entry| {
            entry.depth() == 0
                || !entry
                    .file_type()
                    .is_some_and(|kind| kind.is_dir() && should_skip_directory(entry.path()))
        })
        .build();
    for entry in walker.filter_map(Result::ok) {
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        let path = entry.path();
        if !path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| {
                SOURCE_EXTENSIONS
                    .iter()
                    .any(|extension| value.eq_ignore_ascii_case(extension))
            })
        {
            continue;
        }
        let Ok(file) = fs::File::open(path) else {
            continue;
        };
        // Stream through fixed-size buffers, even for a very large single line.
        let Ok(metadata) = file.metadata() else {
            continue;
        };
        let mut reader = io::BufReader::new(file.take(metadata.len()));
        let mut lines = 0;
        let mut last = None;
        let readable = loop {
            match reader.fill_buf() {
                Ok([]) => break true,
                Ok(bytes) => {
                    lines += bytes.iter().filter(|&&byte| byte == b'\n').count();
                    last = bytes.last().copied();
                    let length = bytes.len();
                    reader.consume(length);
                }
                Err(_) => break false,
            }
        };
        if readable {
            summary.files += 1;
            summary.lines += lines + usize::from(last.is_some_and(|byte| byte != b'\n'));
        }
    }
    summary
}

fn should_skip_directory(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();

    matches!(
        name,
        ".git"
            | ".yoo"
            | "target"
            | "node_modules"
            | "dist"
            | "build"
            | ".next"
            | ".venv"
            | "venv"
            | "vendor"
            | "__pycache__"
            | ".zig-cache"
            | "zig-cache"
            | "zig-out"
            | ".build"
            | ".dart_tool"
            | "_build"
            | "deps"
    )
}

fn any_file_exists(directory: &Path, candidates: &[&str]) -> bool {
    find_named_file(directory, candidates).is_some()
}

fn has_ci_workflow(directory: &Path) -> bool {
    let workflows = directory.join(".github").join("workflows");

    fs::read_dir(workflows)
        .map(|entries| {
            entries.filter_map(Result::ok).any(|entry| {
                let path = entry.path();
                path.is_file()
                    && path
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| {
                            extension.eq_ignore_ascii_case("yaml")
                                || extension.eq_ignore_ascii_case("yml")
                        })
            })
        })
        .unwrap_or(false)
}

fn find_license_file(directory: &Path) -> Option<String> {
    find_named_file(
        directory,
        &["LICENSE", "LICENSE.md", "LICENCE", "LICENCE.md"],
    )
}

fn find_named_file(directory: &Path, candidates: &[&str]) -> Option<String> {
    fs::read_dir(directory)
        .ok()?
        .filter_map(Result::ok)
        .find_map(|entry| {
            let file_type = entry.file_type().ok()?;
            if !file_type.is_file() {
                return None;
            }

            let name = entry.file_name();
            let name = name.to_str()?;
            candidates
                .iter()
                .any(|candidate| name.eq_ignore_ascii_case(candidate))
                .then(|| name.to_owned())
        })
}

fn format_number(value: usize) -> String {
    let text = value.to_string();
    let mut formatted = String::with_capacity(text.len() + text.len() / 3);

    for (index, character) in text.chars().enumerate() {
        if index > 0 && (text.len() - index) % 3 == 0 {
            formatted.push(',');
        }

        formatted.push(character);
    }

    formatted
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        process,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temporary_directory() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after UNIX epoch")
            .as_nanos();

        let directory =
            std::env::temp_dir().join(format!("yoo-project-test-{}-{nonce}", process::id()));

        fs::create_dir_all(directory.join("src")).expect("test directory should be created");

        directory
    }

    #[test]
    fn collects_a_rust_project_overview() {
        let directory = temporary_directory();

        fs::write(
            directory.join("Cargo.toml"),
            r#"[package]
name = "demo"
version = "1.2.3"
edition = "2024"
license = "MIT"
"#,
        )
        .expect("manifest should be written");

        fs::write(directory.join("src").join("main.rs"), "fn main() {}\n")
            .expect("source file should be written");

        fs::write(directory.join("README.md"), "# Demo\n").expect("README should be written");
        fs::write(directory.join("LICENSE"), "MIT\n").expect("license should be written");

        let report = collect(&directory).expect("report should collect");

        assert_eq!(report.project.name, "demo");
        assert_eq!(report.project.language, "Rust");
        assert_eq!(report.project.package_manager.as_deref(), Some("Cargo"));
        assert_eq!(report.project.edition.as_deref(), Some("2024"));
        assert_eq!(report.project.license.as_deref(), Some("MIT"));
        assert_eq!(report.source.files, 1);
        assert!(report.files.readme);
        assert!(report.files.license);

        fs::remove_dir_all(directory).expect("test directory should be removed");
    }

    #[test]
    fn chooses_pnpm_when_its_lockfile_exists() {
        let directory = temporary_directory();

        fs::write(directory.join("pnpm-lock.yaml"), "lockfileVersion: '9.0'\n")
            .expect("lockfile should be written");

        assert_eq!(
            package_manager(&directory, "Node.js").as_deref(),
            Some("pnpm")
        );

        fs::remove_dir_all(directory).expect("test directory should be removed");
    }

    #[test]
    fn recognises_project_files_case_insensitively() {
        let directory = temporary_directory();

        fs::write(directory.join("ReadMe.MD"), "# Demo\n").expect("README should be written");
        fs::write(directory.join("license"), "MIT\n").expect("license should be written");

        let report = collect(&directory).expect("report should collect");

        assert!(report.files.readme);
        assert!(report.files.license);
        assert_eq!(report.project.license.as_deref(), Some("license"));

        fs::remove_dir_all(directory).expect("test directory should be removed");
    }

    #[test]
    fn only_yaml_files_count_as_github_actions_workflows() {
        let directory = temporary_directory();
        let workflows = directory.join(".github").join("workflows");
        fs::create_dir_all(&workflows).expect("workflow directory should be created");
        fs::write(workflows.join("README.md"), "Not a workflow\n")
            .expect("README should be written");

        assert!(!has_ci_workflow(&directory));

        fs::write(workflows.join("CI.YML"), "name: CI\n").expect("workflow should be written");
        assert!(has_ci_workflow(&directory));

        fs::remove_dir_all(directory).expect("test directory should be removed");
    }

    #[test]
    fn counts_mixed_languages_and_respects_nested_ignore_rules() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        fs::create_dir_all(root.join("src/nested")).unwrap();
        fs::create_dir_all(root.join("ignored")).unwrap();
        fs::create_dir_all(root.join("node_modules")).unwrap();
        fs::write(root.join(".gitignore"), "ignored/\n*.generated.ts\n").unwrap();
        fs::write(root.join("src/.gitignore"), "*.py\n!keep.py\n").unwrap();
        for name in [
            "src/main.rs",
            "src/app.tsx",
            "src/keep.py",
            "src/native.cpp",
        ] {
            fs::write(root.join(name), "first\nsecond").unwrap();
        }
        for name in [
            "ignored/file.rs",
            "node_modules/file.js",
            "src/file.generated.ts",
            "src/skip.py",
            "src/nested/skip.py",
        ] {
            fs::write(root.join(name), "ignored\n").unwrap();
        }
        let summary = count_source(root);
        assert_eq!(summary.files, 4);
        assert_eq!(summary.lines, 8);
        // Parent rules still apply when invoked below the repository root.
        assert_eq!(count_source(&root.join("src")).files, 4);
    }

    #[test]
    fn respects_git_info_exclude() {
        let directory = tempfile::tempdir().unwrap();
        let status = std::process::Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(directory.path())
            .status()
            .unwrap();
        assert!(status.success());
        fs::write(directory.path().join(".git/info/exclude"), "local.rs\n").unwrap();
        fs::write(directory.path().join("local.rs"), "ignored\n").unwrap();
        fs::write(directory.path().join("main.rs"), "included\n").unwrap();
        assert_eq!(count_source(directory.path()).files, 1);
    }

    #[test]
    fn formats_numbers_for_display() {
        assert_eq!(format_number(0), "0");
        assert_eq!(format_number(123), "123");
        assert_eq!(format_number(1_234_567), "1,234,567");
    }

    #[cfg(unix)]
    #[test]
    fn source_count_skips_symlinked_directories() {
        use std::os::unix::fs::symlink;

        let directory = temporary_directory();
        fs::write(directory.join("src").join("main.RS"), "fn main() {}\n")
            .expect("source file should be written");
        symlink(&directory, directory.join("src").join("loop"))
            .expect("test symlink should be created");

        let summary = count_source(&directory);

        assert_eq!(summary.files, 1);
        fs::remove_dir_all(directory).expect("test directory should be removed");
    }
}
