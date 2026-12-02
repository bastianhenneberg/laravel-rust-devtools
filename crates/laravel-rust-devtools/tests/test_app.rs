//! Guards the test application itself: it must reach its database in a fresh checkout, without a
//! `.env` file or a database server.

mod common;

use laravel::db;
use laravel::testing::prelude::*;

fn create() -> Application {
    common::configure().create()
}

#[laravel::test(app = create)]
async fn the_test_application_queries_its_in_memory_database(_app: Application) -> laravel::Result<()> {
    db::query!("SELECT 1").statement().await?;

    Ok(())
}
