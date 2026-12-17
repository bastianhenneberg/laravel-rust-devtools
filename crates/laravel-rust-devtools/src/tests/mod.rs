//! The crate's tests of its inner workings: the collector, the stores, the provider's recording and
//! the developer tools' HTTP side, where a test needs what the public API doesn't show, such as a
//! history written straight into the store or read back from it. The public API's tests are in
//! `tests/devtools`, whose harness these share.

#[cfg(debug_assertions)]
mod collector;
#[cfg(debug_assertions)]
mod error_text;
#[cfg(debug_assertions)]
mod file_store;
#[cfg(debug_assertions)]
mod global_subscriber;
#[cfg(debug_assertions)]
mod http;
#[cfg(debug_assertions)]
mod installed_logger;
#[cfg(debug_assertions)]
mod log_bridge;
#[cfg(debug_assertions)]
pub(crate) mod recording;
#[cfg(debug_assertions)]
mod reentrancy;
#[cfg(debug_assertions)]
mod store_warnings;
#[cfg(debug_assertions)]
mod switch;
#[cfg(debug_assertions)]
mod vendored;
#[cfg(debug_assertions)]
mod wire;
