//! The package's one switch: whether the developer tools are there at all.

#[cfg(debug_assertions)]
use std::sync::Arc;
#[cfg(debug_assertions)]
use std::sync::atomic::{AtomicBool, Ordering};

use laravel::feature::{self, flag};

/// The switch for the developer tools in the whole installation, stored application-wide under
/// `devtools`, on until switched off.
///
/// Off, the developer tools are gone wherever they run: every path under `/_devtools` answers as
/// one that doesn't exist, the login page too, no page gets the toolbar, and nothing is recorded.
/// The traces already recorded stay, and are there again once it is back on. Switch it with
/// [`activate`] and [`deactivate`]; the process that switches follows at once, every other one
/// with its next request for the developer tools, its next job or scheduled task, or its next
/// start.
#[flag(name = "devtools")]
pub(crate) fn switched_on() -> bool {
    true
}

/// Switch the developer tools on.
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
    follow(true).await;
    Ok(())
}

/// Switch the developer tools off.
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
    follow(false).await;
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

/// The switch as this process last read it, for the developer tools' parts that can't wait for
/// the store: the collector and the toolbar.
#[cfg(debug_assertions)]
#[derive(Clone, Debug, Default)]
pub(crate) struct Switch(Arc<AtomicBool>);

#[cfg(debug_assertions)]
impl Switch {
    /// A switch that is on, for a collector tested without an application.
    #[cfg(test)]
    pub(crate) fn on() -> Self {
        Self(Arc::new(AtomicBool::new(true)))
    }

    pub(crate) fn is_on(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    /// Reads the stored switch into this process's. A switch that can't be read counts as off:
    /// the developer tools stay gone rather than come back while the store is out of reach.
    pub(crate) async fn read(&self) -> bool {
        let on = is_active().await.unwrap_or_else(|error| {
            tracing::warn!(
                %error,
                "the developer tools' switch can't be read, so they are off. With the `database` \
                 feature store, create its table with `laravel::feature::table!()`."
            );
            false
        });
        self.0.store(on, Ordering::Relaxed);
        on
    }
}

/// Sets this process's switch to `on`, where the developer tools run.
#[cfg(debug_assertions)]
async fn follow(on: bool) {
    if let Ok(switch) = laravel::resolve::<Switch>().await {
        switch.0.store(on, Ordering::Relaxed);
    }
}
