//! Guards the test application itself: it must reach its database in a fresh checkout, without a
//! `.env` file or a database server.

use laravel::db;
use laravel::testing::prelude::*;

/// A test application on an in-memory SQLite database, so tests never depend on a local `.env`
/// or a running database server.
fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DB_CONNECTION", "sqlite"), ("DATABASE_URL", "sqlite::memory:")])
        .create()
}

#[laravel::test(app = create)]
async fn the_test_application_queries_its_in_memory_database(_app: Application) -> laravel::Result<()> {
    db::query!("SELECT 1").statement().await?;

    Ok(())
}
