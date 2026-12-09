use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{git, ui::Ui};

#[derive(Debug, Clone, Serialize)]
pub struct FetchReport {
    pub yoo_version: String,
    pub environment: EnvironmentInfo,
    pub project: ProjectInfo,
    pub git: Option<GitSummary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EnvironmentInfo {
    pub os: String,
    pub architecture: String,
    pub shell: String,
    pub terminal: String,
    pub editor: String,
    pub rustc: Option<String>,
    pub cargo: Option<String>,
    pub git: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectInfo {
    pub name: String,
    pub kind: String,
    pub manifest: Option<String>,
    pub version: Option<String>,
    pub directory: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GitSummary {
    pub branch: String,
    pub changed_files: usize,
    pub diagnostics: git::GitDiagnostics,
}

pub fn collect(directory: &Path) -> Result<FetchReport, crate::process::CommandError> {
    Ok(FetchReport {
        yoo_version: env!("CARGO_PKG_VERSION").to_owned(),
        environment: collect_environment(),
        project: detect_project(directory),
        git: git::inspect(directory)?.map(|info| GitSummary {
            branch: info.branch,
            changed_files: info.changed_files,
            diagnostics: info.diagnostics,
        }),
    })
}

pub fn collect_environment() -> EnvironmentInfo {
    EnvironmentInfo {
        os: display_os(),
        architecture: env::consts::ARCH.to_owned(),
        shell: detect_shell(),
        terminal: detect_terminal(),
        editor: detect_editor(),
        rustc: command_version("rustc", &["--version"]),
        cargo: command_version("cargo", &["--version"]),
        git: command_version("git", &["--version"]),
    }
}

pub fn to_json(report: &FetchReport) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(report)
}

pub fn print(report: &FetchReport, ui: &Ui) -> io::Result<()> {
    ui.heading("yoo fetch — developer environment")?;
    ui.blank_line()?;

    ui.divider()?;
    ui.info(
        "🖥",
        "OS:",
        &format!(
            "{} ({})",
            report.environment.os, report.environment.architecture
        ),
    )?;
    ui.info("🐚", "Shell:", &report.environment.shell)?;
    ui.info("⌨", "Terminal:", &report.environment.terminal)?;
    ui.info("📝", "Editor:", &report.environment.editor)?;

    ui.divider()?;
    print_tool(ui, "🦀", "Rust:", report.environment.rustc.as_deref())?;
    print_tool(ui, "📦", "Cargo:", report.environment.cargo.as_deref())?;
    print_tool(ui, "🌿", "Git:", report.environment.git.as_deref())?;

    ui.divider()?;
    ui.info("📁", "Project:", &report.project.name)?;
    ui.info("🔧", "Project type:", &report.project.kind)?;

    if let Some(manifest) = report.project.manifest.as_deref() {
        ui.info("📄", "Manifest:", manifest)?;
    }

    if let Some(version) = report.project.version.as_deref() {
        ui.info("🏷", "Project version:", version)?;
    }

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
    } else {
        ui.info("🌿", "Git:", "not a repository")?;
    }

    ui.divider()?;
    ui.info(
        "⚡",
        "yoo:",
        &format!(
            "v{} · try `yoo project` for a deeper project overview",
            report.yoo_version
        ),
    )?;
    Ok(())
}

fn print_tool(ui: &Ui, icon: &str, label: &str, version: Option<&str>) -> io::Result<()> {
    ui.info(icon, label, version.unwrap_or("not found in PATH"))
}

fn command_version(program: &str, arguments: &[&str]) -> Option<String> {
    git::run_command(program, arguments).ok()
}

fn display_os() -> String {
    match env::consts::OS {
        "windows" => "Windows".to_owned(),
        "macos" => "macOS".to_owned(),
        "linux" => "Linux".to_owned(),
        other => other.to_owned(),
    }
}

fn detect_shell() -> String {
    if cfg!(target_os = "windows") {
        if env::var_os("PSModulePath").is_some() {
            return "PowerShell".to_owned();
        }

        if let Some(shell) = env::var_os("ComSpec") {
            return executable_name(Path::new(&shell))
                .unwrap_or_else(|| "Command Prompt".to_owned());
        }
    }

    env::var_os("SHELL")
        .as_deref()
        .and_then(|shell| executable_name(Path::new(shell)))
        .unwrap_or_else(|| "not detected".to_owned())
}

fn detect_terminal() -> String {
    if env::var_os("WT_SESSION").is_some() {
        return "Windows Terminal".to_owned();
    }

    if let Some(program) = env::var_os("TERM_PROGRAM") {
        let value = program.to_string_lossy().trim().to_owned();
        if !value.is_empty() {
            return value;
        }
    }

    if env::var_os("VSCODE_GIT_IPC_HANDLE").is_some()
        || env::var_os("VSCODE_IPC_HOOK_CLI").is_some()
    {
        return "VS Code integrated terminal".to_owned();
    }

    env::var_os("TERM")
        .map(|term| term.to_string_lossy().trim().to_owned())
        .filter(|term| !term.is_empty() && term != "dumb")
        .unwrap_or_else(|| "not detected".to_owned())
}

fn detect_editor() -> String {
    if env::var_os("VSCODE_GIT_IPC_HANDLE").is_some()
        || env::var_os("VSCODE_IPC_HOOK_CLI").is_some()
    {
        return "Visual Studio Code".to_owned();
    }

    env::var_os("VISUAL")
        .or_else(|| env::var_os("EDITOR"))
        .as_deref()
        .and_then(|editor| executable_name(Path::new(editor)))
        .unwrap_or_else(|| "not detected".to_owned())
}

fn executable_name(path: &Path) -> Option<String> {
    path.file_stem()
        .or_else(|| path.file_name())
        .and_then(|name| name.to_str())
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
}

pub fn detect_project(directory: &Path) -> ProjectInfo {
    detect_projects(directory)
        .into_iter()
        .next()
        .unwrap_or_else(|| ProjectInfo {
            name: directory_name(directory),
            kind: "Generic directory".into(),
            manifest: None,
            version: None,
            directory: directory.display().to_string(),
        })
}

/// All languages in a directory, retaining the established primary precedence.
pub fn detect_projects(directory: &Path) -> Vec<ProjectInfo> {
    let mut projects = Vec::new();
    let name = directory_name(directory);
    if let Some(contents) = read_file(directory.join("Cargo.toml")) {
        projects.push(ProjectInfo {
            name: find_toml_string(&contents, "name").unwrap_or_else(|| name.clone()),
            kind: "Rust".into(),
            manifest: Some("Cargo.toml".into()),
            version: find_toml_string(&contents, "version"),
            directory: directory.display().to_string(),
        });
    }
    if let Some(contents) = read_file(directory.join("package.json")) {
        let package: serde_json::Value = serde_json::from_str(&contents).unwrap_or_default();
        projects.push(ProjectInfo {
            name: package
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(&name)
                .to_owned(),
            kind: "Node.js".into(),
            manifest: Some("package.json".into()),
            version: package
                .get("version")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            directory: directory.display().to_string(),
        });
    }
    for (manifest, kind) in [
        ("pyproject.toml", "Python"),
        ("go.mod", "Go"),
        ("pom.xml", "Java"),
        ("build.gradle.kts", "Java"),
        ("build.gradle", "Java"),
    ] {
        add_marker(&mut projects, directory, &name, kind, manifest);
    }
    if let Some(file) = first_project_file(directory, is_dotnet_manifest) {
        if let Some(file) = file.file_name().and_then(|s| s.to_str()) {
            add_marker(&mut projects, directory, &name, ".NET", file);
        }
    }
    for (manifest, kind) in [
        ("build.zig", "Zig"),
        ("build.zig.zon", "Zig"),
        ("Gemfile", "Ruby"),
        ("composer.json", "PHP"),
        ("Package.swift", "Swift"),
        ("pubspec.yaml", "Dart"),
        ("mix.exs", "Elixir"),
        ("CMakeLists.txt", "C/C++"),
        ("requirements.txt", "Python"),
        ("Pipfile", "Python"),
        ("setup.py", "Python"),
        ("setup.cfg", "Python"),
    ] {
        add_marker(&mut projects, directory, &name, kind, manifest);
    }
    projects
}

fn add_marker(
    projects: &mut Vec<ProjectInfo>,
    directory: &Path,
    name: &str,
    kind: &str,
    manifest: &str,
) {
    if directory.join(manifest).is_file() && !projects.iter().any(|p| p.kind == kind) {
        projects.push(project_from_marker(
            directory,
            name.to_owned(),
            kind,
            manifest,
        ));
    }
}

fn is_dotnet_manifest(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("sln") || s.eq_ignore_ascii_case("csproj"))
}

pub fn is_project_manifest(path: &Path) -> bool {
    is_dotnet_manifest(path)
        || path.file_name().and_then(|s| s.to_str()).is_some_and(|s| {
            matches!(
                s,
                "Cargo.toml"
                    | "package.json"
                    | "pyproject.toml"
                    | "go.mod"
                    | "pom.xml"
                    | "build.gradle"
                    | "build.gradle.kts"
                    | "build.zig"
                    | "build.zig.zon"
                    | "Gemfile"
                    | "composer.json"
                    | "Package.swift"
                    | "pubspec.yaml"
                    | "mix.exs"
                    | "CMakeLists.txt"
                    | "requirements.txt"
                    | "Pipfile"
                    | "setup.py"
                    | "setup.cfg"
            )
        })
}

fn project_from_marker(directory: &Path, name: String, kind: &str, manifest: &str) -> ProjectInfo {
    ProjectInfo {
        name,
        kind: kind.to_owned(),
        manifest: Some(manifest.to_owned()),
        version: None,
        directory: directory.display().to_string(),
    }
}

fn first_project_file(directory: &Path, predicate: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let entries = fs::read_dir(directory).ok()?;

    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && predicate(path))
        .min()
}

fn directory_name(directory: &Path) -> String {
    directory
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("current directory")
        .to_owned()
}

fn read_file(path: PathBuf) -> Option<String> {
    fs::read_to_string(path).ok()
}

pub fn find_toml_string(contents: &str, key: &str) -> Option<String> {
    let manifest: toml::Value = toml::from_str(contents).ok()?;
    manifest
        .get("package")?
        .get(key)?
        .as_str()
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_package_toml_strings() {
        let manifest = r#"
[workspace.package]
name = "wrong"

[package] # valid table comment
name = 'yoo'
version = "0.6.1" # inline comment
"#;

        assert_eq!(find_toml_string(manifest, "name").as_deref(), Some("yoo"));
        assert_eq!(
            find_toml_string(manifest, "version").as_deref(),
            Some("0.6.1")
        );
    }

    #[test]
    fn toml_metadata_handles_quoted_keys_multiline_strings_and_invalid_input() {
        let manifest = "[package] # comment\n\"name\" = \"\"\"demo\"\"\"\nversion = '1.2.3'\n";
        assert_eq!(find_toml_string(manifest, "name").as_deref(), Some("demo"));
        assert_eq!(
            find_toml_string(manifest, "version").as_deref(),
            Some("1.2.3")
        );
        assert_eq!(find_toml_string("[package]\nname = broken", "name"), None);
        assert_eq!(
            find_toml_string("[package]\nversion.workspace = true", "version"),
            None
        );
    }

    #[test]
    fn detection_requires_files_and_preserves_manifest_precedence() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("build.zig")).unwrap();
        fs::create_dir(dir.path().join("fake.csproj")).unwrap();
        assert_eq!(detect_project(dir.path()).kind, "Generic directory");
        fs::write(dir.path().join("build.zig.zon"), "").unwrap();
        assert_eq!(detect_project(dir.path()).kind, "Zig");
        fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = 'primary'\n",
        )
        .unwrap();
        assert_eq!(detect_project(dir.path()).kind, "Rust");
    }

    #[test]
    fn collect_never_panics_for_a_temp_directory() {
        let report = collect(&std::env::temp_dir()).expect("report should collect");
        assert!(!report.environment.os.is_empty());
        assert!(!report.project.name.is_empty());
    }

    #[test]
    fn detects_dotnet_project_extensions_case_insensitively() {
        let directory =
            std::env::temp_dir().join(format!("yoo-fetch-dotnet-{}", std::process::id()));
        fs::create_dir_all(&directory).expect("test directory should be created");
        fs::write(directory.join("Demo.CSPROJ"), "<Project />\n")
            .expect("project file should be written");

        let project = detect_project(&directory);

        assert_eq!(project.kind, ".NET");
        assert_eq!(project.manifest.as_deref(), Some("Demo.CSPROJ"));

        fs::remove_dir_all(directory).expect("test directory should be removed");
    }
}
