//! A [`Store`] in a directory, which every process of the application shares.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write as _};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use tokio::runtime::{Handle, RuntimeFlavor};

use crate::store::{Store, StoreError};
use crate::trace::{Trace, TraceId, TraceSummary};

/// How many traces may wait for the writer before new ones are discarded.
const BACKLOG: usize = 256;

/// How long the store waits for its writer: a console command for its trace, a read for what the
/// store was handed before, a dropped store for what is still waiting.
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
/// shape of its queries. A directory that already exists keeps its permissions; its files are
/// still readable only by their owner, but anyone who can list the directory sees the traces' IDs.
///
/// The files are written on a thread of their own. Requests, jobs, workflows and ticks hand their
/// trace over and never wait: they run inside a server or a queue worker, which goes on. A console
/// command or a task run by `schedule:run` ends its process, so it waits up to two seconds for its
/// trace to be written once it is handed over; on a multi-threaded runtime, the thread's other tasks
/// run on meanwhile. That happens when the work's span closes, which a
/// database library can delay until after the work has returned: a driver's worker thread may let go
/// of a query's span only after the query's caller has moved on. A process that ends right after its
/// work may then, rarely, lose that work's trace. When more traces wait than the writer can keep up
/// with, new ones are discarded, and the log says so once for each reason.
///
/// [`list`](Store::list), [`get`](Store::get) and [`clear`](Store::clear) first wait, up to two
/// seconds, for what this store was handed to be written, and then read the directory: they block,
/// so an async handler calls them through `laravel::task::spawn_blocking`.
///
/// A process that ends without dropping the store, such as a server stopped with Ctrl+C, loses the
/// requests' traces still waiting to be written. Dropping the store writes them, waiting up to two
/// seconds.
///
/// The store keeps the most recent traces of all processes together, 100 by default, none older
/// than 24 hours. A trace whose file would be larger than 2 MiB keeps the beginning of the work:
/// its later spans and log lines are left out and counted in [`Trace::dropped`], while the summary
/// in the list still counts all its queries and lines. The work's own fields are kept whole, so a limit smaller than
/// them is exceeded by that much.
#[derive(Debug)]
pub(crate) struct FileStore {
    settings: Settings,
    writer: OnceLock<Option<SyncSender<Message>>>,
    /// The writer thread, and what tells it ended.
    thread: Mutex<Option<(JoinHandle<()>, Receiver<()>)>>,
    discarded: AtomicUsize,
    /// Whether the log has said a trace was discarded, for each [`Discard`].
    warned: [AtomicBool; 2],
    /// Traces handed to the writer and not yet written.
    waiting: Arc<AtomicUsize>,
}

#[derive(Debug, Clone)]
struct Settings {
    directory: PathBuf,
    capacity: usize,
    max_age: Duration,
    max_trace_bytes: usize,
}

/// Why a trace was discarded. The log says each once a store, so that no trace is lost unnoticed and
/// a writer that can't keep up doesn't flood the log.
#[derive(Debug, Clone, Copy)]
enum Discard {
    /// `BACKLOG` traces already wait for the writer.
    Backlog,
    /// The writer thread has ended.
    Stopped,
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
    #[must_use]
    pub(crate) fn new(directory: impl Into<PathBuf>) -> Self {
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
            warned: [AtomicBool::new(false), AtomicBool::new(false)],
            waiting: Arc::default(),
        }
    }

    /// The writer, started on first use; `None` when the thread couldn't be started.
    fn writer(&self) -> Option<&SyncSender<Message>> {
        self.writer
            .get_or_init(|| {
                let (sender, receiver) = mpsc::sync_channel(BACKLOG);
                let (ending, ended) = mpsc::channel::<()>();
                let settings = self.settings.clone();
                let waiting = Arc::clone(&self.waiting);
                let thread = std::thread::Builder::new()
                    .name("devtools-store".to_owned())
                    .spawn(move || {
                        let _ending = ending;
                        write_all(&settings, &receiver, &waiting);
                    });
                match thread {
                    Ok(thread) => {
                        *self.thread.lock().unwrap_or_else(PoisonError::into_inner) = Some((thread, ended));
                        Some(sender)
                    }
                    Err(error) => {
                        tracing::warn!(
                            error = &error as &dyn std::error::Error,
                            "the devtools history's writer couldn't be started"
                        );
                        None
                    }
                }
            })
            .as_ref()
    }

    /// Count a trace that won't be written, and say why the first time it happens for `reason`.
    fn discard(&self, reason: Discard) {
        self.discarded.fetch_add(1, Ordering::Relaxed);
        if self.warned[reason as usize].swap(true, Ordering::Relaxed) {
            return;
        }
        let directory = self.settings.directory.display();
        match reason {
            Discard::Backlog => tracing::warn!(
                waiting = BACKLOG,
                %directory,
                "traces are being discarded: the devtools history's writer can't keep up"
            ),
            Discard::Stopped => tracing::warn!(
                %directory,
                "traces are being discarded: the devtools history's writer has stopped"
            ),
        }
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

    /// [`flush`](Self::flush), without holding up the runtime's other work: `schedule:run` runs its
    /// tasks side by side on the multi-threaded runtime `Application::run` starts, whose worker
    /// hands its other tasks to another thread while it waits. A current-thread runtime, as the
    /// application's tests run on, has no other thread to hand them to, and neither has code outside
    /// any runtime: there it waits in place.
    ///
    /// Whether this thread is a worker of the multi-threaded runtime, Tokio tells only inside
    /// `block_in_place`: a current-thread runtime that entered such a runtime's handle reports it as
    /// the current one, yet `block_in_place` refuses there, with a panic, before it runs anything.
    /// Then this waits in place too, and the process goes on; the panic hook still prints Tokio's
    /// message once. A build with `panic = "abort"` can't catch it, but debug builds, the only ones
    /// with the developer tools, unwind.
    fn flush_beside_the_runtime(&self) {
        let multi_threaded = matches!(
            Handle::try_current().map(|runtime| runtime.runtime_flavor()),
            Ok(RuntimeFlavor::MultiThread)
        );
        let beside = multi_threaded
            && panic::catch_unwind(AssertUnwindSafe(|| tokio::task::block_in_place(|| self.flush()))).is_ok();
        if !beside {
            self.flush();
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

    /// The file of the trace `id` that ends in `suffix`, once the writes before have landed:
    /// `None` for a trace the history no longer keeps, and for a file that isn't a `T`.
    fn read<T: DeserializeOwned>(&self, id: TraceId, suffix: &str) -> Result<Option<T>, StoreError> {
        self.flush();
        if !self.ids()?.contains(&id) {
            return Ok(None);
        }
        match fs::read(self.settings.directory.join(format!("{id}{suffix}"))) {
            Ok(json) => Ok(serde_json::from_slice(&json).ok()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}

impl Store for FileStore {
    fn put(&self, trace: Trace) {
        let wait = trace.kind.ends_its_process();
        let Some(writer) = self.writer() else {
            self.discarded.fetch_add(1, Ordering::Relaxed);
            return;
        };
        // Counted before it is sent, so the writer never counts it down first.
        self.waiting.fetch_add(1, Ordering::Relaxed);
        match writer.try_send(Message::Write(Box::new(trace))) {
            Ok(()) if wait => self.flush_beside_the_runtime(),
            Ok(()) => {}
            Err(error) => {
                self.waiting.fetch_sub(1, Ordering::Relaxed);
                self.discard(match error {
                    TrySendError::Full(_) => Discard::Backlog,
                    TrySendError::Disconnected(_) => Discard::Stopped,
                });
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
        self.read(id, TRACE)
    }

    fn summary(&self, id: TraceId) -> Result<Option<TraceSummary>, StoreError> {
        self.read(id, SUMMARY)
    }

    fn clear(&self) -> Result<(), StoreError> {
        self.flush();
        let directory = &self.settings.directory;
        let files = files(directory)?;
        let summaries: BTreeSet<TraceId> = files
            .iter()
            .filter_map(|file| match file {
                File::Summary(id) => Some(*id),
                _ => None,
            })
            .collect();
        // Another process may be writing a trace right now, its trace and then its summary; what it
        // wrote so far stays, or its summary would list a trace that is gone.
        let mut gone: Vec<&File> = files
            .iter()
            .filter(|file| match file {
                File::Summary(_) => true,
                File::Trace(id) => summaries.contains(id) || half_written(&directory.join(file.name())),
                File::Temporary(name) => half_written(&directory.join(name)),
            })
            .collect();
        remove_all(directory, &mut gone)
    }
}

impl Drop for FileStore {
    /// Writes what is still waiting before the store goes, for up to two seconds; the writer
    /// finishes the rest on its own while the process runs, and says how many it had left.
    fn drop(&mut self) {
        drop(self.writer.take());
        let Some((thread, ended)) = self.thread.get_mut().unwrap_or_else(PoisonError::into_inner).take() else {
            return;
        };
        if ended.recv_timeout(WAIT) == Err(RecvTimeoutError::Disconnected) {
            let _ = thread.join();
        } else {
            let waiting = self.waiting.load(Ordering::Relaxed);
            tracing::warn!(
                waiting,
                "the devtools history is still being written; traces still waiting are lost if the process ends now"
            );
        }
    }
}

/// The writer thread: writes each trace and then removes what the store no longer keeps.
fn write_all(settings: &Settings, receiver: &Receiver<Message>, waiting: &AtomicUsize) {
    let directory = settings.directory.display();
    loop {
        match receiver.recv_timeout(Duration::from_hours(1)) {
            Ok(Message::Write(trace)) => {
                let written = write(settings, *trace);
                waiting.fetch_sub(1, Ordering::Relaxed);
                match written {
                    Ok(()) => prune_or_warn(settings),
                    Err(error) => {
                        tracing::warn!(
                            error = &error as &dyn std::error::Error,
                            %directory,
                            "a trace couldn't be written to the devtools history"
                        );
                    }
                }
            }
            Ok(Message::Flush(done)) => {
                let _ = done.try_send(());
            }
            // A quiet hour: traces still age out of the history.
            Err(RecvTimeoutError::Timeout) => prune_or_warn(settings),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn prune_or_warn(settings: &Settings) {
    if let Err(error) = prune(settings) {
        let directory = settings.directory.display();
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            %directory,
            "old traces couldn't be removed from the devtools history"
        );
    }
}

fn write(settings: &Settings, mut trace: Trace) -> Result<(), StoreError> {
    // The summary counts the queries and lines of the whole work, also those the file leaves out.
    let summary = serde_json::to_vec(&trace.summary())?;
    let json = fit(&mut trace, settings.max_trace_bytes)?;
    create_directory(&settings.directory)?;

    // The summary is what lists the trace, so it appears last and its trace is there to read.
    let id = trace.id;
    write_whole(&settings.directory, &format!("{id}{TRACE}"), &json)?;
    write_whole(&settings.directory, &format!("{id}{SUMMARY}"), &summary)
}

/// The trace as JSON of at most `max` bytes: when it's larger, it keeps the beginning of the work,
/// its spans and log lines in the order they happened until they no longer fit, and counts the
/// rest in [`Trace::dropped`]. The work's own fields are kept whole.
fn fit(trace: &mut Trace, max: usize) -> Result<Vec<u8>, StoreError> {
    if size(trace, max)?.is_some() {
        return Ok(serde_json::to_vec(trace)?);
    }
    let parents: Vec<Option<usize>> = trace.spans.iter().map(|span| span.parent).collect();
    let dropped = trace.dropped;
    let (spans, logs) = (std::mem::take(&mut trace.spans), std::mem::take(&mut trace.logs));
    let (all_spans, all_logs) = (spans.len(), logs.len());

    // Each span and line is measured once, and every measure is at least what it ends up taking:
    // the trace without them counts the most it could drop, each one counts its comma, and a line
    // has room for its span to become `null`. So what is kept fits without measuring again.
    trace.dropped.spans = dropped.spans.saturating_add(all_spans);
    trace.dropped.logs = dropped.logs.saturating_add(all_logs);
    let mut room = size(trace, max)?.map_or(0, |bare| max - bare);
    let (mut kept_spans, mut kept_logs) = (0, 0);
    loop {
        let span_next = match (spans.get(kept_spans), logs.get(kept_logs)) {
            (Some(span), Some(log)) => span.start <= log.at,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => break,
        };
        let next = match (span_next, spans.get(kept_spans), logs.get(kept_logs)) {
            (true, Some(span), _) => size(span, room)?.map(|size| size + 1),
            (false, _, Some(log)) => size(log, room)?.map(|size| size + ",null".len()),
            _ => None,
        };
        let Some(left) = next.and_then(|next| room.checked_sub(next)) else {
            break;
        };
        room = left;
        if span_next {
            kept_spans += 1;
        } else {
            kept_logs += 1;
        }
    }
    trace.spans = spans;
    trace.logs = logs;

    trace.spans.truncate(kept_spans);
    trace.logs.truncate(kept_logs);
    trace.dropped.spans = dropped.spans.saturating_add(all_spans - kept_spans);
    trace.dropped.logs = dropped.logs.saturating_add(all_logs - kept_logs);
    move_lines_to_kept_spans(trace, &parents);

    Ok(serde_json::to_vec(trace)?)
}

/// Move each line in a span that was left out to the nearest kept span around it. A span starts
/// after the span around it; a parent that doesn't is not followed, so no input loops.
fn move_lines_to_kept_spans(trace: &mut Trace, parents: &[Option<usize>]) {
    let spans = trace.spans.len();
    for log in &mut trace.logs {
        while let Some(span) = log.span.filter(|&span| span >= spans) {
            log.span = parents.get(span).copied().flatten().filter(|&parent| parent < span);
        }
    }
}

/// How many bytes `value` takes as JSON, if no more than `max`, without writing it anywhere. It
/// stops counting past `max`, so a large value costs about `max` bytes of work, plus its longest
/// string: `serde_json` reads a string whole before it writes any of it.
fn size(value: &impl serde::Serialize, max: usize) -> Result<Option<usize>, serde_json::Error> {
    struct Counted {
        bytes: usize,
        max: usize,
    }

    impl io::Write for Counted {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.bytes += buf.len();
            if self.bytes > self.max {
                return Err(io::ErrorKind::FileTooLarge.into());
            }
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let mut counted = Counted { bytes: 0, max };
    match serde_json::to_writer(&mut counted, value) {
        Ok(()) => Ok(Some(counted.bytes)),
        Err(_) if counted.bytes > max => Ok(None),
        Err(error) => Err(error),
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
    let files = files(&settings.directory)?;

    let mut ids: Vec<TraceId> = files
        .iter()
        .filter_map(|file| match file {
            File::Trace(id) | File::Summary(id) => Some(*id),
            File::Temporary(_) => None,
        })
        .collect();
    ids.sort_unstable_by(|a, b| b.cmp(a));
    ids.dedup();
    let kept: Vec<TraceId> = ids
        .into_iter()
        .filter(|id| id.millis() >= oldest)
        .take(settings.capacity)
        .collect();

    let mut gone: Vec<&File> = files
        .iter()
        .filter(|file| match file {
            File::Trace(id) | File::Summary(id) => kept.binary_search_by(|kept| id.cmp(kept)).is_err(),
            File::Temporary(name) => half_written(&settings.directory.join(name)),
        })
        .collect();
    remove_all(&settings.directory, &mut gone)
}

/// Remove `files`, each summary before its trace, so a reader never lists a trace that's gone.
/// One that can't be removed doesn't keep the others: the first error is returned at the end.
fn remove_all(directory: &Path, files: &mut [&File]) -> Result<(), StoreError> {
    files.sort_by_key(|file| (!matches!(file, File::Summary(_)), file.name()));
    let mut first_error = None;
    for file in files {
        if let Err(error) = remove(&directory.join(file.name())) {
            first_error.get_or_insert(error);
        }
    }

    first_error.map_or(Ok(()), Err)
}

/// Whether the temporary file at `path` was left half-written by a process that ended while
/// writing it. A file is judged by when it was last written to: work that ran long writes its
/// trace under a name as old as the work.
fn half_written(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .and_then(|metadata| metadata.modified())
        .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age > HALF_WRITTEN))
}

/// A file of the store's, by its name.
#[derive(Debug)]
enum File {
    Trace(TraceId),
    Summary(TraceId),
    /// A file being written, or left half-written, by its name.
    Temporary(String),
}

impl File {
    /// The file named `name`, when it is one the store writes: `<id>.json`, `<id>.summary.json`, or, while one of
    /// them is written, `.<id>.json.<pid>.tmp` or `.<id>.summary.json.<pid>.tmp`, the ID in lowercase hexadecimal
    /// digits as [`TraceId`] shows it, the process ID in decimal digits without a leading zero. Any other name is
    /// another's, which the store leaves alone.
    fn parse(name: &str) -> Option<Self> {
        if let Some(rest) = name.strip_prefix('.') {
            let (written, pid) = rest.strip_suffix(TEMPORARY)?.rsplit_once('.')?;
            if pid.is_empty() || pid.starts_with('0') || !pid.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            Self::parse_written(written)?;
            return Some(Self::Temporary(name.to_owned()));
        }
        Self::parse_written(name)
    }

    fn parse_written(name: &str) -> Option<Self> {
        if let Some(id) = name.strip_suffix(SUMMARY) {
            return trace_id(id).map(Self::Summary);
        }
        name.strip_suffix(TRACE).and_then(trace_id).map(Self::Trace)
    }

    fn name(&self) -> String {
        match self {
            Self::Trace(id) => format!("{id}{TRACE}"),
            Self::Summary(id) => format!("{id}{SUMMARY}"),
            Self::Temporary(name) => name.clone(),
        }
    }
}

/// The ID a file of the store's is named by: 32 lowercase hexadecimal digits, as [`TraceId`] shows it.
fn trace_id(name: &str) -> Option<TraceId> {
    let lowercase = name.len() == 32 && name.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    if !lowercase {
        return None;
    }
    name.parse().ok()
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

    use crate::trace::{Dropped, Fields, Level, LogRecord, SpanKind, SpanRecord, SpanState, TraceKind};

    impl FileStore {
        /// Keep the `capacity` most recent traces, and at least one.
        #[must_use]
        pub(crate) fn with_capacity(mut self, capacity: usize) -> Self {
            self.settings.capacity = capacity.max(1);
            self
        }

        /// Keep no trace that started longer than `max_age` ago.
        #[must_use]
        pub(crate) fn with_max_age(mut self, max_age: Duration) -> Self {
            self.settings.max_age = max_age;
            self
        }

        /// Keep trace files to `bytes`: a larger trace loses its later spans and log lines. The work's
        /// own fields are kept whole, so a file is larger when they alone are.
        #[must_use]
        pub(crate) fn with_max_trace_bytes(mut self, bytes: usize) -> Self {
            self.settings.max_trace_bytes = bytes;
            self
        }

        /// How many traces this store discarded because the writer couldn't keep up, or couldn't be
        /// started.
        #[must_use]
        pub(crate) fn discarded(&self) -> usize {
            self.discarded.load(Ordering::Relaxed)
        }
    }

    #[derive(Clone, Default)]
    struct Captured(Arc<Mutex<Vec<u8>>>);

    impl io::Write for Captured {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_discarded_trace_is_told_once_for_each_reason() {
        let captured = Captured::default();
        let writer = captured.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let store = FileStore::new("storage/devtools");

        let recording = crate::tests::recording::on_this_thread(subscriber);
        for reason in [Discard::Backlog, Discard::Stopped, Discard::Backlog, Discard::Stopped] {
            store.discard(reason);
        }
        drop(recording);

        let output = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
        assert_eq!(output.matches("can't keep up").count(), 1, "{output}");
        assert_eq!(output.matches("has stopped").count(), 1, "{output}");
        assert_eq!(store.discarded(), 4);
    }

    /// A directory of the test's own, under the build's scratch directory, removed when the test
    /// ends, also when it fails.
    fn directory(name: &str) -> crate::harness::Root {
        crate::harness::Root::named(&format!("file-store-{name}"))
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
    fn work_that_ends_its_process_waits_until_its_trace_is_written() {
        let directory = directory("wait");
        let store = FileStore::new(&*directory);
        let mut command = trace(id(Duration::ZERO, 1), "migrate");
        command.kind = TraceKind::Command;
        store.put(command.clone());
        let mut task = trace(id(Duration::ZERO, 2), "prune");
        task.kind = TraceKind::ScheduledTask;
        store.put(task.clone());

        // Read from the disk without the store, which would wait for its writer first.
        assert_eq!(
            file_names(&directory),
            [
                format!("{}.json", command.id),
                format!("{}.summary.json", command.id),
                format!("{}.json", task.id),
                format!("{}.summary.json", task.id),
            ]
        );
        drop(store);
    }

    /// `schedule:run` runs its tasks side by side: one waiting for its trace leaves the others
    /// running, even on a runtime with one worker thread.
    #[test]
    fn a_scheduled_task_waiting_for_its_trace_holds_up_no_other_task() {
        let directory = directory("beside");
        let store = FileStore::new(&*directory);
        // Enough for the writer to be busy for a while.
        for n in 1..=16 {
            let mut request = trace(id(Duration::ZERO, n), "GET /");
            request.kind = TraceKind::Request;
            request.fields.insert("body".to_owned(), "x".repeat(256 * 1024).into());
            store.put(request);
        }
        let store = Arc::new(store);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .build()
            .unwrap();

        let ran_meanwhile = runtime.block_on(async {
            let other_ran = Arc::new(AtomicBool::new(false));
            let waiting = {
                let other_ran = Arc::clone(&other_ran);
                tokio::spawn(async move {
                    // Queued on this worker, which only another thread can run while it waits.
                    let other = tokio::spawn({
                        let other_ran = Arc::clone(&other_ran);
                        async move { other_ran.store(true, Ordering::SeqCst) }
                    });
                    let mut task = trace(id(Duration::ZERO, 33), "prune");
                    task.kind = TraceKind::ScheduledTask;
                    store.put(task);
                    let ran = other_ran.load(Ordering::SeqCst);
                    other.await.unwrap();
                    ran
                })
            };
            waiting.await.unwrap()
        });

        assert!(ran_meanwhile, "the other task waited for the trace");
    }

    /// On a current-thread runtime, as an application's tests run on, a scheduled task still waits
    /// for its trace, in place.
    #[test]
    fn a_scheduled_task_on_a_current_thread_runtime_waits_in_place() {
        let directory = directory("in-place");
        let store = FileStore::new(&*directory);
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let mut task = trace(id(Duration::ZERO, 33), "prune");
        task.kind = TraceKind::ScheduledTask;
        let summary = format!("{}.summary.json", task.id);

        runtime.block_on(async { store.put(task) });

        assert!(file_names(&directory).contains(&summary));
        drop(store);
    }

    /// A current-thread runtime that entered a multi-threaded runtime's handle takes that one for
    /// the current one, but its thread is no worker of it: the scheduled task still waits in place.
    #[test]
    fn a_scheduled_task_on_a_current_thread_runtime_in_a_multi_threaded_one_s_handle_waits_in_place() {
        let directory = directory("entered");
        let store = FileStore::new(&*directory);
        let multi_threaded = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .build()
            .unwrap();
        let current_thread = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let mut task = trace(id(Duration::ZERO, 33), "prune");
        task.kind = TraceKind::ScheduledTask;
        let summary = format!("{}.summary.json", task.id);

        current_thread.block_on(async {
            let _entered = multi_threaded.handle().enter();
            store.put(task);
        });

        assert!(file_names(&directory).contains(&summary));
        drop(store);
    }

    #[test]
    fn work_in_a_server_or_a_worker_never_waits_for_the_writer() {
        let directory = directory("no-wait");
        let store = FileStore::new(&*directory);
        // Enough for the writer to be busy for a while.
        for n in 1..=8 {
            let mut request = trace(id(Duration::ZERO, n), "GET /");
            request.kind = TraceKind::Request;
            request.fields.insert("body".to_owned(), "x".repeat(128 * 1024).into());
            store.put(request);
        }

        for (n, kind) in (9..).zip([TraceKind::Job, TraceKind::Workflow, TraceKind::Tick]) {
            let mut work = trace(id(Duration::ZERO, n), "work");
            work.kind = kind;
            store.put(work);
            assert!(
                store.waiting.load(Ordering::Relaxed) > 0,
                "{kind:?} waited until the writer had written everything"
            );
        }

        assert_eq!(store.list().unwrap().len(), 11);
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
        assert_eq!(store.summary(ids[0]).unwrap(), None);
        assert_eq!(
            store.summary(ids[1]).unwrap().map(|summary| summary.name),
            Some("job 2".to_owned())
        );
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
        assert_eq!(store.summary(old).unwrap(), None);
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
            let at = Duration::from_millis(n.try_into().unwrap());
            large.spans.push(SpanRecord {
                parent: n.checked_sub(1),
                kind: if n % 2 == 0 { SpanKind::Query } else { SpanKind::Other },
                name: format!("span {n}"),
                target: "app".to_owned(),
                start: at,
                state: SpanState::Closed(Duration::ZERO),
                boundary: None,
                failed: false,
                fields: Fields::from([("text".to_owned(), "x".repeat(100).into())]),
            });
            large.logs.push(LogRecord {
                at: at + Duration::from_micros(1),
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
        assert!((60 * 1024..=64 * 1024).contains(&size), "{size}");
        // The beginning of the work: each span with the line written in it.
        assert!(
            kept.logs.len().abs_diff(kept.spans.len()) <= 1,
            "{} {}",
            kept.logs.len(),
            kept.spans.len()
        );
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
        // The list counts what the work did, also what its file left out.
        let summary = store.list().unwrap().remove(0);
        assert_eq!((summary.queries, summary.logs), (500, 1_000));
        drop(store);
    }

    #[test]
    fn spans_that_point_at_themselves_or_ahead_are_not_followed() {
        let directory = directory("cycle");
        let mut cyclic = trace(id(Duration::ZERO, 1), "cyclic");
        let span = |parent| SpanRecord {
            parent,
            kind: SpanKind::Other,
            name: "span".to_owned(),
            target: "app".to_owned(),
            start: Duration::from_millis(1),
            state: SpanState::Closed(Duration::ZERO),
            boundary: None,
            failed: false,
            fields: Fields::from([("text".to_owned(), "x".repeat(1024).into())]),
        };
        cyclic.spans = vec![span(None), span(Some(1)), span(Some(3)), span(Some(2))];
        // The lines come first, so they are kept and their spans are not.
        let line = |span| LogRecord {
            at: Duration::ZERO,
            level: Level::Info,
            target: "app".to_owned(),
            message: "line".to_owned(),
            span: Some(span),
            fields: Fields::new(),
        };
        cyclic.logs = vec![line(1), line(2), line(3), line(9)];
        let id = cyclic.id;

        let (written, done) = mpsc::channel();
        let path = directory.to_path_buf();
        std::thread::spawn(move || {
            let store = FileStore::new(path).with_max_trace_bytes(2 * 1024);
            store.put(cyclic);
            let _ = written.send(store.get(id));
        });
        let kept = done.recv_timeout(Duration::from_secs(10)).unwrap().unwrap().unwrap();

        assert_eq!((kept.spans.len(), kept.logs.len()), (1, 4));
        assert!(
            kept.logs
                .iter()
                .all(|log| log.span.is_none_or(|span| span < kept.spans.len())),
            "{:?}",
            kept.logs
        );
    }

    #[test]
    fn a_file_being_written_is_left_alone_however_long_its_work_ran() {
        let directory = directory("temporary");
        fs::create_dir_all(&*directory).unwrap();
        // Another process writes the trace of a job that ran two minutes; another was left
        // half-written two minutes ago.
        let writing = directory.join(format!(".{}.json.1.tmp", id(Duration::from_secs(120), 1)));
        let left = directory.join(format!(".{}.json.2.tmp", id(Duration::from_secs(120), 2)));
        fs::write(&writing, "being written").unwrap();
        fs::write(&left, "left half-written").unwrap();
        let two_minutes_ago = SystemTime::now().checked_sub(Duration::from_secs(120)).unwrap();
        fs::File::options()
            .write(true)
            .open(&left)
            .unwrap()
            .set_modified(two_minutes_ago)
            .unwrap();

        let store = FileStore::new(&*directory);
        store.put(trace(id(Duration::ZERO, 3), "job"));
        assert_eq!(names(&store), ["job"]);
        assert!(writing.exists());
        assert!(!left.exists());
        store.clear().unwrap();
        assert_eq!(file_names(&directory), [writing.file_name().unwrap().to_str().unwrap()]);
        drop(store);
    }

    /// Another process writes a trace, then its summary: clearing in between must take neither,
    /// or the summary would list a trace that is gone.
    #[test]
    fn a_trace_still_waiting_for_its_summary_outlives_clearing() {
        let directory = directory("clear-between");
        fs::create_dir_all(&*directory).unwrap();
        let writing = trace(id(Duration::ZERO, 1), "being written");
        let json = serde_json::to_vec(&writing).unwrap();
        fs::write(directory.join(format!("{}{TRACE}", writing.id)), &json).unwrap();
        // One that a process ending between the two files left two minutes ago.
        let left = id(Duration::from_secs(120), 2);
        let left_path = directory.join(format!("{left}{TRACE}"));
        fs::write(&left_path, &json).unwrap();
        let two_minutes_ago = SystemTime::now().checked_sub(Duration::from_secs(120)).unwrap();
        fs::File::options()
            .write(true)
            .open(&left_path)
            .unwrap()
            .set_modified(two_minutes_ago)
            .unwrap();

        let store = FileStore::new(&*directory);
        store.clear().unwrap();
        assert_eq!(file_names(&directory), [format!("{}{TRACE}", writing.id)]);

        let summary = serde_json::to_vec(&writing.summary()).unwrap();
        fs::write(directory.join(format!("{}{SUMMARY}", writing.id)), summary).unwrap();
        assert_eq!(names(&store), ["being written"]);
        assert_eq!(store.get(writing.id).unwrap(), Some(writing));
        drop(store);
    }

    #[test]
    fn broken_and_foreign_files_are_left_out_and_left_alone() {
        let directory = directory("broken");
        let store = FileStore::new(&*directory);
        let broken = id(Duration::ZERO, 1);
        store.put(trace(broken, "broken"));
        store.put(trace(id(Duration::ZERO, 2), "fine"));
        // Both are written before one of them is broken.
        store.list().unwrap();
        fs::write(directory.join(format!("{broken}.json")), "{").unwrap();
        fs::write(directory.join(format!("{}.summary.json", id(Duration::ZERO, 3))), "{").unwrap();
        fs::write(directory.join("README.md"), "mine").unwrap();

        assert_eq!(names(&store), ["fine", "broken"]);
        assert_eq!(store.get(broken).unwrap(), None);
        store.clear().unwrap();

        assert_eq!(names(&store), Vec::<String>::new());
        assert_eq!(file_names(&directory), ["README.md"]);
        drop(store);
    }

    /// Names next to the store's own, written by someone else: the store's own go, and every one of these stays, half
    /// written or not.
    #[test]
    fn only_the_names_the_store_writes_are_removed() {
        let directory = directory("near");
        fs::create_dir_all(&*directory).unwrap();
        let own = id(Duration::ZERO, 1).to_string();
        let upper = own.to_uppercase();
        let short = &own[..31];
        let foreign = [
            format!("{upper}.json"),
            format!("{upper}.summary.json"),
            format!("{short}.json"),
            format!("{own}0.json"),
            format!("{own}.JSON"),
            format!("{own}.json.bak"),
            format!("x{own}.json"),
            format!("{own}.mine.json"),
            format!(".{upper}.json.1.tmp"),
            format!(".{own}.json.tmp"),
            format!(".{own}.json..tmp"),
            format!(".{own}.json.x1.tmp"),
            format!(".{own}.json.07.tmp"),
            format!(".{own}.json.0.tmp"),
            format!(".{own}.txt.1.tmp"),
            format!(".{own}-mine.1.tmp"),
            format!(".{own}.json.1.TMP"),
            format!("{own}.json.1.tmp"),
        ];
        let written = [
            format!("{own}.json"),
            format!("{own}.summary.json"),
            format!(".{own}.json.7.tmp"),
            format!(".{own}.summary.json.7.tmp"),
        ];
        let two_minutes_ago = SystemTime::now().checked_sub(Duration::from_secs(120)).unwrap();
        for name in foreign.iter().chain(&written) {
            let file = fs::File::create(directory.join(name)).unwrap();
            file.set_modified(two_minutes_ago).unwrap();
        }

        let store = FileStore::new(&*directory);
        store.clear().unwrap();

        let mut foreign = foreign.to_vec();
        foreign.sort();
        assert_eq!(file_names(&directory), foreign);
        drop(store);
    }

    #[test]
    fn what_can_t_be_removed_doesn_t_keep_the_rest() {
        let directory = directory("stuck");
        fs::create_dir_all(&*directory).unwrap();
        // Directories under the names of the oldest traces, which no file removal takes away. One
        // has a summary's name: summaries go first, whatever order the directory lists them in.
        let stuck: Vec<String> = (1..=3)
            .map(|n| {
                let suffix = if n == 2 { SUMMARY } else { TRACE };
                format!("{}{suffix}", id(Duration::from_secs(60), n))
            })
            .collect();
        for name in &stuck {
            fs::create_dir(directory.join(name)).unwrap();
        }

        let store = FileStore::new(&*directory).with_capacity(1);
        let ids: Vec<TraceId> = (4..=6).map(|n| id(Duration::ZERO, n)).collect();
        for id in &ids {
            store.put(trace(*id, "job"));
        }
        assert_eq!(names(&store), ["job"]);
        let mut kept = stuck.clone();
        kept.extend([format!("{}.json", ids[2]), format!("{}.summary.json", ids[2])]);
        assert_eq!(file_names(&directory), kept);

        assert!(store.clear().is_err());
        assert_eq!(file_names(&directory), stuck);
        drop(store);
    }

    /// A small xorshift generator: the same seed gives the same traces on every run.
    struct Random(u64);

    impl Random {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            usize::try_from(self.0 % u64::try_from(n.max(1)).unwrap()).unwrap()
        }

        fn chance(&mut self, one_in: usize) -> bool {
            self.below(one_in) == 0
        }

        fn time(&mut self, usual: u64) -> Duration {
            if self.chance(6) {
                Duration::from_micros(u64::try_from(self.below(usize::MAX)).unwrap())
            } else {
                Duration::from_micros(usual)
            }
        }

        /// Fields with characters JSON escapes, so a byte takes up to six.
        fn fields(&mut self) -> Fields {
            (0..self.below(4))
                .map(|n| {
                    let len = if self.chance(10) {
                        self.below(20_000)
                    } else {
                        self.below(200)
                    };
                    let text: String = (0..len).map(|k| ['"', '\u{1}', 'ü', 'a', 'a'][(k + n) % 5]).collect();
                    (format!("f{n}"), text.into())
                })
                .collect()
        }

        /// A span index as a broken trace may hold one: none, itself, ahead, past the end.
        fn index(&mut self, spans: usize) -> Option<usize> {
            match self.below(8) {
                0 => None,
                1 => Some(usize::MAX),
                2 => Some(self.below(spans + 5)),
                _ => (spans > 0).then(|| self.below(spans)),
            }
        }

        fn trace(&mut self, id: TraceId) -> Trace {
            let mut random = trace(id, "random");
            if self.chance(4) {
                random.fields = self.fields();
            }
            let spans = self.below(300);
            for n in 0..spans {
                let parent = if self.chance(5) {
                    self.index(spans)
                } else {
                    n.checked_sub(1 + self.below(3))
                };
                let start = self.time(u64::try_from(n).unwrap() * 10);
                random.spans.push(SpanRecord {
                    parent,
                    kind: if self.chance(2) {
                        SpanKind::Query
                    } else {
                        SpanKind::Other
                    },
                    name: "span".to_owned(),
                    target: "app".to_owned(),
                    start,
                    state: if self.chance(9) {
                        SpanState::Closed(Duration::MAX)
                    } else {
                        SpanState::Running
                    },
                    boundary: None,
                    failed: false,
                    fields: self.fields(),
                });
            }
            for n in 0..self.below(300) {
                let at = self.time(u64::try_from(n).unwrap() * 10 + 5);
                random.logs.push(LogRecord {
                    at,
                    level: Level::Info,
                    target: "app".to_owned(),
                    message: "line".to_owned(),
                    span: self.index(spans),
                    fields: self.fields(),
                });
            }
            if self.chance(5) {
                random.dropped = Dropped {
                    spans: usize::MAX - self.below(3),
                    logs: usize::MAX - self.below(3),
                };
            }
            random
        }
    }

    /// Random traces, broken ones too, against random limits: cutting ends, keeps the beginning
    /// of the work within the limit, and counts what it left out.
    #[test]
    fn any_trace_is_cut_to_its_limit() {
        let (finished, done) = mpsc::channel();
        std::thread::spawn(move || {
            let mut random = Random(0x9e37_79b9_7f4a_7c15);
            for round in 0..100 {
                let whole = random.trace(id(Duration::ZERO, round));
                let max = match random.below(4) {
                    0 => random.below(2_000),
                    1 => random.below(64 * 1024),
                    2 => random.below(2 * 1024 * 1024),
                    _ => 0,
                };
                let mut cut = whole.clone();
                let json = fit(&mut cut, max).unwrap();

                assert_eq!(json, serde_json::to_vec(&cut).unwrap(), "round {round}");
                if size(&whole, max).unwrap().is_some() {
                    assert_eq!(cut, whole, "round {round}");
                    continue;
                }
                assert!(
                    json.len() <= max || (cut.spans.is_empty() && cut.logs.is_empty()),
                    "round {round}: {} bytes of {max}",
                    json.len()
                );
                assert_eq!(cut.spans, whole.spans[..cut.spans.len()], "round {round}");
                assert!(
                    cut.logs
                        .iter()
                        .zip(&whole.logs)
                        .all(|(cut, whole)| (cut.at, &cut.fields) == (whole.at, &whole.fields)),
                    "round {round}"
                );
                assert!(
                    cut.logs
                        .iter()
                        .all(|log| log.span.is_none_or(|span| span < cut.spans.len())),
                    "round {round}"
                );
                let left_out = |before: usize, all: usize, kept: usize| before.saturating_add(all - kept);
                assert_eq!(
                    cut.dropped,
                    Dropped {
                        spans: left_out(whole.dropped.spans, whole.spans.len(), cut.spans.len()),
                        logs: left_out(whole.dropped.logs, whole.logs.len(), cut.logs.len()),
                    },
                    "round {round}"
                );
            }
            let _ = finished.send(());
        });
        done.recv_timeout(Duration::from_secs(60)).unwrap();
    }

    /// Every limit, byte by byte: for spans alone, whose count of what was left out grows to three
    /// digits, and for lines whose span is left out, turning `5` into `null`.
    #[test]
    fn the_limit_holds_to_the_byte() {
        let span = |n: u64| SpanRecord {
            parent: None,
            kind: SpanKind::Query,
            name: "span".to_owned(),
            target: "app".to_owned(),
            start: Duration::from_millis(1 + n),
            state: SpanState::Closed(Duration::ZERO),
            boundary: None,
            failed: false,
            fields: Fields::new(),
        };
        let line = |n: u64| LogRecord {
            at: Duration::from_micros(n),
            level: Level::Info,
            target: "app".to_owned(),
            message: "line".to_owned(),
            span: Some(5),
            fields: Fields::new(),
        };
        let mut spans = trace(id(Duration::ZERO, 1), "spans");
        spans.spans = (0..300).map(span).collect();
        let mut lines = trace(id(Duration::ZERO, 2), "lines");
        lines.spans = (0..30).map(span).collect();
        lines.logs = (0..30).map(line).collect();

        for small in [spans, lines] {
            for max in 0..=4_000 {
                let mut cut = small.clone();
                let json = fit(&mut cut, max).unwrap();
                assert!(
                    json.len() <= max || (cut.spans.is_empty() && cut.logs.is_empty()),
                    "{}: {} bytes of {max}",
                    small.name,
                    json.len()
                );
            }
        }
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

    #[test]
    fn a_store_keeps_100_traces_for_24_hours_up_to_2_mib_by_default() {
        let store = FileStore::new("storage/devtools");
        assert_eq!(store.settings.capacity, 100);
        assert_eq!(store.settings.max_age, Duration::from_hours(24));
        assert_eq!(store.settings.max_trace_bytes, 2 * 1024 * 1024);
    }

    #[test]
    fn a_store_keeps_at_least_one_trace() {
        assert_eq!(FileStore::new("storage/devtools").with_capacity(0).settings.capacity, 1);
    }

    #[test]
    fn a_new_store_has_discarded_nothing() {
        assert_eq!(FileStore::new("storage/devtools").discarded(), 0);
    }
}
