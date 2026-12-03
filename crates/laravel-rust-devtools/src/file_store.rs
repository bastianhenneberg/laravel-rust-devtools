//! A [`Store`] in a directory, which every process of the application shares.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::store::{Store, StoreError};
use crate::trace::{Trace, TraceId, TraceKind, TraceSummary};

/// How many traces may wait for the writer before new ones are discarded.
const BACKLOG: usize = 256;

/// How long work other than a request waits for its trace to be written.
const WAIT: Duration = Duration::from_secs(2);

/// How old a file left half-written, by a process that ended while writing it, may get.
const HALF_WRITTEN: Duration = Duration::from_secs(60);

const TRACE: &str = ".json";
const SUMMARY: &str = ".summary.json";
const TEMPORARY: &str = ".tmp";

/// A [`Store`] that keeps the most recent traces as files in a directory, so a queue worker's jobs
/// and console commands show next to the requests, and the history outlives a restart.
///
/// Each trace is a file of its own, next to a small file with its summary, named by its
/// [`TraceId`]. Every process of the application writes to the same directory without locks: a
/// file is written under a temporary name and then renamed, so a reader sees it whole or not at
/// all. The directory belongs to the store, which removes what it no longer keeps. It is created
/// readable only by its owner, and so is each file: a trace holds the application's paths and the
/// shape of its queries.
///
/// The files are written on a thread of their own. A request hands its trace over and never waits.
/// Other work, such as a console command, waits up to two seconds for its trace to be written, so
/// that a process ending right after it doesn't lose it. When more traces wait than the writer can
/// keep up with, new ones are discarded and counted in [`discarded`](Self::discarded).
///
/// The store keeps the most recent [`capacity`](Self::capacity) traces of all processes together,
/// none older than [`max_age`](Self::max_age), and no trace file larger than
/// [`max_trace_bytes`](Self::max_trace_bytes): a larger trace loses its last spans and log lines,
/// counted in [`Trace::dropped`].
///
/// ```no_run
/// use laravel_rust_devtools::{Collector, FileStore};
///
/// laravel::Application::configure().with_logging(|logging, _| {
///     logging.layer(Collector::new(FileStore::new("storage/devtools")));
/// });
/// ```
#[derive(Debug)]
pub struct FileStore {
    settings: Settings,
    writer: OnceLock<Option<SyncSender<Message>>>,
    thread: Mutex<Option<JoinHandle<()>>>,
    discarded: AtomicUsize,
}

#[derive(Debug, Clone)]
struct Settings {
    directory: PathBuf,
    capacity: usize,
    max_age: Duration,
    max_trace_bytes: usize,
}

#[derive(Debug)]
enum Message {
    Write(Box<Trace>),
    /// Answered once everything sent before it is written.
    Flush(SyncSender<()>),
}

impl FileStore {
    /// A store in `directory`, which it creates when it writes the first trace. It keeps 100
    /// traces, none older than 24 hours, and trace files up to 2 MiB.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use laravel_rust_devtools::FileStore;
    ///
    /// let store = FileStore::new("storage/devtools");
    /// assert_eq!(store.capacity(), 100);
    /// assert_eq!(store.max_age(), Duration::from_hours(24));
    /// assert_eq!(store.max_trace_bytes(), 2 * 1024 * 1024);
    /// ```
    #[must_use]
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            settings: Settings {
                directory: directory.into(),
                capacity: 100,
                max_age: Duration::from_hours(24),
                max_trace_bytes: 2 * 1024 * 1024,
            },
            writer: OnceLock::new(),
            thread: Mutex::new(None),
            discarded: AtomicUsize::new(0),
        }
    }

    /// Keep the `capacity` most recent traces, and at least one.
    ///
    /// ```
    /// use laravel_rust_devtools::FileStore;
    ///
    /// assert_eq!(FileStore::new("storage/devtools").with_capacity(500).capacity(), 500);
    /// ```
    #[must_use]
    pub fn with_capacity(mut self, capacity: usize) -> Self {
        self.settings.capacity = capacity.max(1);
        self
    }

    /// Keep no trace that started longer than `max_age` ago.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use laravel_rust_devtools::FileStore;
    ///
    /// let store = FileStore::new("storage/devtools").with_max_age(Duration::from_hours(1));
    /// assert_eq!(store.max_age(), Duration::from_hours(1));
    /// ```
    #[must_use]
    pub fn with_max_age(mut self, max_age: Duration) -> Self {
        self.settings.max_age = max_age;
        self
    }

    /// Write no trace file larger than `bytes`: a larger trace loses its last spans and log lines.
    ///
    /// ```
    /// use laravel_rust_devtools::FileStore;
    ///
    /// let store = FileStore::new("storage/devtools").with_max_trace_bytes(512 * 1024);
    /// assert_eq!(store.max_trace_bytes(), 512 * 1024);
    /// ```
    #[must_use]
    pub fn with_max_trace_bytes(mut self, bytes: usize) -> Self {
        self.settings.max_trace_bytes = bytes;
        self
    }

    /// The directory the traces are kept in.
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use laravel_rust_devtools::FileStore;
    ///
    /// assert_eq!(FileStore::new("storage/devtools").directory(), Path::new("storage/devtools"));
    /// ```
    #[must_use]
    pub fn directory(&self) -> &Path {
        &self.settings.directory
    }

    /// How many traces the store keeps.
    ///
    /// ```
    /// use laravel_rust_devtools::FileStore;
    ///
    /// assert_eq!(FileStore::new("storage/devtools").with_capacity(0).capacity(), 1);
    /// ```
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.settings.capacity
    }

    /// How old a kept trace may get.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use laravel_rust_devtools::FileStore;
    ///
    /// assert_eq!(FileStore::new("storage/devtools").max_age(), Duration::from_secs(86_400));
    /// ```
    #[must_use]
    pub fn max_age(&self) -> Duration {
        self.settings.max_age
    }

    /// The largest trace file the store writes, in bytes.
    ///
    /// ```
    /// use laravel_rust_devtools::FileStore;
    ///
    /// assert_eq!(FileStore::new("storage/devtools").max_trace_bytes(), 2 * 1024 * 1024);
    /// ```
    #[must_use]
    pub fn max_trace_bytes(&self) -> usize {
        self.settings.max_trace_bytes
    }

    /// How many traces this store discarded because the writer couldn't keep up, or couldn't be
    /// started.
    ///
    /// ```
    /// use laravel_rust_devtools::FileStore;
    ///
    /// assert_eq!(FileStore::new("storage/devtools").discarded(), 0);
    /// ```
    #[must_use]
    pub fn discarded(&self) -> usize {
        self.discarded.load(Ordering::Relaxed)
    }

    /// The writer, started on first use; `None` when the thread couldn't be started.
    fn writer(&self) -> Option<&SyncSender<Message>> {
        self.writer
            .get_or_init(|| {
                let (sender, receiver) = mpsc::sync_channel(BACKLOG);
                let settings = self.settings.clone();
                let thread = std::thread::Builder::new()
                    .name("devtools-store".to_owned())
                    .spawn(move || write_all(&settings, &receiver));
                match thread {
                    Ok(thread) => {
                        *self.thread.lock().unwrap_or_else(PoisonError::into_inner) = Some(thread);
                        Some(sender)
                    }
                    Err(error) => {
                        tracing::warn!(%error, "the devtools history's writer couldn't be started");
                        None
                    }
                }
            })
            .as_ref()
    }

    /// Wait until what this store was handed so far is written, so it reads its own writes.
    fn flush(&self) {
        let Some(Some(writer)) = self.writer.get() else {
            return;
        };
        let (done, written) = mpsc::sync_channel(1);
        if writer.try_send(Message::Flush(done)).is_ok() {
            let _ = written.recv_timeout(WAIT);
        }
    }

    fn ids(&self) -> Result<Vec<TraceId>, StoreError> {
        let oldest = oldest_kept(self.settings.max_age);
        let mut ids: Vec<TraceId> = files(&self.settings.directory)?
            .into_iter()
            .filter_map(|file| match file {
                File::Summary(id) if id.millis() >= oldest => Some(id),
                _ => None,
            })
            .collect();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        ids.truncate(self.settings.capacity);

        Ok(ids)
    }
}

impl Store for FileStore {
    fn put(&self, trace: Trace) {
        let wait = trace.kind != TraceKind::Request;
        let Some(writer) = self.writer() else {
            self.discarded.fetch_add(1, Ordering::Relaxed);
            return;
        };
        match writer.try_send(Message::Write(Box::new(trace))) {
            Ok(()) if wait => self.flush(),
            Ok(()) => {}
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                self.discarded.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    fn list(&self) -> Result<Vec<TraceSummary>, StoreError> {
        self.flush();
        let directory = &self.settings.directory;

        // A summary removed by another process since the directory was read, or not readable, is
        // left out of the list rather than failing it.
        Ok(self
            .ids()?
            .into_iter()
            .filter_map(|id| fs::read(directory.join(format!("{id}{SUMMARY}"))).ok())
            .filter_map(|json| serde_json::from_slice(&json).ok())
            .collect())
    }

    fn get(&self, id: TraceId) -> Result<Option<Trace>, StoreError> {
        self.flush();
        if !self.ids()?.contains(&id) {
            return Ok(None);
        }
        match fs::read(self.settings.directory.join(format!("{id}{TRACE}"))) {
            Ok(json) => Ok(Some(serde_json::from_slice(&json)?)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn clear(&self) -> Result<(), StoreError> {
        self.flush();
        for file in files(&self.settings.directory)? {
            remove(&self.settings.directory.join(file.name()))?;
        }
        Ok(())
    }
}

impl Drop for FileStore {
    /// Writes what is still waiting before the store goes.
    fn drop(&mut self) {
        drop(self.writer.take());
        if let Some(thread) = self.thread.get_mut().unwrap_or_else(PoisonError::into_inner).take() {
            let _ = thread.join();
        }
    }
}

/// The writer thread: writes each trace and then removes what the store no longer keeps.
fn write_all(settings: &Settings, receiver: &Receiver<Message>) {
    loop {
        match receiver.recv_timeout(Duration::from_hours(1)) {
            Ok(Message::Write(trace)) => {
                if let Err(error) = write(settings, *trace).and_then(|()| prune(settings)) {
                    tracing::warn!(%error, directory = %settings.directory.display(), "a trace couldn't be written to the devtools history");
                }
            }
            Ok(Message::Flush(done)) => {
                let _ = done.try_send(());
            }
            // A quiet hour: traces still age out of the history.
            Err(RecvTimeoutError::Timeout) => {
                let _ = prune(settings);
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn write(settings: &Settings, mut trace: Trace) -> Result<(), StoreError> {
    let json = fit(&mut trace, settings.max_trace_bytes)?;
    let summary = serde_json::to_vec(&trace.summary())?;
    create_directory(&settings.directory)?;

    // The summary is what lists the trace, so it appears last and its trace is there to read.
    let id = trace.id;
    write_whole(&settings.directory, &format!("{id}{TRACE}"), &json)?;
    write_whole(&settings.directory, &format!("{id}{SUMMARY}"), &summary)
}

/// The trace as JSON of at most `max` bytes: when it's larger, its later spans and log lines are
/// left out, halving them until it fits, and counted in [`Trace::dropped`].
fn fit(trace: &mut Trace, max: usize) -> Result<Vec<u8>, StoreError> {
    let parents: Vec<Option<usize>> = trace.spans.iter().map(|span| span.parent).collect();
    loop {
        let json = serde_json::to_vec(trace)?;
        if json.len() <= max || (trace.spans.is_empty() && trace.logs.is_empty()) {
            return Ok(json);
        }
        let (spans, logs) = (trace.spans.len() / 2, trace.logs.len() / 2);
        trace.dropped.spans += trace.spans.len() - spans;
        trace.dropped.logs += trace.logs.len() - logs;
        trace.spans.truncate(spans);
        trace.logs.truncate(logs);

        // A span starts after the span around it, so what is left keeps its parents. A line in a
        // span that was left out moves to the nearest kept span around it.
        for log in &mut trace.logs {
            while let Some(span) = log.span.filter(|&span| span >= spans) {
                log.span = parents.get(span).copied().flatten();
            }
        }
    }
}

/// Write `bytes` to `name` in `directory` under a temporary name first, then rename it, so that no
/// reader sees it half-written.
fn write_whole(directory: &Path, name: &str, bytes: &[u8]) -> Result<(), StoreError> {
    let temporary = directory.join(format!(".{name}.{}{TEMPORARY}", std::process::id()));
    let result = owner_only_file(&temporary)
        .and_then(|mut file| file.write_all(bytes))
        .and_then(|()| fs::rename(&temporary, directory.join(name)));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }

    Ok(result?)
}

/// Remove the traces beyond the capacity, those too old, and files left half-written.
fn prune(settings: &Settings) -> Result<(), StoreError> {
    let oldest = oldest_kept(settings.max_age);
    let half_written = oldest_kept(HALF_WRITTEN);
    let files = files(&settings.directory)?;

    let mut ids: Vec<TraceId> = files
        .iter()
        .filter_map(|file| match file {
            File::Trace(id) | File::Summary(id) => Some(*id),
            File::Temporary(..) => None,
        })
        .collect();
    ids.sort_unstable_by(|a, b| b.cmp(a));
    ids.dedup();
    let kept: Vec<TraceId> = ids
        .into_iter()
        .filter(|id| id.millis() >= oldest)
        .take(settings.capacity)
        .collect();

    // A summary goes before its trace, so a reader never lists a trace that's gone.
    let mut gone: Vec<&File> = files
        .iter()
        .filter(|file| match file {
            File::Trace(id) | File::Summary(id) => kept.binary_search_by(|kept| id.cmp(kept)).is_err(),
            File::Temporary(id, _) => id.millis() < half_written,
        })
        .collect();
    gone.sort_by_key(|file| !matches!(file, File::Summary(_)));
    for file in gone {
        remove(&settings.directory.join(file.name()))?;
    }

    Ok(())
}

/// A file of the store's, by its name.
#[derive(Debug)]
enum File {
    Trace(TraceId),
    Summary(TraceId),
    /// A file being written, or left half-written, with its name.
    Temporary(TraceId, String),
}

impl File {
    fn parse(name: &str) -> Option<Self> {
        if let Some(rest) = name.strip_prefix('.')
            && let Some(rest) = rest.strip_suffix(TEMPORARY)
        {
            let id = rest.get(..32)?.parse().ok()?;
            return Some(Self::Temporary(id, name.to_owned()));
        }
        if let Some(id) = name.strip_suffix(SUMMARY) {
            return id.parse().ok().map(Self::Summary);
        }
        name.strip_suffix(TRACE)?.parse().ok().map(Self::Trace)
    }

    fn name(&self) -> String {
        match self {
            Self::Trace(id) => format!("{id}{TRACE}"),
            Self::Summary(id) => format!("{id}{SUMMARY}"),
            Self::Temporary(_, name) => name.clone(),
        }
    }
}

/// The store's files in `directory`; none when it doesn't exist yet. Other files are left alone.
fn files(directory: &Path) -> Result<Vec<File>, StoreError> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut files = Vec::new();
    for entry in entries {
        if let Some(file) = entry?.file_name().to_str().and_then(File::parse) {
            files.push(file);
        }
    }

    Ok(files)
}

/// Remove `path`, which another process may have removed already.
fn remove(path: &Path) -> Result<(), StoreError> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

/// The milliseconds since the Unix epoch at which a trace that started `max_age` ago started.
fn oldest_kept(max_age: Duration) -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    u64::try_from(now.saturating_sub(max_age).as_millis()).unwrap_or(u64::MAX)
}

#[cfg(unix)]
fn create_directory(directory: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt as _;

    if let Some(parent) = directory.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    match fs::DirBuilder::new().mode(0o700).create(directory) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
        _ => Ok(()),
    }
}

#[cfg(not(unix))]
fn create_directory(directory: &Path) -> io::Result<()> {
    fs::create_dir_all(directory)
}

#[cfg(unix)]
fn owner_only_file(path: &Path) -> io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt as _;

    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(unix))]
fn owner_only_file(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new().write(true).create_new(true).open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::{Dropped, Fields, Level, LogRecord, SpanKind, SpanRecord};

    /// An empty directory of the test's own, removed when the test ends, also when it fails.
    struct Directory(PathBuf);

    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    impl std::ops::Deref for Directory {
        type Target = Path;

        fn deref(&self) -> &Path {
            &self.0
        }
    }

    fn directory(name: &str) -> Directory {
        let directory = std::env::temp_dir().join(format!("laravel-rust-devtools-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        Directory(directory)
    }

    /// The ID of a trace that started `ago`, the `n`th of its millisecond.
    fn id(ago: Duration, n: u32) -> TraceId {
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .checked_sub(ago)
            .unwrap();
        format!("{:012x}{:020x}", started.as_millis(), n).parse().unwrap()
    }

    fn trace(id: TraceId, name: &str) -> Trace {
        Trace {
            id,
            kind: TraceKind::Job,
            name: name.to_owned(),
            // Whole milliseconds, as the JSON keeps them.
            started_at: UNIX_EPOCH + Duration::from_millis(id.millis()),
            duration: Duration::from_millis(1),
            status: None,
            failed: false,
            fields: Fields::new(),
            spans: Vec::new(),
            logs: Vec::new(),
            dropped: Dropped::default(),
        }
    }

    fn names(store: &FileStore) -> Vec<String> {
        store.list().unwrap().into_iter().map(|summary| summary.name).collect()
    }

    fn file_names(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_history_outlives_the_store() {
        let directory = directory("restart");
        let wanted = trace(id(Duration::ZERO, 1), "first");
        let store = FileStore::new(&*directory);
        store.put(wanted.clone());
        // A request doesn't wait for its trace to be written: dropping the store writes it.
        let mut second = trace(id(Duration::ZERO, 2), "second");
        second.kind = TraceKind::Request;
        store.put(second);
        drop(store);

        let store = FileStore::new(&*directory);
        assert_eq!(names(&store), ["second", "first"]);
        assert_eq!(store.get(wanted.id).unwrap(), Some(wanted));
        assert_eq!(store.get(id(Duration::ZERO, 3)).unwrap(), None);
    }

    #[test]
    fn work_other_than_a_request_waits_until_its_trace_is_written() {
        let directory = directory("wait");
        let store = FileStore::new(&*directory);
        let job = id(Duration::ZERO, 1);
        store.put(trace(job, "job"));

        // Read from the disk without the store, which would wait for its writer first.
        assert_eq!(
            file_names(&directory),
            [format!("{job}.json"), format!("{job}.summary.json")]
        );
        drop(store);
    }

    #[test]
    fn a_store_reads_what_it_was_just_handed() {
        let directory = directory("own-writes");
        let store = FileStore::new(&*directory);
        let mut request = trace(id(Duration::ZERO, 1), "GET /");
        request.kind = TraceKind::Request;
        store.put(request);

        assert_eq!(names(&store), ["GET /"]);
        drop(store);
    }

    #[test]
    fn a_full_store_removes_the_oldest() {
        let directory = directory("capacity");
        let store = FileStore::new(&*directory).with_capacity(2);
        let ids: Vec<TraceId> = (1..=3).map(|n| id(Duration::ZERO, n)).collect();
        for (n, id) in ids.iter().enumerate() {
            store.put(trace(*id, &format!("job {}", n + 1)));
        }

        assert_eq!(names(&store), ["job 3", "job 2"]);
        assert_eq!(store.get(ids[0]).unwrap(), None);
        assert!(store.get(ids[1]).unwrap().is_some());
        assert_eq!(file_names(&directory).len(), 4, "{:?}", file_names(&directory));
        drop(store);
    }

    #[test]
    fn traces_older_than_the_max_age_are_removed() {
        let directory = directory("age");
        let old = id(Duration::from_hours(2), 1);
        let kept_longer = FileStore::new(&*directory);
        kept_longer.put(trace(old, "old"));
        drop(kept_longer);

        // A trace that started before the max age isn't listed, and is gone once the store writes.
        let store = FileStore::new(&*directory).with_max_age(Duration::from_hours(1));
        assert_eq!(names(&store), Vec::<String>::new());
        assert_eq!(store.get(old).unwrap(), None);
        assert_eq!(file_names(&directory).len(), 2, "{:?}", file_names(&directory));
        store.put(trace(id(Duration::ZERO, 2), "new"));

        assert_eq!(names(&store), ["new"]);
        assert_eq!(file_names(&directory).len(), 2, "{:?}", file_names(&directory));
        drop(store);
    }

    #[test]
    fn a_trace_too_large_loses_its_last_spans_and_lines() {
        let directory = directory("large");
        let store = FileStore::new(&*directory).with_max_trace_bytes(64 * 1024);
        let mut large = trace(id(Duration::ZERO, 1), "large");
        for n in 0..1_000_usize {
            large.spans.push(SpanRecord {
                parent: n.checked_sub(1),
                kind: SpanKind::Other,
                name: format!("span {n}"),
                target: "app".to_owned(),
                start: Duration::ZERO,
                duration: None,
                failed: false,
                fields: Fields::from([("text".to_owned(), "x".repeat(100).into())]),
            });
            large.logs.push(LogRecord {
                at: Duration::ZERO,
                level: Level::Info,
                target: "app".to_owned(),
                message: "y".repeat(100),
                span: Some(n),
                fields: Fields::new(),
            });
        }
        let id = large.id;
        store.put(large);

        let kept = store.get(id).unwrap().unwrap();
        let size = fs::metadata(directory.join(format!("{}.json", kept.id))).unwrap().len();
        assert!(size <= 64 * 1024, "{size}");
        assert!(
            !kept.spans.is_empty() && kept.spans.len() < 1_000,
            "{}",
            kept.spans.len()
        );
        assert_eq!(kept.dropped.spans, 1_000 - kept.spans.len());
        assert_eq!(kept.dropped.logs, 1_000 - kept.logs.len());
        assert!(
            kept.logs
                .iter()
                .all(|log| log.span.is_some_and(|span| span < kept.spans.len()))
        );
        assert_eq!(store.list().unwrap()[0].logs, kept.logs.len());
        drop(store);
    }

    #[test]
    fn broken_and_foreign_files_are_left_out_and_left_alone() {
        let directory = directory("broken");
        let store = FileStore::new(&*directory);
        let broken = id(Duration::ZERO, 1);
        store.put(trace(broken, "broken"));
        store.put(trace(id(Duration::ZERO, 2), "fine"));
        fs::write(directory.join(format!("{broken}.json")), "{").unwrap();
        fs::write(directory.join(format!("{}.summary.json", id(Duration::ZERO, 3))), "{").unwrap();
        fs::write(directory.join("README.md"), "mine").unwrap();

        assert_eq!(names(&store), ["fine", "broken"]);
        assert!(matches!(store.get(broken), Err(StoreError::Json(_))));
        store.clear().unwrap();

        assert_eq!(names(&store), Vec::<String>::new());
        assert_eq!(file_names(&directory), ["README.md"]);
        drop(store);
    }

    #[test]
    fn a_missing_directory_is_an_empty_history() {
        let directory = directory("missing");
        let store = FileStore::new(&*directory);

        assert_eq!(names(&store), Vec::<String>::new());
        store.clear().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_read_the_history() {
        use std::os::unix::fs::PermissionsExt as _;

        let directory = directory("permissions");
        let store = FileStore::new(directory.join("devtools"));
        store.put(trace(id(Duration::ZERO, 1), "job"));
        drop(store);

        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&directory.join("devtools")), 0o700);
        for name in file_names(&directory.join("devtools")) {
            assert_eq!(mode(&directory.join("devtools").join(&name)), 0o600, "{name}");
        }
    }
}
