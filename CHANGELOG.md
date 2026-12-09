# Changelog

All notable changes to `yoo` are documented here.

The format follows the spirit of Keep a Changelog: user-visible changes are grouped by release and by type.

## [1.2.0] - 2026-12-09

### Added

- Inspect another directory with global `-C` / `--directory`, including repeated relative paths.
- Discover mixed-language and nested projects with `project --all` and check their tools with `doctor --all`.
- Check declared Rust, Node, Python and Go versions with actionable doctor failures and warnings for unsupported expressions.
- Capture project-aware runtime and package-manager versions in backwards-compatible snapshots and compare tool changes.
- Add versioned JSON output for doctor and every snapshot action; document the schemas and refresh shell completions.

### Release automation

- Canonicalize APT Release bytes before signing and reject differences between Release and the verified InRelease payload.
- Publish the signed APT and openSUSE repositories after GitHub Releases, following Alpine publication.
- Build and install-test Void XBPS packages from the checkout and attach them to releases.
- Generate Void templates with SHA-256 source checksums and the correct source directory.
- Use the built-in GitHub token for openSUSE publication and safely retry repository pushes over unrelated changes.
- Validate the RPM signing key and import its public key before package signature verification.

### Project detection and snapshot fixes

- Detect Zig, Ruby, PHP, Swift, Dart, Elixir and CMake-based C/C++ projects, with matching doctor checks and package/build tool labels.
- Update the website with expanded project support, a snapshot walkthrough, corrected privacy copy, and mobile layout fixes.
- Recognize Python projects using requirements.txt, Pipfile, setup.py or setup.cfg.
- Count the added languages' source extensions and exclude their common generated directories.
- Parse Cargo package metadata as TOML, including commented table headers and quoted keys.
- Create a self-ignoring snapshot directory without modifying project ignore rules.
- Preserve all snapshots when concurrent saves select the same timestamp.
- Avoid repeating project detection and Git inspection when collecting snapshot tool versions.

### Git improvements

- Show Git upstream ahead/behind counts, active operations, conflicts, and warnings for large tracked deletions in terminal and JSON project reports.
- Compare selected snapshot IDs or compare a saved snapshot with the current project without saving another snapshot.
- Display snapshot IDs and latest-commit changes in snapshot output.

### Changed

- Select `doctor` tool checks from the detected project instead of requiring Rust tooling in every directory.

### Fixed

- Bound command output capture independently of inherited handles, and clean up command process trees.
- Use the raw Windows executable's checksum for Chocolatey and include its metadata in the release packaging bundle.
- Report Git failures/timeouts explicitly and recognize repositories before their first commit.
- Verify npm downloads against release checksums with timeouts, bounded redirects, and atomic installation.
- Return a failing exit status from `doctor` when checks fail.
- Count mixed-language sources while respecting ignore rules and excluding generated files.
- Align README examples, configuration paths, command aliases, and exit semantics with the CLI.

## [1.0.0] - 2026-08-08

🎉 **yoo 1.0.0 is here—the first stable release!** 🚀

### Added

- Added `yoo edit` to open the current project in a configured or automatically detected editor.
- Added `yoo edit --editor <EDITOR>` for one-off editor overrides.
- Added `[editor] command` to `config.toml` for a persistent editor preference.
- Added the friendly, checksum-verified installer endpoint at `https://yo-cli.vercel.app/yo-setup`.
- Added a new editor-launch screenshot to the README and website gallery.

### Changed

- Added `yoo edit` completions for Bash, Zsh, Fish, and PowerShell.
- Updated installation documentation and the GitHub wiki with the friendly installer URL and PATH guidance.
- Added detailed installation and shell-completion guides and linked them from the README.
- Replaced product-style documentation language with factual project descriptions and expanded contribution guidance.
- Updated GitHub Actions dependencies to Node.js 24-compatible releases.
- Reordered the README so the complete screenshot gallery appears before installation methods and removed the duplicate basic-usage section.

### Fixed

- Fixed Windows editor detection to prefer launchable `.exe`, `.cmd`, and other `PATHEXT` entries over extensionless shell scripts.
- Fixed stale wiki configuration paths that still referenced YAML configuration files.
- Updated Catppuccin to its Mocha Mauve and Surface 2 colors, and Dracula to its Pink and Comment colors, so both themes use their real palettes and remain visually distinct.

## [0.9.0] - 2026-08-02

### Added

- Added generated shell completions for Bash, Zsh, Fish, and PowerShell.
- Added a checksum-verified installer for supported Linux and macOS binaries.

### Changed

- GitHub releases now use the matching version section from this changelog as their release notes.

## [0.7.0] - 2026-08-02

### Changed

- Moved the Windows configuration to `%USERPROFILE%\.config\yoo\config.toml`.
- Replaced the main YAML configuration format with TOML on every platform.

## [0.6.6] - 2026-07-30

### Changed

- Simplified the README and documented each supported installation method separately.
- Added the published WinGet installation commands.

### Fixed

- Made .NET project-file detection case-insensitive.
- Made README and license detection consistent across case-sensitive filesystems.
- Stopped unrelated files in `.github/workflows` from being reported as GitHub Actions workflows.

## [0.6.5] - 2026-07-21

### Added

- Made `yoo doctor` detect Rust, Node.js, Python, Go, Java, and .NET projects.
- Added a test covering non-Rust project detection in `yoo doctor`.

### Changed

- Reworked the README around yoo's core developer-session workflow with a shorter, screenshot-first presentation.
- Corrected all npm package references to the published `@nihit_dev/yoo` scope.

## [0.6.3] - 2026-07-13

### Added

- Published `yoo-bin` to the Arch User Repository (AUR).
- Published the npm wrapper package.
- Expanded the README with a quick start, command reference table, JSON example, default config example, local tip-pack example, and troubleshooting guide.
- Added tests that guard the README version example and the `-V` version flag.
- Added an npm package wrapper for installing prebuilt `yoo` binaries from GitHub Releases.

### Fixed
- Synced package lockfile and versioned README examples with the crate version.
- Fixed release metadata drift where `Cargo.toml`, `Cargo.lock`, and documentation could disagree about the current version.

### Changed
- Reused shared Git working-tree status formatting across session, fetch, and project output.
- Kept session minute validation aligned with the timer bounds used by the application.
- Clarified the project goal in the README: local-only, lightweight, no telemetry, no daemon, and no network calls.

## [0.6.2] - 2026-07-12

### Added
- Raw binaries for npm/Chocolatey distribution.
- GitHub Actions workflow for raw binary uploads.
- Auto-updating hash support for Scoop.

### Fixed
- Improved release asset management.
- Better binary naming convention.

### Changed
- Updated installation instructions.
- Improved project detection.

## [0.6.1]

### Removed

- Removed the TOML and XML parser dependencies added in 0.6.0 to keep the executable lean.
- Removed the expanded multi-language manifest metadata and project-aware doctor behavior.

### Changed

- Cargo package fields use a small dependency-free reader that stays inside the `[package]` section and supports quoted values.

## [0.6.0]

### Added

- Added structured Cargo, Python, Node.js, Go, Maven, and .NET manifest metadata readers.
- Added project-aware `yoo doctor` checks for Rust, Node.js, Python, Go, Java, and .NET toolchains.
- Added end-to-end CLI tests for version reporting, argument errors, and JSON project detection.
- Added tag-driven GitHub Releases with Windows, Linux, and macOS archives plus SHA-256 checksums.

### Changed

- External Git and tool probes now stop after a bounded timeout instead of being able to hang indefinitely.
- Cargo metadata now supports quoted TOML variants and workspace-inherited package fields.

### Fixed

- Fixed the malformed `*.pdb` ignore rule introduced while untracking generated distribution files.

## [0.5.0]

### Added

- Added `yoo project` for a structured overview of the current project.
- Added project type and package-manager detection for Rust, Node.js, Python, Go, Java, and .NET projects.
- Added source-file and source-line counts while skipping generated folders such as `target`, `node_modules`, and `.git`.
- Added Git branch, working-tree, commit-count, and latest-tag information when available.
- Added checks for README, license, changelog, `.gitignore`, and GitHub Actions CI files.
- Added machine-readable output with `yoo project --json`.

## [0.4.0]

### Added

- Added `yoo fetch` for developer environment and current-project information.
- Added `yoo status` as an alias for `yoo fetch`.
- Added JSON output with `yoo fetch --json`.
- Added project detection for Rust, Node.js, Python, Go, Java, and .NET markers.

## [0.3.0]

- Added YAML configuration at the standard OS config location.
- Added `yoo doctor` for Rust, Cargo, Git, config, and current-project checks.
- Added a local coding-session timer with `yoo session [MINUTES]`.
- Added nine themes: neon, ocean, mono, dracula, tokyo-night, gruvbox, nord, rose-pine, and catppuccin.
- Added built-in tip packs: general, rust, git, and linux.
- Added community YAML tip packs stored in the user config directory.
- Added `yoo tip [PACK]` and `yoo tips`.
- Switched the project license to GPL-3.0-or-later.

## [0.2.0]

- Added configurable name, themes, typewriter mode, Git information, tests, and CI.

## [0.1.0]

- Initial crates.io release.

## [1.1.3] - 2026-10-24

### Changed

- Rewrite the README and npm package guide with copyable install commands, practical command examples, and fresh terminal screenshots.
- Add a Rust toolchain file, Cargo aliases, contributor documentation, and local repository checks.

### Fixed

- Refresh packaged Bash, Zsh, and Fish completions for snapshot commands, with CI checks for drift.
- Verify Chocolatey downloads against the executable checksum and include its metadata in release bundles.
- Keep the Rust 1.85 compatibility check independent of Dependabot action updates.

## [1.1.2] - 2026-09-25

### Added

- Save, list, and compare local project snapshots with `yoo snapshot`.

### Fixed

- Ignore the local `.yoo/` data directory in Git.

## [1.1.1] - 2026-09-06

### Changed

- Expanded release packaging and validation across supported ecosystems.
