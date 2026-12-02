# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows
[Semantic Versioning](https://semver.org/).

## Unreleased

### Added

- `Collector`, a `tracing` layer that records each request, console command, queued job,
  scheduled task, workflow step and tick as a `Trace`: its spans (queries, cache, Redis, outgoing
  HTTP, mail, the application's own) and log lines, within `Limits`, with secret-looking fields
  masked. It records the framework and the application's own crates, and leaves out the crates
  Cargo downloaded unless they are named with `Collector::with_crates`. Libraries whose lines carry
  values (`sqlx`, `sqlx_*`, `lettre`, `aws_smithy_runtime`) stay out in any build, also when vendored or named. A mail's,
  SMS's or broadcast's content stays out, and a failed mailer's error is masked.
- `Store`, where finished traces are kept, and `MemoryStore`, which keeps the most recent ones in
  memory.
