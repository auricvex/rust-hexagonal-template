//! Dev-only test support: resolving the throwaway Postgres the
//! DB-backed integration tests run against.
//!
//! Resolution order, per test-binary process:
//!
//! 1. `TEST_DATABASE_URL` set (and non-empty): use that server and
//!    start nothing. Point it at a disposable Postgres you already
//!    run (for example the `docker/example/dev.compose.yml` one);
//!    tests create their own random-named databases on it and drop
//!    them afterwards, so its own databases are left alone. The
//!    account in the URL therefore needs `CREATEDB` plus `CONNECT`
//!    on the server's `postgres` maintenance database.
//! 2. Otherwise start ONE `postgres:18-alpine` container via
//!    testcontainers, shared by every test in the process (random
//!    host port, database `example_test`); callers keep creating
//!    their per-test random databases on it. This is how CI runs
//!    the DB suites — no Postgres service in the workflow, the
//!    runner's Docker is enough.
//! 3. If the container cannot start (no Docker): in CI (`CI` set to
//!    anything but empty/`false`, as GitHub Actions sets it) that is
//!    a hard error, so DB tests can never silently skip there;
//!    locally it returns `None` with a notice on stderr and callers
//!    skip, so `just ci` stays green on a machine without Docker.
//!
//! The container guard lives in a static for the whole process, so it
//! is never dropped and the container outlives the test binary, and
//! testcontainers publishes its port beyond loopback. Each container
//! therefore gets a fresh random superuser password (never printed),
//! so a leaked container is not reachable with known credentials.
//! Containers are labelled `rust-hexagonal-template.test-db=true`
//! (the rename script rewrites the label with the project name);
//! prune leftovers locally with
//! `docker rm -fv $(docker ps -aq --filter label=rust-hexagonal-template.test-db=true)`
//! (`-v` also removes the anonymous data volume).
//! CI runners are ephemeral, so nothing accumulates there.
//!
//! This crate is referenced only from `[dev-dependencies]`; it is
//! never linked into a binary and production code never reads the
//! test database variable.

use std::fmt;
use std::fmt::Write as _;

use rand::Rng;
use testcontainers::core::{IntoContainerPort, WaitFor};
use testcontainers::runners::AsyncRunner;
use testcontainers::{ContainerAsync, GenericImage, ImageExt};
use tokio::sync::OnceCell;

/// Environment variable naming an existing throwaway test Postgres.
/// Read only by tests; production code never reads it.
const ENV_VAR: &str = "TEST_DATABASE_URL";

/// The shared container attempt for this process: started at most
/// once, however many tests ask. The guard inside is never dropped
/// (static), so the container lives until the process exits.
static CONTAINER: OnceCell<Result<StartedContainer, String>> = OnceCell::const_new();

/// A started testcontainer plus the URL tests connect with. The
/// guard field is held only to keep the container alive for the
/// process.
struct StartedContainer {
    /// Container guard; never dropped (see [`CONTAINER`]).
    _container: ContainerAsync<GenericImage>,
    /// Connection URL for the `example_test` database.
    url: String,
}

/// Manual `Debug`: the derived one would print the password-bearing
/// URL, and a test database URL must never reach a log (see the
/// crate docs), so it is redacted structurally, not by convention.
impl fmt::Debug for StartedContainer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StartedContainer").field("url", &"<redacted>").finish_non_exhaustive()
    }
}

/// The test database could not be provided where skipping is not
/// allowed (CI). Carries the testcontainers failure message; never
/// contains a connection URL or credential.
#[derive(Debug)]
pub struct TestDatabaseError(String);

impl fmt::Display for TestDatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for TestDatabaseError {}

/// Resolves the throwaway test database URL for this process; see
/// the crate docs for the resolution order. `Ok(None)` means "skip
/// the DB-backed tests" and only happens locally without Docker.
///
/// # Errors
///
/// Returns [`TestDatabaseError`] when no env var is set, the
/// testcontainer cannot start, and `CI` is set (to anything but
/// empty/`false`) — in CI a DB test that cannot run must fail,
/// never silently skip.
pub async fn test_database_url() -> Result<Option<String>, TestDatabaseError> {
    if let Some(url) = env_url(std::env::var(ENV_VAR).ok()) {
        return Ok(Some(url));
    }
    match CONTAINER.get_or_init(start_container).await {
        Ok(started) => Ok(Some(started.url.clone())),
        Err(message) if is_ci() => Err(TestDatabaseError(message.clone())),
        Err(_) => Ok(None),
    }
}

/// A set, non-empty env var wins; unset or empty falls through to
/// testcontainers (an empty value is never a usable URL).
fn env_url(value: Option<String>) -> Option<String> {
    value.map(|url| url.trim().to_owned()).filter(|url| !url.is_empty())
}

/// Whether this process runs in CI, where DB tests must not skip.
/// GitHub Actions sets `CI=true`; an explicit `false` opts out.
fn is_ci() -> bool {
    is_ci_value(std::env::var("CI").ok().as_deref())
}

/// Pure core of [`is_ci`], split out for unit tests.
fn is_ci_value(value: Option<&str>) -> bool {
    value.is_some_and(|value| {
        let value = value.trim();
        !value.is_empty() && !value.eq_ignore_ascii_case("false")
    })
}

/// A fresh random superuser password for one container: 32 bytes
/// from the OS-backed RNG, hex-encoded so it embeds in the
/// connection URL without escaping. Random per container because
/// the guard is never dropped (see crate docs): a leaked container
/// whose port is published beyond loopback must not accept known
/// credentials.
fn random_password() -> String {
    let mut bytes = [0_u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    let mut password = String::with_capacity(64);
    for byte in bytes {
        let _ = write!(password, "{byte:02x}");
    }
    password
}

/// Starts the one shared `postgres:18-alpine` container for this
/// process, with a fresh [`random_password`]; the URL built from it
/// is never printed. `fsync=off` is safe here: the data is
/// disposable and no test asserts durability across a crash.
async fn start_container() -> Result<StartedContainer, String> {
    let password = random_password();
    let image = GenericImage::new("postgres", "18-alpine")
        // Postgres logs this once for the initdb temporary server
        // (stderr) and once for the real server (stdout); waiting
        // for both is the testcontainers-modules postgres strategy,
        // replicated here to avoid that crate pinning an older
        // testcontainers core.
        .with_wait_for(WaitFor::message_on_stderr("database system is ready to accept connections"))
        .with_wait_for(WaitFor::message_on_stdout("database system is ready to accept connections"))
        .with_exposed_port(5432.tcp())
        .with_env_var("POSTGRES_DB", "example_test")
        .with_env_var("POSTGRES_USER", "postgres")
        .with_env_var("POSTGRES_PASSWORD", &password)
        .with_cmd(["-c", "fsync=off"])
        .with_label("rust-hexagonal-template.test-db", "true");
    let started = async {
        let container = image.start().await.map_err(|error| error.to_string())?;
        let host = container.get_host().await.map_err(|error| error.to_string())?;
        let port =
            container.get_host_port_ipv4(5432.tcp()).await.map_err(|error| error.to_string())?;
        Ok(StartedContainer {
            _container: container,
            url: format!("postgres://postgres:{password}@{host}:{port}/example_test"),
        })
    }
    .await;
    if let Err(message) = &started
        && !is_ci()
    {
        // Write to stderr directly, not eprintln!: libtest captures
        // the print macros of passing tests, which would make this
        // a silent skip — the exact failure mode CI hard-fails on.
        // A failed notice write is not worth failing the test run.
        let notice = format!(
            "skipping DB-backed tests: {ENV_VAR} is not set and the \
             testcontainers Postgres could not start ({message}). Set \
             {ENV_VAR} or start Docker to run them.\n"
        );
        let _ = std::io::Write::write_all(&mut std::io::stderr(), notice.as_bytes());
    }
    started
}

#[cfg(test)]
mod tests {
    use super::{env_url, is_ci_value, random_password};

    #[test]
    fn env_url_wins_when_set() {
        assert_eq!(
            env_url(Some("postgres://example/example_test".to_owned())),
            Some("postgres://example/example_test".to_owned())
        );
        assert_eq!(env_url(None), None);
        assert_eq!(env_url(Some(String::new())), None);
        assert_eq!(env_url(Some("  ".to_owned())), None);
        // Surrounding whitespace (a stray newline in CI config) is
        // trimmed, not handed to the connector as-is.
        assert_eq!(
            env_url(Some("  postgres://example/example_test\n".to_owned())),
            Some("postgres://example/example_test".to_owned())
        );
    }

    #[test]
    fn random_password_is_hex_and_fresh() {
        let first = random_password();
        assert_eq!(first.len(), 64);
        assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(first, random_password());
    }

    #[test]
    fn ci_detection() {
        assert!(is_ci_value(Some("true")));
        assert!(is_ci_value(Some("1")));
        assert!(!is_ci_value(None));
        assert!(!is_ci_value(Some("")));
        assert!(!is_ci_value(Some("false")));
        assert!(!is_ci_value(Some("FALSE")));
    }
}
