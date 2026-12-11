# Contributing to rust-hexagonal-template

Thanks for your interest in contributing! This document provides guidelines
and instructions for contributing. Please also read the
[Code of Conduct](CODE_OF_CONDUCT.md).

## Getting started

1. Fork the repository.
2. Clone your fork: `git clone https://github.com/<you>/rust-hexagonal-template.git`
3. Create a branch: `git checkout -b my-change`
4. Make your changes.
5. Push and open a pull request against `main`, filling in the PR template.

## Development setup

```bash
# Rust stable 1.100+ (MSRV), nightly rustfmt for formatting, and just.
just setup        # toolchains, clippy, sea-orm-cli
just ci           # full verification gate: fmt-check, clippy, test, doc
just build        # build the whole workspace
cargo run -p example
```

Optional tools: `just setup nextest` for cargo-nextest, `just setup audit`
for cargo-audit, `just setup deny` for cargo-deny, `just setup mutants`
for cargo-mutants. `just setup all` installs all of them.

## Code guidelines

- **Follow the architecture** — the domain depends on nothing, adapters
  implement ports, and only `bins/*` wires things together. Never leak
  transport or ORM types past their boundary. See `AGENTS.md`.
- **Keep files small** — at most 350 code lines per `.rs` file.
- **No panics or debug leftovers in production code** — no `unwrap()`,
  `expect()`, `panic!()`, unchecked indexing, or `println!()`.
- **Document public items** — `missing_docs` is denied; the doc build
  fails on undocumented public items and broken intra-doc links.
- **Centralize dependencies** — declare them once in the root `Cargo.toml`
  `[workspace.dependencies]`, inherit via `name.workspace = true`, and
  justify every new dependency (see `AGENTS.md` §8).
- **New dependencies must pass the license check** — run `just licenses`
  (cargo-deny against `deny.toml`); GPL/AGPL/LGPL-only licenses are not
  allowed. Commit `Cargo.lock` together with manifest changes.
- **Tests** — new behavior needs tests covering success and error paths.
- **Changelog** — every user-facing change adds an entry under
  `Unreleased` in `CHANGELOG.md` (Keep a Changelog categories:
  Added, Changed, Deprecated, Removed, Fixed, Security), written for
  users, not as a commit log. Purely internal changes (CI, refactors
  with no behavior change) don't need an entry.

## Pull requests

- `just ci` must pass end-to-end (fmt-check, clippy, test, doc).
- `just licenses` must pass if you touched dependencies.
- Fill in the PR template checklist; note breaking changes.
- `CHANGELOG.md` `Unreleased` updated for user-facing changes.
- Keep diffs small and reviewable; one concern per PR where possible.

## Reporting security issues

Do not open a public issue. See [SECURITY.md](SECURITY.md) — use private
vulnerability reporting or email.

## License

Contributions are made under the same dual license as the project:
MIT or Apache-2.0, at the user's option.
