use std::path::Path;

use serde::Serialize;

use crate::{config, fetch, git, toolchain};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    Warn,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub label: &'static str,
    pub status: Status,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub checks: Vec<Check>,
}

impl Report {
    /// Warnings are advisory; every failed check makes doctor unsuitable as a CI gate.
    pub fn result(&self) -> std::io::Result<()> {
        if self.fail_count() == 0 {
            Ok(())
        } else {
            Err(std::io::Error::other(format!(
                "{} doctor check(s) failed",
                self.fail_count()
            )))
        }
    }

    pub fn pass_count(&self) -> usize {
        self.checks
            .iter()
            .filter(|check| check.status == Status::Pass)
            .count()
    }

    pub fn warn_count(&self) -> usize {
        self.checks
            .iter()
            .filter(|check| check.status == Status::Warn)
            .count()
    }

    pub fn fail_count(&self) -> usize {
        self.checks
            .iter()
            .filter(|check| check.status == Status::Fail)
            .count()
    }
}

pub fn collect(directory: &Path) -> Report {
    let mut tools = vec![toolchain::git_tool()];
    tools.extend(toolchain::project_tools(directory));
    let requirements = toolchain::requirements(directory);
    let mut checks = Vec::new();
    for tool in tools {
        match toolchain::probe(directory, &tool) {
            Ok(version) => {
                checks.push(Check {
                    label: tool.label,
                    status: Status::Pass,
                    detail: version.clone(),
                });
                for rule in requirements.iter().filter(|r| r.tool == tool.key) {
                    let (status, detail) = match rule.matches(&version) {
                        Some(true) => (
                            Status::Pass,
                            format!(
                                "requires {} ({}); installed {version}",
                                rule.expression, rule.source
                            ),
                        ),
                        Some(false) => (
                            Status::Fail,
                            format!(
                                "requires {} ({}); installed {version}. {}",
                                rule.expression, rule.source, tool.guidance
                            ),
                        ),
                        None => (
                            Status::Warn,
                            format!(
                                "cannot evaluate requirement `{}` from {} against `{version}`; verify the requirement manually. {}",
                                rule.expression, rule.source, tool.guidance
                            ),
                        ),
                    };
                    checks.push(Check {
                        label: tool.label,
                        status,
                        detail,
                    });
                }
            }
            Err(error) => checks.push(Check {
                label: tool.label,
                status: Status::Fail,
                detail: format!("{error}. {}", tool.guidance),
            }),
        }
    }
    checks.push(config_check());
    checks.push(project_check(directory));
    checks.push(repository_check(directory));
    Report { checks }
}

pub fn json_value(report: &Report, directory: &Path) -> serde_json::Value {
    serde_json::json!({
        "schema_version": 1, "yoo_version": env!("CARGO_PKG_VERSION"),
        "directory": directory.display().to_string(), "checks": report.checks,
        "summary": { "passed": report.pass_count(), "warnings": report.warn_count(), "failed": report.fail_count() }
    })
}

pub fn print(report: &Report) {
    println!("🩺 yoo doctor\n");

    for check in &report.checks {
        let icon = match check.status {
            Status::Pass => "✔",
            Status::Warn => "!",
            Status::Fail => "✘",
        };
        println!("{icon} {:<15} {}", check.label, check.detail);
    }

    println!();
    println!(
        "Health: {} passed, {} warning(s), {} failed",
        report.pass_count(),
        report.warn_count(),
        report.fail_count()
    );

    if report.fail_count() == 0 && report.warn_count() == 0 {
        println!("Everything looks good. 🚀");
    } else if report.fail_count() == 0 {
        println!("Usable setup, with a few optional things to improve.");
    } else {
        println!("Fix the failed checks above, then run `yoo doctor` again.");
    }
}

fn config_check() -> Check {
    let path = config::config_path();

    if !path.exists() {
        return Check {
            label: "Yoo config",
            status: Status::Warn,
            detail: format!(
                "not found; defaults active — run `yoo init` ({})",
                path.display()
            ),
        };
    }

    match config::load() {
        Ok(_) => Check {
            label: "Yoo config",
            status: Status::Pass,
            detail: format!("valid ({})", path.display()),
        },
        Err(error) => Check {
            label: "Yoo config",
            status: Status::Fail,
            detail: error.to_string(),
        },
    }
}

fn project_check(directory: &Path) -> Check {
    let project = fetch::detect_project(directory);

    if let Some(manifest) = project.manifest {
        Check {
            label: "Project",
            status: Status::Pass,
            detail: format!("{} detected ({manifest})", project.kind),
        }
    } else {
        Check {
            label: "Project",
            status: Status::Warn,
            detail: "no supported project manifest found in this directory".to_owned(),
        }
    }
}

fn repository_check(directory: &Path) -> Check {
    match git::inspect(directory) {
        Ok(Some(info)) => {
            let diagnostics = &info.diagnostics;
            Check {
                label: "Git repository",
                status: if diagnostics.conflicts > 0
                    || diagnostics.large_deletion
                    || diagnostics.operation.is_some()
                {
                    Status::Warn
                } else {
                    Status::Pass
                },
                detail: format!(
                    "branch `{}`; {}; {}",
                    info.branch,
                    git::change_status(info.changed_files),
                    diagnostics.summary()
                )
                .trim_end_matches("; ")
                .to_owned(),
            }
        }
        Ok(None) => Check {
            label: "Git repository",
            status: Status::Warn,
            detail: "not a Git repository".to_owned(),
        },
        Err(error) => Check {
            label: "Git repository",
            status: Status::Fail,
            detail: error.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_follow_project_manifests_and_lockfiles() {
        let dir = tempfile::tempdir().unwrap();
        assert!(toolchain::project_tools(dir.path()).is_empty());
        for (manifest, expected) in [
            ("package.json", "node"),
            (
                "pyproject.toml",
                if cfg!(windows) { "python" } else { "python3" },
            ),
            ("go.mod", "go"),
            ("pom.xml", "java"),
            ("demo.csproj", "dotnet"),
            ("Cargo.toml", "rustc"),
            ("build.zig", "zig"),
            ("build.zig.zon", "zig"),
            ("Gemfile", "ruby"),
            ("composer.json", "php"),
            ("Package.swift", "swift"),
            ("pubspec.yaml", "dart"),
            ("mix.exs", "elixir"),
            ("CMakeLists.txt", "cmake"),
        ] {
            std::fs::write(dir.path().join(manifest), "{}").unwrap();
            let tools = toolchain::project_tools(dir.path());
            assert_eq!(tools[0].program, expected);
            if expected == "zig" {
                assert_eq!(tools[0].arguments, vec!["version"]);
            }
            if manifest == "package.json" {
                assert!(!tools.iter().any(|tool| tool.program == "rustc"));
                std::fs::write(dir.path().join("pnpm-lock.yaml"), "").unwrap();
                assert_eq!(toolchain::project_tools(dir.path())[1].program, "pnpm");
            }
            std::fs::remove_file(dir.path().join(manifest)).unwrap();
        }
    }

    #[test]
    fn report_counts_statuses() {
        let report = Report {
            checks: vec![
                Check {
                    label: "A",
                    status: Status::Pass,
                    detail: String::new(),
                },
                Check {
                    label: "B",
                    status: Status::Warn,
                    detail: String::new(),
                },
                Check {
                    label: "C",
                    status: Status::Fail,
                    detail: String::new(),
                },
            ],
        };

        assert_eq!(report.pass_count(), 1);
        assert_eq!(report.warn_count(), 1);
        assert_eq!(report.fail_count(), 1);
    }

    #[test]
    fn only_failed_checks_make_doctor_fail() {
        for status in [Status::Pass, Status::Warn, Status::Fail] {
            let report = Report {
                checks: vec![Check {
                    label: "test",
                    status,
                    detail: String::new(),
                }],
            };
            assert_eq!(report.result().is_err(), status == Status::Fail);
        }
    }

    #[test]
    fn project_check_detects_non_rust_projects() {
        let directory =
            std::env::temp_dir().join(format!("yoo-doctor-node-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("test directory should be created");
        std::fs::write(directory.join("package.json"), "{}")
            .expect("package manifest should be written");

        let check = project_check(&directory);

        assert_eq!(check.label, "Project");
        assert_eq!(check.status, Status::Pass);
        assert_eq!(check.detail, "Node.js detected (package.json)");

        std::fs::remove_dir_all(directory).expect("test directory should be removed");
    }
}
