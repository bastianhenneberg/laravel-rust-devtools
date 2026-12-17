//! A test's own subscriber on its own thread, which sees all its thread logs while other tests run
//! beside it.

use std::sync::{Arc, Once};

use tracing::subscriber::{DefaultGuard, Interest};
use tracing_subscriber::layer::SubscriberExt;

use crate::collector::Collector;
use crate::harness::alone;
use crate::store::{MemoryStore, Store};

/// Make `subscriber` this thread's until the guard drops.
///
/// While at most one subscriber is set, tracing asks the thread that first reaches a span or a log line
/// whether anyone wants it, and keeps the answer for every thread: a test on another thread, which
/// records nothing, would leave this subscriber blind to it. A subscriber for the whole process that
/// wants nothing yet asks to be asked again keeps tracing asking each thread on its own.
pub(crate) fn on_this_thread(subscriber: impl tracing::Subscriber + Send + Sync + 'static) -> DefaultGuard {
    static ASK_EACH_THREAD: Once = Once::new();
    ASK_EACH_THREAD.call_once(|| tracing::subscriber::set_global_default(AskEachThread).unwrap());
    tracing::subscriber::set_default(subscriber)
}

struct AskEachThread;

impl tracing::Subscriber for AskEachThread {
    fn register_callsite(&self, _: &'static tracing::Metadata<'static>) -> Interest {
        Interest::sometimes()
    }

    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        false
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, _: &tracing::Event<'_>) {}

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}

#[test]
fn a_recording_sees_what_another_thread_reached_first() {
    if !alone!(a_recording_sees_what_another_thread_reached_first) {
        return;
    }
    let store = Arc::new(MemoryStore::new(10));
    let recording = on_this_thread(tracing_subscriber::registry().with(Collector::new(Arc::clone(&store))));
    let request = || tracing::info_span!(target: "laravel::request", "request", method = "GET", path = "/first");

    std::thread::spawn(move || drop(request())).join().unwrap();
    drop(request());

    drop(recording);
    let names: Vec<String> = store.list().unwrap().into_iter().map(|trace| trace.name).collect();
    assert_eq!(names, ["GET /first"]);
}
