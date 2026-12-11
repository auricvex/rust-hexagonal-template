//! Integration test for the migrations against a real Postgres:
//! apply every migration to a fresh database, prove the schema is
//! usable, then roll everything back.
//!
//! The server comes from `test-support`: `TEST_DATABASE_URL` when
//! set, otherwise a shared testcontainers `postgres:18-alpine`.
//! Tests skip with a notice only locally without Docker; in CI a
//! container that cannot start is a hard failure, never a silent
//! skip. Each run creates its own random-named database on that
//! server and drops it afterwards — including when a migration
//! step fails — so the server's own databases are never touched
//! and parallel test binaries cannot collide.

use std::fmt::Write as _;

use migration::{Migrator, MigratorTrait};
use rand::Rng;
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};

/// The whole migration set round-trips: up creates a usable
/// `post` table, down removes it again.
///
/// `expect` is deliberate in this test (and only here): setup
/// failures should fail the test loudly with context. The
/// migration steps themselves return `Result` so the per-test
/// database is dropped even when one of them fails.
#[allow(clippy::expect_used)]
#[tokio::test]
async fn migrations_apply_and_roll_back() {
    let Some(base_url) =
        test_support::test_database_url().await.expect("test database must be available in CI")
    else {
        return; // Locally without Docker: test-support said why.
    };

    let database = fresh_database_name();
    let admin = Database::connect(replace_database(&base_url, "postgres").as_str())
        .await
        .expect("connect to the maintenance database");
    admin
        .execute_unprepared(&format!("CREATE DATABASE \"{database}\""))
        .await
        .expect("create the per-test database");

    let db = Database::connect(replace_database(&base_url, &database).as_str())
        .await
        .expect("connect to the per-test database");
    let outcome = exercise_migrations(&db).await;
    db.close().await.expect("close the per-test connection");
    admin
        .execute_unprepared(&format!("DROP DATABASE IF EXISTS \"{database}\" WITH (FORCE)"))
        .await
        .expect("drop the per-test database");

    outcome.expect("migrations apply, are usable, and roll back");
}

/// Applies every migration, proves the schema works, rolls back.
/// Returns the first failure as a message instead of panicking, so
/// the caller can drop the per-test database before asserting.
async fn exercise_migrations(db: &DatabaseConnection) -> Result<(), String> {
    Migrator::up(db, None).await.map_err(|error| format!("apply migrations: {error}"))?;
    if !table_exists(db, "post").await? {
        return Err("up did not create the post table".to_owned());
    }
    db.execute_unprepared("INSERT INTO post (title, text) VALUES ('hello', 'world')")
        .await
        .map_err(|error| format!("insert into the migrated table: {error}"))?;

    Migrator::down(db, None).await.map_err(|error| format!("roll back migrations: {error}"))?;
    if table_exists(db, "post").await? {
        return Err("down did not drop the post table".to_owned());
    }
    Ok(())
}

/// Whether `table` exists in the current database's public schema.
/// `table` is always a literal from this file, never user input.
async fn table_exists(db: &DatabaseConnection, table: &str) -> Result<bool, String> {
    let row = db
        .query_one_raw(Statement::from_string(
            DbBackend::Postgres,
            format!("SELECT to_regclass('public.{table}') IS NOT NULL AS present"),
        ))
        .await
        .map_err(|error| format!("query table existence: {error}"))?
        .ok_or_else(|| "existence query returned no row".to_owned())?;
    row.try_get::<bool>("", "present").map_err(|error| format!("read table existence: {error}"))
}

/// A database name no other test run will pick: process id plus 64
/// random bits, hex-encoded. Plain digits, letters, and
/// underscores, so the name is always a safe quoted identifier.
fn fresh_database_name() -> String {
    let mut bytes = [0_u8; 8];
    rand::rng().fill_bytes(&mut bytes);
    let mut name = format!("test_{}_", std::process::id());
    for byte in bytes {
        let _ = write!(name, "{byte:02x}");
    }
    name
}

/// Replaces the database name in a Postgres URL, keeping scheme,
/// credentials, host, port, and any query string:
/// `postgres://u:p@host:5432/old?sslmode=disable` with `new`
/// becomes `postgres://u:p@host:5432/new?sslmode=disable`. A URL
/// with no database segment gets one appended.
fn replace_database(url: &str, database: &str) -> String {
    let (base, query) = match url.split_once('?') {
        Some((base, query)) => (base, Some(query)),
        None => (url, None),
    };
    // The database is the path segment after the authority; split
    // at the first '/' after "://" so credentials are never touched.
    let replaced = match base.split_once("://") {
        Some((scheme, rest)) => match rest.split_once('/') {
            Some((authority, _old)) => format!("{scheme}://{authority}/{database}"),
            None => format!("{base}/{database}"),
        },
        None => format!("{base}/{database}"),
    };
    match query {
        Some(query) => format!("{replaced}?{query}"),
        None => replaced,
    }
}

#[test]
fn replace_database_swaps_only_the_name() {
    assert_eq!(
        replace_database("postgres://u:p@host:5432/old", "new"),
        "postgres://u:p@host:5432/new"
    );
    assert_eq!(
        replace_database("postgres://u:p@host:5432/old?sslmode=disable", "new"),
        "postgres://u:p@host:5432/new?sslmode=disable"
    );
    assert_eq!(replace_database("postgres://u:p@host:5432", "new"), "postgres://u:p@host:5432/new");
    assert_eq!(replace_database("postgres://host/old", "postgres"), "postgres://host/postgres");
}

#[test]
fn fresh_database_names_are_unique_and_safe() {
    let first = fresh_database_name();
    assert_ne!(first, fresh_database_name());
    assert!(
        first.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'),
        "database name must be a safe identifier: {first}"
    );
}
