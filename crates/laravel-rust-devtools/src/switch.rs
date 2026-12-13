//! The package's one switch: whether the developer tools are there at all.

#[cfg(debug_assertions)]
use std::sync::Arc;
#[cfg(debug_assertions)]
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

use laravel::feature::{self, flag};

/// The switch for the developer tools in the whole installation, stored application-wide under
/// `devtools`, on until switched off.
///
/// Off, the developer tools are gone wherever they run: every path under `/_devtools` answers as
/// one that doesn't exist, the login page too, no page gets the toolbar, and nothing is recorded.
/// The traces already recorded stay, and are there again once it is back on. Switch it with
/// [`activate`] and [`deactivate`]. Each process reads it when it starts, with each request for
/// the developer tools, and after each queued job or before each scheduled task; the process that
/// switches, with its next request; and while it is off, with a page at most every 30 seconds, so
/// that it comes back on by itself.
#[flag(name = "devtools")]
pub(crate) fn switched_on() -> bool {
    true
}

/// Switch the developer tools on. This process follows with its next request, so that a switch
/// in a transaction that rolls back changes nothing.
///
/// ```no_run
/// # async fn example() -> laravel::Result<()> {
/// laravel_rust_devtools::activate().await?;
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// When the switch can't be stored.
pub async fn activate() -> laravel::Result<()> {
    feature::activate(switched_on).await?;
    #[cfg(debug_assertions)]
    read_again().await;
    Ok(())
}

/// Switch the developer tools off. This process follows with its next request, so that a switch
/// in a transaction that rolls back changes nothing.
///
/// ```no_run
/// # async fn example() -> laravel::Result<()> {
/// laravel_rust_devtools::deactivate().await?;
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// When the switch can't be stored.
pub async fn deactivate() -> laravel::Result<()> {
    feature::deactivate(switched_on).await?;
    #[cfg(debug_assertions)]
    read_again().await;
    Ok(())
}

/// Whether the developer tools are switched on, as stored. Until they are switched, they are.
///
/// ```no_run
/// # async fn example() -> laravel::Result<()> {
/// let shown = laravel_rust_devtools::is_active().await?;
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// When the switch can't be read.
pub async fn is_active() -> laravel::Result<bool> {
    feature::active(switched_on).await
}

/// How long a process that knows the switch as off waits before it reads it again for a page.
#[cfg(debug_assertions)]
const OFF_READ_AGAIN_SECONDS: i64 = 30;

/// The switch as this process last read it, for the developer tools' parts that can't wait for
/// the store: the collector and the toolbar.
#[cfg(debug_assertions)]
#[derive(Clone, Debug, Default)]
pub(crate) struct Switch(Arc<State>);

#[cfg(debug_assertions)]
#[derive(Debug)]
struct State {
    on: AtomicBool,
    /// Switched in this process since it was last read: the next request reads it, once what
    /// switched it has committed or rolled back.
    stale: AtomicBool,
    /// When it was last read, in seconds since the epoch.
    read_at: AtomicI64,
    /// Whether the warning for a switch that can't be read is out, until it can be read again.
    warned: AtomicBool,
}

#[cfg(debug_assertions)]
impl Default for State {
    /// Off and due, until the process reads it when it starts.
    fn default() -> Self {
        Self {
            on: AtomicBool::new(false),
            stale: AtomicBool::new(true),
            read_at: AtomicI64::new(0),
            warned: AtomicBool::new(false),
        }
    }
}

#[cfg(debug_assertions)]
impl Switch {
    pub(crate) fn is_on(&self) -> bool {
        self.0.on.load(Ordering::Relaxed)
    }

    /// Reads the stored switch into this process's. A switch that can't be read counts as off:
    /// the developer tools stay gone rather than come back while the store is out of reach. The
    /// warning comes once each time it can't be read, not with every read.
    pub(crate) async fn read(&self) -> bool {
        let on = match is_active().await {
            Ok(on) => {
                self.0.warned.store(false, Ordering::Relaxed);
                on
            }
            Err(error) => {
                if !self.0.warned.swap(true, Ordering::Relaxed) {
                    tracing::warn!(
                        %error,
                        "the developer tools' switch can't be read, so they are off until it can. \
                         With the `database` feature store, it needs the table \
                         `laravel::feature::table!()` creates."
                    );
                }
                false
            }
        };
        self.remember(on)
    }

    /// Reads the switch as the process starts. On a new installation the store often can't be read
    /// yet, as during `key:generate` or the first `migrate`, before the database or its table
    /// exists: that is only worth a `debug` line. The first read after it that fails warns.
    pub(crate) async fn read_at_start(&self) -> bool {
        let on = is_active().await.unwrap_or_else(|error| {
            tracing::debug!(%error, "the developer tools' switch can't be read yet, so they are off until it can");
            false
        });
        self.remember(on)
    }

    fn remember(&self, on: bool) -> bool {
        self.0.on.store(on, Ordering::Relaxed);
        self.0.stale.store(false, Ordering::Relaxed);
        self.0
            .read_at
            .store(laravel::now().timestamp().as_second(), Ordering::Relaxed);
        on
    }

    /// Reads the switch for a page if this process switched it since, or if it is off and was
    /// last read [`OFF_READ_AGAIN_SECONDS`] ago; otherwise only what this process knows.
    pub(crate) async fn read_if_due(&self) -> bool {
        let off_long_enough = !self.is_on()
            && laravel::now().timestamp().as_second() - self.0.read_at.load(Ordering::Relaxed)
                >= OFF_READ_AGAIN_SECONDS;
        if self.0.stale.load(Ordering::Relaxed) || off_long_enough {
            self.read().await
        } else {
            self.is_on()
        }
    }
}

/// Has this process read the switch again with its next request, where the developer tools run.
#[cfg(debug_assertions)]
async fn read_again() {
    if let Ok(switch) = laravel::resolve::<Switch>().await {
        switch.0.stale.store(true, Ordering::Relaxed);
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;

    impl Switch {
        /// A switch that is on, for a collector tested without an application.
        pub(crate) fn on() -> Self {
            let switch = Self::default();
            switch.0.on.store(true, Ordering::Relaxed);
            switch.0.stale.store(false, Ordering::Relaxed);
            switch
        }
    }
}
