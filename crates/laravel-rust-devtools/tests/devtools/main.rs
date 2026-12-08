//! The public API's tests: what an application that installs the developer tools sees of them.

mod harness;

#[cfg(debug_assertions)]
mod access;
#[cfg(debug_assertions)]
mod app;
mod provider;
#[cfg(debug_assertions)]
mod session;
#[cfg(debug_assertions)]
mod switch;
#[cfg(debug_assertions)]
mod twin;
