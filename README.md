# rust-hexagonal-template

A Rust workspace template implementing hexagonal architecture (ports and
adapters), on Rust edition 2024. The domain stays pure, adapters implement
ports, and only the binaries wire everything together.

## Layout

| Crate | Role |
|---|---|
| `crates/domain` | Pure domain: entities, value objects, ports. Depends on nothing. |
| `crates/application` | Application services and use cases, built on domain ports. |
| `crates/infrastructure/incoming/http-axum` | Incoming adapter: HTTP API via axum. |
| `crates/infrastructure/outgoing/seaorm-postgres` | Outgoing adapter: Postgres persistence via SeaORM. |
| `crates/shared/migrations` | Database migrations (SeaORM). |
| `bins/example` | The composition root: the only binary, and the single place where layers are wired together. |

Dependencies are declared once in the root `Cargo.toml`
`[workspace.dependencies]` and inherited by member crates. Features are
configured there only.

## Requirements

- Rust stable 1.100+ (MSRV, see `clippy.toml`)
- Nightly toolchain with rustfmt, for formatting (`rustfmt.toml` enables
  unstable options)
- [`just`](https://github.com/casey/just) — the task runner

## Getting started

If you created your project from this template, rename it first:

```bash
scripts/rename.sh my-service
```

This renames the template to your project name everywhere it appears.
Then run `just ci` to verify and commit the rename. Also clear the
seeded entries under `Unreleased` in `CHANGELOG.md` — they describe
the template, not your project.

```bash
git clone https://github.com/auricvex/rust-hexagonal-template.git
cd rust-hexagonal-template

just setup        # toolchains, clippy, sea-orm-cli
just ci           # full verification gate: fmt-check, clippy, test, doc
just build        # build the whole workspace
cargo run -p example   # serves /health on :8080 (wire your adapters there)
```

The example binary serves a `/health` route through the incoming adapter;
construct the outgoing adapters and inject them into the application
layer to build on it.

## Development

- `just ci` is the gate: formatting (nightly rustfmt), clippy (pedantic,
  deny-level), tests, and docs. Everything must pass.
- `just audit` — audit dependencies against the RustSec advisory DB.
- `just licenses` — check dependency licenses against `deny.toml`
  (cargo-deny). New dependencies must pass it; see `AGENTS.md` §8.
- `just fmt` / `just clippy-fix` — auto-fix formatting and clippy findings.
- Files stay at or under 350 code lines. No `unwrap()`, `expect()`,
  `panic!`, or `println!` in production code. Public items must be
  documented. See `AGENTS.md` for the binding rules.
- Docker: `docker/example/Dockerfile`, build context is always the repo
  root. `just build` builds the workspace; CI also builds the image,
  and the Release workflow pushes it to GHCR.

## Observability

Telemetry is [spectro](https://crates.io/crates/spectro): traces, logs,
and metrics via OTLP, initialised in the composition root before
anything else logs, with spectro's tower middleware on the HTTP router
(one span per request, request-duration histogram, active-requests
gauge). With no endpoint configured it is console-only and says so in
the log; set the standard variables to export:

```bash
OTEL_EXPORTER_OTLP_ENDPOINT=https://otel.example.com:4318 \
OTEL_EXPORTER_OTLP_HEADERS="Authorization=Bearer <token>" \
ENVIRONMENT=production \
cargo run -p example
```

Domain and application crates never depend on spectro — observability
lives in the composition root and infrastructure adapters. A failed
telemetry init exits 2 rather than serving without observability.

## CI

Consolidated workflows in `.github/workflows/`, kept few and cached so
they stay fast and cheap on Actions minutes: CI (Lint = nightly fmt,
clippy, docs, licenses; Test; Docker with layer cache), Audit (weekly
cargo-audit), and Release (manual dispatch, or automatically on `v*`
tags — it creates the GitHub Release with the binary and pushes the
Docker image to GHCR). Dependabot updates cargo and GitHub Actions
dependencies weekly.

## Changelog

Notable changes are recorded in [CHANGELOG.md](CHANGELOG.md)
(Keep a Changelog format). Every user-facing change adds an entry
under `Unreleased` in the same PR; at release time that section is
renamed to the version being released, and the Release workflow
copies it into the GitHub Release notes.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Please read the
[Code of Conduct](CODE_OF_CONDUCT.md) before contributing.

## Security

See [SECURITY.md](SECURITY.md). Do not open a public issue for a
vulnerability; use private vulnerability reporting or email.

## License

Dual-licensed under MIT or Apache-2.0, at your option: see
[LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
