//! Guards the test application itself: it must boot in a fresh checkout without a `.env` file.

mod common;

use laravel::testing::prelude::*;

#[laravel::test(app = common::create)]
async fn the_test_application_boots_on_its_in_memory_database(app: Application) {
    app.get("/up").await.assert_ok();
}
