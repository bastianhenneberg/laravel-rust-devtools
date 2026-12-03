//! The service provider that turns the developer tools on in an application.

use laravel::config::{Config, Env, Section};
use laravel::foundation::ServiceProvider;

/// The developer tools' settings, read from the environment.
///
/// An application may change them in `src/app.rs`, after they are read:
///
/// ```
/// use laravel_rust_devtools::DevtoolsConfig;
///
/// laravel::Application::configure().with_config(|config, _| {
///     config.section_mut::<DevtoolsConfig>().error_text = true;
/// });
/// ```
#[derive(Debug, Clone, Section)]
#[non_exhaustive]
pub struct DevtoolsConfig {
    /// `DEVTOOLS_ENABLED`: `false` turns the developer tools off where they would run. Unset, they
    /// run in a build with debug assertions with `APP_ENV=local`. `true` asks for them: such a
    /// build that runs anywhere else, except in the application's tests, then refuses to start
    /// rather than run without them unnoticed. A build without debug assertions has none of the
    /// developer tools and ignores it.
    #[env("DEVTOOLS_ENABLED")]
    pub enabled: Option<bool>,
    /// `DEVTOOLS_ERROR_TEXT`: whether traces record what an error says, which may quote a value.
    /// Off by default; see [`Collector::with_error_text`](crate::Collector::with_error_text).
    /// Everyone who can read the traces sees those texts, through the toolbar and through the MCP
    /// server alike.
    #[env("DEVTOOLS_ERROR_TEXT", default = false)]
    pub error_text: bool,
}

/// Turns the developer tools on in an application that registers it.
///
/// They run only in a build with debug assertions, with `APP_ENV=local`, and unless
/// `DEVTOOLS_ENABLED=false`: there the provider records every request, console command, queued
/// job and scheduled task into `storage/devtools`, which belongs in the application's
/// `.gitignore`. Everywhere else, in its tests too, the provider adds nothing. A build without
/// debug assertions, as Cargo's release profile is by default, has nothing of the developer tools
/// compiled in. What decides is `debug-assertions`, not the profile's name.
///
/// ```no_run
/// use laravel_rust_devtools::DevtoolsServiceProvider;
///
/// laravel::Application::configure().with_providers(|providers| {
///     providers.add(DevtoolsServiceProvider);
/// });
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct DevtoolsServiceProvider;

impl ServiceProvider for DevtoolsServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    #[cfg(debug_assertions)]
    fn register(&self, app: &mut laravel::container::Registrar) {
        debug::register(app);
    }

    #[cfg(debug_assertions)]
    fn boot(&self, app: &laravel::container::Container) -> impl Future<Output = laravel::Result<()>> + Send {
        std::future::ready(debug::boot(app.config()))
    }
}

/// What the provider does in a build with debug assertions; a build without them has none of it.
#[cfg(debug_assertions)]
mod debug {
    use std::fmt;

    use laravel::config::Config;
    use laravel::config::app::Environment;
    use laravel::container::Registrar;

    use super::DevtoolsConfig;
    use crate::{Collector, FileStore};

    pub(super) fn register(app: &mut Registrar) {
        let config = app.config();
        if !runs(config) {
            return;
        }
        let store = FileStore::new(config.app.storage_path("devtools"));
        let collector = Collector::new(store).with_error_text(config.section::<DevtoolsConfig>().error_text);
        app.logging().layer(collector);
    }

    pub(super) fn boot(config: &Config) -> laravel::Result<()> {
        let environment = &config.app.env;
        let asked = config.section::<DevtoolsConfig>().enabled == Some(true);
        if asked && !matches!(environment, Environment::Local | Environment::Testing) {
            return Err(EnabledOutsideLocal(environment.as_str().to_owned()).into());
        }

        Ok(())
    }

    /// Whether the developer tools run: with `APP_ENV=local`, unless turned off.
    fn runs(config: &Config) -> bool {
        config.app.env.is_local() && config.section::<DevtoolsConfig>().enabled != Some(false)
    }

    /// `DEVTOOLS_ENABLED=true` in an environment other than `local`, named here.
    #[derive(Debug)]
    struct EnabledOutsideLocal(String);

    impl fmt::Display for EnabledOutsideLocal {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(
                f,
                "DEVTOOLS_ENABLED=true, but the developer tools only run with APP_ENV=local, and \
                 this application runs with APP_ENV={}{}. Remove DEVTOOLS_ENABLED or set it to false.",
                self.0,
                if self.0 == "production" {
                    " (also what an unset APP_ENV means)"
                } else {
                    ""
                }
            )
        }
    }

    impl std::error::Error for EnabledOutsideLocal {}
}
