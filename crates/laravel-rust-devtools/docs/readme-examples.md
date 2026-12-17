# The README's examples, compiled

The README shows each example as you would write it. Here each one, under the README's section it stands in, has
what it needs around it to compile, in lines starting with `#` that rustdoc hides: `cargo test --doc` compiles them,
and `tests/readme.rs` checks that both READMEs show the same code as these, the German one with its comments
translated.

## Example 1 – Register the provider

```rust,no_run
use laravel::Application;
use laravel_rust_devtools::DevtoolsServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(DevtoolsServiceProvider::new());
    })
# ;
```

## Example 2 – Migrate

```rust,no_run
// database/migrations/2026_01_01_000000_create_features_table.rs
laravel::feature::table!();
```

## Example 3 – Connect users

```rust,no_run
# #[derive(Clone)]
# struct User { is_admin: bool }
# impl laravel::auth::Authenticatable for User {
#     type Id = i64;
#     fn auth_id(&self) -> i64 { 0 }
#     fn auth_password(&self) -> Option<&laravel::hash::PasswordHash> { None }
#     fn remember_token(&self) -> Option<&str> { None }
# }
use laravel::http::Request;
use laravel_rust_devtools::{DevtoolsGate, DevtoolsServiceProvider};

struct Administrators;

impl DevtoolsGate for Administrators {
    async fn allows(&self, request: &Request) -> laravel::Result<bool> {
        let user: Option<User> = request.user().await?;
        Ok(user.is_some_and(|user| user.is_admin))
    }
}

# laravel::Application::configure().with_providers(|providers| {
providers.add(DevtoolsServiceProvider::new().with_gate(Administrators));
# });
```

## Example 4 – What only your application knows

```rust,no_run
# use laravel_rust_devtools::{DevtoolsGate, DevtoolsServiceProvider};
# struct Administrators;
# impl DevtoolsGate for Administrators {
#     async fn allows(&self, _: &laravel::http::Request) -> laravel::Result<bool> { Ok(true) }
# }
use laravel::http::middleware::PreventRequestForgery;

# laravel::Application::configure().with_providers(|providers| {
providers.add(DevtoolsServiceProvider::new().with_admitting_gate(Administrators));
# }).with_routing(|routing, _| {
#     routing.web(|route| {

// At the end of src/routes/web.rs:
route
    .fallback(async || laravel::abort(404))
    .without_middleware::<PreventRequestForgery>();
#     });
# });
```

## Example 5 – What only your application knows

```rust,no_run
# use laravel_rust_devtools::DevtoolsServiceProvider;
# laravel::Application::configure().with_providers(|providers| {
providers.add(DevtoolsServiceProvider::new().with_crates(["laravel-rust-permissions"]));
# });
```

## Example 6 – What only your application knows

```rust,no_run
# use laravel_rust_devtools::DevtoolsServiceProvider;
# mod app {
#     pub fn configure() -> laravel::foundation::ApplicationBuilder { laravel::Application::configure() }
# }
// Where the application offers its switch:
if DevtoolsServiceProvider::runs_with(&laravel::config()) {
    // ...
}

// In tests/, where the tests build the application:
app::configure().with_envs([("DEVTOOLS_ENABLED", "true")])
# ;
```

## Example 7 – Switch it on

```rust,no_run
# async fn example() -> laravel::Result<()> {
laravel_rust_devtools::deactivate().await?;
laravel_rust_devtools::activate().await?;
let on = laravel_rust_devtools::is_active().await?;
# let _ = on;
# Ok(())
# }
```
