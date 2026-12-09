//! Read-only, project-aware tool probes and declared runtime requirements.
use crate::{fetch, process};
use semver::{Version, VersionReq};
use std::{collections::BTreeSet, fs, path::Path, process::Command};

#[derive(Debug, Clone)]
pub struct Tool {
    pub key: &'static str,
    pub label: &'static str,
    pub program: &'static str,
    pub arguments: Vec<&'static str>,
    pub guidance: &'static str,
}

fn tool(
    key: &'static str,
    label: &'static str,
    program: &'static str,
    args: &[&'static str],
    guidance: &'static str,
) -> Tool {
    Tool {
        key,
        label,
        program,
        arguments: args.to_vec(),
        guidance,
    }
}

pub fn project_tools(directory: &Path) -> Vec<Tool> {
    let mut tools = Vec::new();
    for project in fetch::detect_projects(directory) {
        let mut detected = match project.kind.as_str() {
            "Rust" => vec![
                tool(
                    "rustc",
                    "Rust compiler",
                    "rustc",
                    &["--version"],
                    "Install or select Rust using rustup.",
                ),
                tool(
                    "cargo",
                    "Cargo",
                    "cargo",
                    &["--version"],
                    "Install Rust and Cargo using rustup.",
                ),
                tool(
                    "rustfmt",
                    "Rustfmt",
                    "rustfmt",
                    &["--version"],
                    "Run `rustup component add rustfmt` for the selected toolchain.",
                ),
                tool(
                    "clippy",
                    "Clippy",
                    "cargo",
                    &["clippy", "--version"],
                    "Run `rustup component add clippy` for the selected toolchain.",
                ),
            ],
            "Node.js" => {
                let manager = if directory.join("pnpm-lock.yaml").is_file() {
                    "pnpm"
                } else if directory.join("yarn.lock").is_file() {
                    "yarn"
                } else if directory.join("bun.lock").is_file()
                    || directory.join("bun.lockb").is_file()
                {
                    "bun"
                } else {
                    "npm"
                };
                vec![
                    tool(
                        "node",
                        "Node.js",
                        "node",
                        &["--version"],
                        "Install or select a matching Node.js version with your version manager.",
                    ),
                    tool(
                        manager,
                        "Package manager",
                        manager,
                        &["--version"],
                        "Install the package manager selected by this project's lockfile.",
                    ),
                ]
            }
            "Python" => vec![tool(
                "python",
                "Python",
                if cfg!(windows) { "python" } else { "python3" },
                &["--version"],
                "Install or select a matching Python version and activate the project's environment.",
            )],
            "Go" => vec![tool(
                "go",
                "Go",
                "go",
                &["version"],
                "Install a Go toolchain meeting the version declared in go.mod.",
            )],
            "Java" => vec![tool(
                "java",
                "Java",
                "java",
                &["--version"],
                "Install a JDK and add its bin directory to PATH.",
            )],
            ".NET" => vec![tool(
                "dotnet",
                ".NET SDK",
                "dotnet",
                &["--version"],
                "Install the project's .NET SDK.",
            )],
            "Zig" => vec![tool(
                "zig",
                "Zig compiler",
                "zig",
                &["version"],
                "Install Zig and add it to PATH.",
            )],
            "Ruby" => vec![
                tool(
                    "ruby",
                    "Ruby",
                    "ruby",
                    &["--version"],
                    "Install Ruby and add it to PATH.",
                ),
                tool(
                    "bundle",
                    "Bundler",
                    "bundle",
                    &["--version"],
                    "Install Bundler for the selected Ruby version.",
                ),
            ],
            "PHP" => vec![
                tool(
                    "php",
                    "PHP",
                    "php",
                    &["--version"],
                    "Install PHP and add it to PATH.",
                ),
                tool(
                    "composer",
                    "Composer",
                    "composer",
                    &["--version"],
                    "Install Composer for this project.",
                ),
            ],
            "Swift" => vec![tool(
                "swift",
                "Swift",
                "swift",
                &["--version"],
                "Install a Swift toolchain.",
            )],
            "Dart" => vec![tool(
                "dart",
                "Dart",
                "dart",
                &["--version"],
                "Install Dart or Flutter and add it to PATH.",
            )],
            "Elixir" => vec![
                tool(
                    "elixir",
                    "Elixir",
                    "elixir",
                    &["--version"],
                    "Install Elixir and Erlang.",
                ),
                tool(
                    "mix",
                    "Mix",
                    "mix",
                    &["--version"],
                    "Install Elixir's Mix build tool.",
                ),
            ],
            "C/C++" => vec![tool(
                "cmake",
                "CMake",
                "cmake",
                &["--version"],
                "Install CMake and the project's C/C++ compiler.",
            )],
            _ => Vec::new(),
        };
        tools.append(&mut detected);
    }
    for requirement in requirements(directory) {
        if !tools.iter().any(|t| t.key == requirement.tool) {
            if let Some(runtime) = runtime_tool(requirement.tool) {
                tools.push(runtime);
            }
        }
    }
    let mut keys = BTreeSet::new();
    tools.retain(|t| keys.insert(t.key));
    tools
}

pub fn runtime_tool(key: &str) -> Option<Tool> {
    Some(match key {
        "rustc" => tool(
            "rustc",
            "Rust compiler",
            "rustc",
            &["--version"],
            "Install or select a matching Rust toolchain using rustup.",
        ),
        "node" => tool(
            "node",
            "Node.js",
            "node",
            &["--version"],
            "Install or select a matching Node.js version with your version manager.",
        ),
        "python" => tool(
            "python",
            "Python",
            if cfg!(windows) { "python" } else { "python3" },
            &["--version"],
            "Install or select a matching Python version and activate the project's environment.",
        ),
        "go" => tool(
            "go",
            "Go",
            "go",
            &["version"],
            "Install a Go toolchain meeting go.mod's version.",
        ),
        _ => return None,
    })
}

pub fn git_tool() -> Tool {
    tool(
        "git",
        "Git",
        "git",
        &["--version"],
        "Install Git and add it to PATH.",
    )
}

pub fn probe(directory: &Path, tool: &Tool) -> Result<String, process::CommandError> {
    process::run(
        Command::new(tool.program)
            .args(&tool.arguments)
            .current_dir(directory),
        process::TIMEOUT,
    )
    .map(|output| output.trim().to_owned())
}

#[derive(Debug, Clone, Copy)]
pub enum RequirementKind {
    Minimum,
    Prefix,
    Range,
    Channel,
}

#[derive(Debug, Clone)]
pub struct Requirement {
    pub tool: &'static str,
    pub expression: String,
    pub source: String,
    pub kind: RequirementKind,
}

pub fn requirements(directory: &Path) -> Vec<Requirement> {
    let mut rules = Vec::new();
    let mut add = |tool, expression: String, source: String, kind| {
        rules.push(Requirement {
            tool,
            expression,
            source,
            kind,
        });
    };
    if let Ok(contents) = fs::read_to_string(directory.join("Cargo.toml")) {
        if let Ok(manifest) = toml::from_str::<toml::Value>(&contents) {
            let field = manifest.get("package").and_then(|v| v.get("rust-version"));
            let minimum = field.and_then(toml::Value::as_str).or_else(|| {
                manifest
                    .get("workspace")?
                    .get("package")?
                    .get("rust-version")?
                    .as_str()
            });
            if let Some(value) = minimum {
                add(
                    "rustc",
                    value.into(),
                    "Cargo.toml rust-version".into(),
                    RequirementKind::Minimum,
                );
            } else if field
                .and_then(|v| v.get("workspace"))
                .and_then(toml::Value::as_bool)
                == Some(true)
            {
                for parent in directory.ancestors().skip(1) {
                    let path = parent.join("Cargo.toml");
                    let Some(value) = fs::read_to_string(&path)
                        .ok()
                        .and_then(|s| toml::from_str::<toml::Value>(&s).ok())
                        .and_then(|v| {
                            v.get("workspace")?
                                .get("package")?
                                .get("rust-version")?
                                .as_str()
                                .map(str::to_owned)
                        })
                    else {
                        continue;
                    };
                    add(
                        "rustc",
                        value,
                        format!("{} workspace.package.rust-version", path.display()),
                        RequirementKind::Minimum,
                    );
                    break;
                }
            }
        }
    }
    if let Some(channel) = fs::read_to_string(directory.join("rust-toolchain.toml"))
        .ok()
        .and_then(|s| toml::from_str::<toml::Value>(&s).ok())
        .and_then(|v| {
            v.get("toolchain")?
                .get("channel")?
                .as_str()
                .map(str::to_owned)
        })
    {
        let kind = if channel.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            RequirementKind::Prefix
        } else {
            RequirementKind::Channel
        };
        add("rustc", channel, "rust-toolchain.toml channel".into(), kind);
    }
    for (file, key) in [
        (".node-version", "node"),
        (".nvmrc", "node"),
        (".python-version", "python"),
    ] {
        if let Ok(contents) = fs::read_to_string(directory.join(file)) {
            let value = contents
                .lines()
                .map(|s| s.split('#').next().unwrap_or_default().trim())
                .find(|s| !s.is_empty())
                .unwrap_or_default();
            add(key, value.into(), file.into(), RequirementKind::Prefix);
        }
    }
    if let Some(value) = fs::read_to_string(directory.join("package.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("engines")?.get("node")?.as_str().map(str::to_owned))
    {
        add(
            "node",
            value,
            "package.json engines.node".into(),
            RequirementKind::Range,
        );
    }
    if let Some(value) = fs::read_to_string(directory.join("pyproject.toml"))
        .ok()
        .and_then(|s| toml::from_str::<toml::Value>(&s).ok())
        .and_then(|v| {
            v.get("project")?
                .get("requires-python")?
                .as_str()
                .map(str::to_owned)
        })
    {
        add(
            "python",
            value,
            "pyproject.toml project.requires-python".into(),
            RequirementKind::Range,
        );
    }
    if let Ok(contents) = fs::read_to_string(directory.join("go.mod")) {
        if let Some(value) = contents.lines().find_map(|line| {
            let mut words = line.split_whitespace();
            (words.next() == Some("go"))
                .then(|| words.next().map(str::to_owned))
                .flatten()
        }) {
            add("go", value, "go.mod go".into(), RequirementKind::Minimum);
        }
    }
    rules
}

pub fn installed_version(output: &str) -> Option<Version> {
    output.split_whitespace().find_map(|word| {
        let word = word.trim_matches(['"', '\'', ',', ';']);
        let word = word
            .strip_prefix("go")
            .unwrap_or(word)
            .trim_start_matches('v');
        if !word.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            return None;
        }
        let mut version = word.to_owned();
        if !version.contains('-') && !version.contains('+') {
            match version.matches('.').count() {
                0 => version.push_str(".0.0"),
                1 => version.push_str(".0"),
                _ => {}
            }
        }
        Version::parse(&version).ok()
    })
}

impl Requirement {
    /// None means unsupported syntax, never a silently successful check.
    pub fn matches(&self, output: &str) -> Option<bool> {
        let installed = installed_version(output)?;
        match self.kind {
            RequirementKind::Minimum => {
                let minimum = installed_version(&self.expression)?;
                Some(Version::new(installed.major, installed.minor, installed.patch) >= minimum)
            }
            RequirementKind::Prefix => {
                let value = self.expression.trim().trim_start_matches('v');
                if value.is_empty() || !value.as_bytes().first()?.is_ascii_digit() {
                    return None;
                }
                VersionReq::parse(&format!("={value}"))
                    .ok()
                    .map(|r| r.matches(&installed))
            }
            RequirementKind::Channel => match self.expression.as_str() {
                "stable" => Some(installed.pre.is_empty()),
                "nightly" | "beta" => Some(installed.pre.as_str().starts_with(&self.expression)),
                _ => None,
            },
            RequirementKind::Range => range_matches(&self.expression, &installed),
        }
    }
}

fn range_matches(expression: &str, installed: &Version) -> Option<bool> {
    let mut alternatives = Vec::new();
    for branch in expression.split("||") {
        let branch = branch.trim();
        if branch.is_empty() {
            return None;
        }
        if let Some((lower, upper)) = branch.split_once(" - ") {
            let lower = installed_version(lower)?;
            let upper_version = installed_version(upper)?;
            let upper_parts = upper.trim().split('.').count();
            let upper_rule = match upper_parts {
                1 => format!("<{}", upper_version.major.checked_add(1)?),
                2 => format!(
                    "<{}.{}",
                    upper_version.major,
                    upper_version.minor.checked_add(1)?
                ),
                _ => format!("<={upper_version}"),
            };
            alternatives.push(VersionReq::parse(&format!(">={lower},{upper_rule}")).ok()?);
            continue;
        }
        let spaced = branch.replace(',', " ").replace("==", "=");
        let mut tokens = spaced.split_whitespace();
        let mut comparators = Vec::new();
        while let Some(token) = tokens.next() {
            let token = if matches!(token, ">" | ">=" | "<" | "<=" | "=" | "^" | "~") {
                format!("{token}{}", tokens.next()?)
            } else {
                token.to_owned()
            };
            let token = token.replace(['x', 'X'], "*");
            let token = token.trim_start_matches('v');
            let token = if token.as_bytes().first()?.is_ascii_digit() {
                format!("={token}")
            } else {
                token.into()
            };
            comparators.push(token);
        }
        if comparators.is_empty() {
            return None;
        }
        alternatives.push(VersionReq::parse(&comparators.join(",")).ok()?);
    }
    Some(alternatives.iter().any(|r| r.matches(installed)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requirements_read_workspace_inheritance_and_local_version_files() {
        let root = tempfile::tempdir().unwrap();
        let child = root.path().join("member");
        fs::create_dir(&child).unwrap();
        fs::write(
            root.path().join("Cargo.toml"),
            "[workspace.package]\nrust-version='1.85'\n",
        )
        .unwrap();
        fs::write(
            child.join("Cargo.toml"),
            "[package]\nname='member'\nrust-version.workspace=true\n",
        )
        .unwrap();
        fs::write(
            child.join("rust-toolchain.toml"),
            "[toolchain]\nchannel='1.98.0'\n",
        )
        .unwrap();
        fs::write(
            child.join(".node-version"),
            "# selected runtime\nv24.10.0 # pin\n",
        )
        .unwrap();
        fs::write(child.join(".python-version"), "3.14\n").unwrap();
        let rules = requirements(&child);
        assert_eq!(rules.len(), 4);
        assert_eq!(rules[0].expression, "1.85");
        assert!(rules[0].source.contains("workspace.package.rust-version"));
        assert_eq!(rules[1].matches("rustc 1.98.0 (abc)"), Some(true));
        assert_eq!(rules[1].matches("rustc 1.99.0 (abc)"), Some(false));
        assert_eq!(rules[2].matches("v24.10.0"), Some(true));
        assert_eq!(rules[3].matches("Python 3.14.2"), Some(true));
        let tools = project_tools(&child);
        assert_eq!(tools.iter().filter(|tool| tool.key == "rustc").count(), 1);
        assert!(tools.iter().any(|tool| tool.key == "node"));
        assert!(tools.iter().any(|tool| tool.key == "python"));
    }

    #[test]
    fn common_runtime_ranges_and_pins_are_checked_without_lexical_comparison() {
        for (rule, actual, expected) in [
            (">=18 <25", "v24.10.0", Some(true)),
            (">=18 <25", "v26.0.0", Some(false)),
            ("^18 || ^20 || >=22", "v20.11.0", Some(true)),
            ("24", "v25.0.0", Some(false)),
            ("24.2", "v24.3.0", Some(false)),
            ("24.x", "v24.9.0", Some(true)),
            ("18 - 20", "v20.19.0", Some(true)),
            ("18 - 20", "v21.0.0", Some(false)),
            (">= 3.10, < 4", "Python 3.14.0", Some(true)),
            ("lts/*", "v24.0.0", None),
            ("^24 || garbage", "v24.0.0", None),
            ("~=3.10", "Python 3.14.0", None),
        ] {
            assert_eq!(
                range_matches(rule, &installed_version(actual).unwrap()),
                expected,
                "{rule}: {actual}"
            );
        }
    }
    #[test]
    fn minimum_rust_versions_accept_newer_minor_versions_and_nightly() {
        let rule = Requirement {
            tool: "rustc",
            expression: "1.85".into(),
            source: "Cargo.toml".into(),
            kind: RequirementKind::Minimum,
        };
        assert_eq!(rule.matches("rustc 1.100.0 (abc)"), Some(true));
        assert_eq!(rule.matches("rustc 1.84.1 (abc)"), Some(false));
        assert_eq!(rule.matches("rustc 1.101.0-nightly (abc)"), Some(true));
    }
}
