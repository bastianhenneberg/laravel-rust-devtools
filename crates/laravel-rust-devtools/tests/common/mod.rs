//! The minimal application the crate's tests run against.

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;

/// A test application on an in-memory SQLite database, so tests never depend on a local `.env`
/// or a running database server.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DB_CONNECTION", "sqlite"), ("DATABASE_URL", "sqlite::memory:")])
        .with_routing(|routing, _| {
            routing.health("/up");
        })
}

pub fn create() -> Application {
    configure().create()
}
