//! A field whose `Debug` writes a log line while the collector records it. The line reaches the
//! collector on the same thread, in the middle of the recording: under the process's subscriber,
//! which has no guard against that, the collector must not hold the trace's lock while it formats.

use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use tracing::field;
use tracing_subscriber::layer::SubscriberExt;

use crate::collector::Collector;
use crate::harness::alone;
use crate::store::{MemoryStore, Store};
use crate::trace::Trace;

struct Noisy;

impl std::fmt::Debug for Noisy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        tracing::debug!("formatting");
        f.write_str("noisy")
    }
}

/// Run `work` on a thread of its own under the process's subscriber, and the one trace it left.
/// Fails instead of hanging when the thread doesn't come back.
fn record(work: impl FnOnce() + Send + 'static) -> Trace {
    let store = Arc::new(MemoryStore::new(10));
    tracing::subscriber::set_global_default(tracing_subscriber::registry().with(Collector::new(Arc::clone(&store))))
        .unwrap();

    let (done, finished) = mpsc::channel();
    std::thread::spawn(move || {
        work();
        done.send(()).unwrap();
    });
    assert!(
        finished.recv_timeout(Duration::from_secs(5)).is_ok(),
        "the thread hangs on the collector's lock"
    );

    let [summary] = store.list().unwrap().try_into().unwrap();
    store.get(summary.id).unwrap().unwrap()
}

fn messages(trace: &Trace) -> Vec<&str> {
    trace.logs.iter().map(|log| log.message.as_str()).collect()
}

#[test]
fn a_span_opened_with_a_field_that_logs() {
    if !alone!(a_span_opened_with_a_field_that_logs) {
        return;
    }

    let trace = record(|| {
        let request = tracing::info_span!(target: "laravel::request", "request", method = "GET", path = "/import");
        request.in_scope(|| {
            let _import = tracing::info_span!("import", thing = ?Noisy);
        });
    });

    let [import] = trace.spans.as_slice() else {
        panic!("{:?}", trace.spans)
    };
    assert_eq!(import.name, "import");
    assert_eq!(import.fields["thing"], "noisy");
    assert_eq!(messages(&trace), ["formatting"]);
}

#[test]
fn a_field_recorded_later_that_logs() {
    if !alone!(a_field_recorded_later_that_logs) {
        return;
    }

    let trace = record(|| {
        let request = tracing::info_span!(
            target: "laravel::request",
            "request",
            method = "GET",
            path = "/import",
            thing = field::Empty
        );
        request.in_scope(|| {
            request.record("thing", field::debug(&Noisy));
            let import = tracing::info_span!("import", thing = field::Empty);
            import.in_scope(|| import.record("thing", field::debug(&Noisy)));
        });
    });

    assert_eq!(trace.fields["thing"], "noisy");
    let [import] = trace.spans.as_slice() else {
        panic!("{:?}", trace.spans)
    };
    assert_eq!(import.fields["thing"], "noisy");
    assert_eq!(messages(&trace), ["formatting", "formatting"]);
}
