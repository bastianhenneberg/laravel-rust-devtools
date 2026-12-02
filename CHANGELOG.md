# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows
[Semantic Versioning](https://semver.org/).

## Unreleased

### Added

- `Collector`, a `tracing` layer that records each request, console command, queued job,
  scheduled task, workflow step and tick as a `Trace`: its spans (queries, cache, Redis, outgoing
  HTTP, mail, the application's own) and log lines, within `Limits`, with secret-looking fields
  masked.
- `Store`, where finished traces are kept, and `MemoryStore`, which keeps the most recent ones in
  memory.
