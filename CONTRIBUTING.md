# Contributing to yoo

Thanks for wanting to improve `yoo`.

## Local setup

```bash
git clone https://github.com/nihitdev/yo-cli.git
cd yo-cli
cargo build --locked
cargo run -- --fast --name YourName
```

Install Rust through rustup, plus Git (used by the CLI and its tests). The
`rust-toolchain.toml` file selects stable Rust and installs rustfmt and Clippy.
The minimum supported Rust version (MSRV) is 1.85, declared in `Cargo.toml` and
tested separately in CI. To reproduce that check, install it with
`rustup toolchain install 1.85.0 --profile minimal`, then run
`cargo +1.85.0 test --locked`.

Run the CLI checks with Node.js 24, Bash, and GnuPG (`gpg`, `gpgv`, and
`gpgconf`) installed. Signature regression tests create disposable test keys;
they do not use your personal signing keys.

```bash
bash scripts/check.sh
```

The equivalent commands also work individually in PowerShell and other shells:

```bash
cargo fmt --check
cargo test-all
cargo lint
npm test --prefix packages/npm
bash scripts/check-shell.sh
node --test scripts/*.test.mjs
bash scripts/check-completions.sh
```

`cargo test-all` and `cargo lint` are repository aliases in `.cargo/config.toml`.
They use the committed lockfile, and linting covers all Rust targets with
warnings treated as errors. Run `cargo fmt` to apply formatting fixes.

## Website development

The Next.js website lives in `site/`. Use Node.js 24, matching CI:

```bash
cd site
npm ci
npm run dev
```

Before submitting website changes, run `npm run lint`,
`npx --no-install tsc --noEmit --incremental false`, and `npm run build` from
`site/`. Building regenerates the installer route from `install.sh`; commit
`site/app/yo-setup/installer.generated.ts` if it changes. The npm installer
wrapper and its tests live separately in `packages/npm/`.

The root and website `.node-version` files select Node.js 24 for compatible
version managers. The shell checks require Bash; on Windows, use Git Bash or
WSL for those two commands. Completion checks compare generated files without
rewriting tracked files and honor Cargo's configured target directory.

## Repository layout

See [Code structure](docs/architecture.md) for module responsibilities and the
steps for adding CLI commands.

- `src/` — CLI commands, project detection, configuration, and process handling.
- `tests/` — integration tests that run the compiled CLI.
- `docs/` and `examples/` — user documentation and sample configuration.
- `scripts/` and `packaging/` — release tooling and package definitions.
- `site/` — website and hosted package repositories.
- `packages/npm/` — npm binary installer and its tests.

## Before opening a pull request

- Keep each change focused.
- Add or update tests for behavior changes.
- Run `bash scripts/check.sh` (or the equivalent commands above).
- Update the README and changelog when users will notice the change.

Pushing a branch other than the default branch automatically opens a pull request.
Push additional commits to update that pull request; Dependabot branches are excluded.

## Community tip packs

Tip packs are YAML files. Keep them practical, short, original, and safe for a broad developer audience.

```yaml
name: web
description: Useful web-development reminders.
tips:
  - Test loading, error, and empty states.
  - Check the browser console before guessing.
```

## Automatic dependency maintenance

The **Dependency bot** workflow handles same-repository Dependabot patch and
minor updates to Cargo/npm manifests and lockfiles. It requests CodeRabbit
reviews, runs GitHub's dependency vulnerability scan, checks all platform CI,
and requires the full package matrix for Cargo changes. It refreshes stale
branches and explicitly dispatches checks after bot-generated updates. It merges
one PR at a time against the current default branch and leaves an approval with
its policy-review evidence. Main-branch CI and Cargo vendor refreshes are also
explicitly dispatched after merging, because merges using `GITHUB_TOKEN` do not
trigger push workflows.

Major updates, workflow/action changes, human or fork PRs, unrelated manifest
edits, failed or missing checks, conflicts and unresolved review findings remain
open. CodeRabbit is advisory: skipped or rate-limited reviews are never described
as an AI approval; the dependency bot's approval is based on its dependency
policy, vulnerability scan and actual CI results. Privileged bot runs load only
default-branch policy and never execute PR code or consume PR artifacts. PR code
is tested separately with read-only permissions.

The workflow runs after CI and packaging, when a PR changes, every 15 minutes,
and on manual dispatch. Its Actions summary explains which PRs merged or are
waiting. Disable `.github/workflows/dependency-bot.yml` in Actions to pause it.
`refresh-vendor.yml` keeps the committed openSUSE vendor bundle aligned with
merged Cargo changes. Existing release publishers keep their direct-push behavior;
this setup does not add a branch rule that would block their commits.
