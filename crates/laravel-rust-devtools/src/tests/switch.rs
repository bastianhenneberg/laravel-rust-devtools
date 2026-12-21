//! How a process follows the switch when another process changes what is stored, or when a
//! transaction that switched it rolls back: the process's own switch, as the collector and the
//! toolbar read it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use laravel::feature;
use laravel::queue::{Queueable, job};
use laravel::testing::prelude::*;

use crate::DevtoolsServiceProvider;
use crate::harness::{Root, alone};
use crate::switch::{Switch, switched_on};

laravel::db::migrations!(fn tables = "src/tests/migrations");

/// A local application with the developer tools, its switch in a database of its own under
/// `root`, a queue a worker takes jobs from and a task the scheduler runs every minute.
async fn installed(root: &Root) -> Application {
    std::fs::create_dir_all(&**root).unwrap();
    let database = format!("sqlite://{}?mode=rwc", root.join("database.sqlite").display());
    let app = crate::app::configure_with(root, |_| {})
        .with_envs([
            ("DATABASE_URL", database.as_str()),
            ("FEATURE_STORE", "database"),
            ("QUEUE_CONNECTION", "database"),
        ])
        .with_migrations(tables())
        .with_providers(|providers| {
            providers.add(DevtoolsServiceProvider::new());
        })
        .with_schedule(|schedule, _| {
            schedule.call(see_the_switch).every_minute();
        })
        .create();
    app.command("migrate").await.assert_successful();
    app
}

async fn nothing() -> laravel::Result<()> {
    laravel::db::query!("SELECT 1").statement().await?;
    Ok(())
}

/// What the scheduled task last saw of the switch, as its trace would.
static THE_TASK_SAW_IT_ON: AtomicBool = AtomicBool::new(true);

async fn see_the_switch() -> laravel::Result<()> {
    let switch = laravel::resolve::<Switch>().await?;
    THE_TASK_SAW_IT_ON.store(switch.is_on(), Ordering::Relaxed);
    Ok(())
}

#[derive(Debug, Queueable)]
struct Nothing;

#[job]
impl Nothing {
    async fn handle(self) -> laravel::Result<()> {
        nothing().await
    }
}

/// The process's switch, read as when it starts.
async fn read_on(app: &Application) -> Switch {
    app.scope(async || {
        let switch = Switch::clone(&laravel::resolve::<Switch>().await.unwrap());
        assert!(switch.read().await);
        switch
    })
    .await
}

/// A process that knows the switch as off reads it again with a page every 30 seconds, so that
/// the developer tools come back by themselves, as after a start while the database was down.
#[tokio::test]
async fn off_a_process_reads_the_switch_again_with_a_page_every_thirty_seconds() {
    let root = Root::named("switch-off-again");
    let app = installed(&root).await;
    // A clock that runs on would let a slow run cross into the next second before the first travel.
    app.freeze_time();
    let switch = read_on(&app).await;
    app.scope(crate::deactivate).await.unwrap();
    app.get("/page").await.assert_ok();
    assert!(!switch.is_on());

    // Another process switches them on again.
    app.scope(async || feature::activate(switched_on).await).await.unwrap();
    app.get("/page").await;
    app.travel(29.seconds());
    app.get("/page").await;
    assert!(!switch.is_on(), "read again too soon");

    app.travel(1.seconds());
    app.get("/page").await;
    assert!(switch.is_on());
}

/// A switch in a transaction that rolls back leaves the process with what is stored.
#[tokio::test]
async fn a_switch_rolled_back_is_not_followed() {
    let root = Root::named("switch-rolled-back");
    let app = installed(&root).await;
    let switch = read_on(&app).await;

    app.scope(async || {
        let _rolled_back = laravel::db::transaction(async |_| -> laravel::Result<()> {
            crate::deactivate().await?;
            Err(laravel::abort(500))
        })
        .await
        .unwrap_err();
    })
    .await;
    assert!(app.scope(crate::is_active).await.unwrap());
    app.get("/page").await.assert_ok();
    assert!(switch.is_on());
}

/// A queue worker reads the switch after each job, for the next.
#[tokio::test]
async fn a_queue_worker_reads_the_switch_after_each_job() {
    let root = Root::named("switch-worker");
    let app = installed(&root).await;
    let switch = read_on(&app).await;

    app.scope(async || {
        Nothing.dispatch().await.unwrap();
        // Another process switches them off.
        feature::deactivate(switched_on).await.unwrap();
    })
    .await;
    assert!(switch.is_on());
    app.command("queue:work --stop-when-empty").await.assert_successful();
    assert!(!switch.is_on());
}

/// The scheduler reads the switch before each task.
#[tokio::test]
async fn the_scheduler_reads_the_switch_before_each_task() {
    let root = Root::named("switch-scheduler");
    let app = installed(&root).await;
    let switch = read_on(&app).await;

    app.scope(async || feature::deactivate(switched_on).await)
        .await
        .unwrap();
    assert!(switch.is_on());
    app.command("schedule:run").await.assert_successful();
    assert!(!THE_TASK_SAW_IT_ON.load(Ordering::Relaxed));
    assert!(!switch.is_on());
}

/// A switch that can't be read warns once, not with every read while it can't, and again once it
/// could be read in between; not at the start, before `migrate` has created its table. Whether a
/// warning is written is decided once for the whole process, so the test needs the process's
/// subscriber, in a process of its own.
#[test]
fn a_switch_that_cannot_be_read_warns_once_each_time() {
    if !alone!(a_switch_that_cannot_be_read_warns_once_each_time) {
        return;
    }
    let warnings = Arc::new(Mutex::new(Vec::new()));
    let written = Arc::clone(&warnings);
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || Warnings(Arc::clone(&written)))
        .init();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(warns_once_each_time(&warnings));
}

async fn warns_once_each_time(warnings: &Mutex<Vec<u8>>) {
    let root = Root::named("switch-warns-once");
    let warned = || {
        String::from_utf8(warnings.lock().unwrap().clone())
            .unwrap()
            .matches("switch can't be read")
            .count()
    };
    let app = installed(&root).await;
    assert_eq!(
        warned(),
        0,
        "a start before the table exists, as with `migrate`, doesn't warn"
    );
    let take_the_table_away = async || {
        app.scope(async || {
            laravel::db::query!("ALTER TABLE features RENAME TO elsewhere")
                .statement()
                .await
        })
        .await
        .unwrap();
    };
    let bring_it_back = async || {
        app.scope(async || {
            laravel::db::query!("ALTER TABLE elsewhere RENAME TO features")
                .statement()
                .await
        })
        .await
        .unwrap();
    };
    let read_three_times = async |on: bool| {
        app.scope(async || {
            let switch = laravel::resolve::<Switch>().await.unwrap();
            for _ in 0..3 {
                assert_eq!(switch.read().await, on);
            }
        })
        .await;
    };

    take_the_table_away().await;
    read_three_times(false).await;
    assert_eq!(warned(), 1);

    bring_it_back().await;
    read_three_times(true).await;
    take_the_table_away().await;
    read_three_times(false).await;
    assert_eq!(warned(), 2);
}

struct Warnings(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Warnings {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
