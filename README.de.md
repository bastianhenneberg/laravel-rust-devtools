# Laravel Rust DevTools

Entwicklerwerkzeuge für Anwendungen mit [Laravel for Rust](https://github.com/laravel/rust-framework): ein
Request-Debugger in einer schwebenden Leiste, nur für die Entwicklung.

Das ist ein Community-Paket. Laravel stellt es nicht her, pflegt es nicht und befürwortet es nicht.

[![crates.io](https://img.shields.io/crates/v/laravel-rust-devtools.svg)](https://crates.io/crates/laravel-rust-devtools)
[![docs.rs](https://img.shields.io/docsrs/laravel-rust-devtools)](https://docs.rs/laravel-rust-devtools)
[![CI](https://github.com/bastianhenneberg/laravel-rust-devtools/actions/workflows/ci.yml/badge.svg)](https://github.com/bastianhenneberg/laravel-rust-devtools/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/crates/l/laravel-rust-devtools.svg)](LICENSE)

[English](README.md)

![Das Panel: links der Verlauf, rechts die Abfragen einer Anfrage, mit dem Hinweis auf ein wahrscheinliches N+1](https://raw.githubusercontent.com/bastianhenneberg/laravel-rust-devtools/main/docs/images/sql-de.png)

- **Eine Pille auf jeder Seite** mit deren letzter Anfrage: Status, Dauer, Abfragen und was einen Blick verdient.
- **Ein Panel mit dem Verlauf** der Anfragen, Konsolenbefehle, Jobs und geplanten Aufgaben, jeweils mit Zeitleiste,
  Abfragen, Log-Zeilen, ausgehendem HTTP, Cache, Mail und Fehlern.
- **Hinweise zu Abfragen**: doppelte, wahrscheinliche N+1, langsame und fehlgeschlagene.
- **Geheimnisse maskiert**, nach Feldname und nach Form, etwa Bearer-Tokens, Passwörter in URLs und API-Schlüssel.
- **Nur in der Entwicklung.** Das Paket läuft mit Debug-Assertions und `APP_ENV=local`; ein Release-Build enthält nichts
  davon.
- **Nur für dich**: ein Browser auf dem Rechner der Anwendung, wer einen Schlüssel eingibt, oder wen dein Gate
  hereinlässt.
- **Kein Node, keine Tabellen**: Die Skripte sind ins Crate gebaut, der Verlauf liegt in Dateien.

Das Paket passt zur Browsererweiterung [Inertia DevTools](https://laravel.com/inertia/docs/devtools), die laravel-rust
0.5 mit `INERTIA_DEVTOOLS_ENABLED=true` unterstützt: Die Erweiterung zeigt die Props eines Besuchs, dieses Panel, was
der Server dafür getan hat.

## Schnellstart

Laravel for Rust 0.5 · Rust 1.99. Du brauchst einen Debug-Build mit `APP_ENV=local` und mit einem Datenbanktreiber die
Tabelle `features` des Frameworks (`laravel::feature::table!()`); kein Node.

```sh
cargo add laravel-rust-devtools
echo /storage/devtools >> .gitignore
```

```rust
use laravel::Application;
use laravel_rust_devtools::DevtoolsServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(DevtoolsServiceProvider::new());
    })
```

Starte die Anwendung mit `cargo run` und öffne sie auf `localhost`: Die Pille liegt als Lasche am rechten Rand
jeder Seite, und `Shift+Alt+D` blendet sie aus und ein. Hinter einem Proxy oder Tunnel auf demselben Rechner, etwa
nginx, einem Dev-Proxy oder `ssh -L`, setze `DEVTOOLS_LOCAL=false`: Seine Anfragen sehen ebenfalls lokal aus. Die
[Anleitung auf docs.rs](https://docs.rs/laravel-rust-devtools) (auf
Englisch) erklärt, wer hinter einem Proxy hereinkommt, Gates, den Schalter, was eine Spur aufzeichnet und die
Einstellungen.

## Stand

Früh und in Bewegung mit Laravel for Rust (0.x). Eine Minor-Version kann bestehenden Code brechen; jeder Bruch steht im
[CHANGELOG](crates/laravel-rust-devtools/CHANGELOG.md), mit den Schritten zum Umstieg. Sicherheitskorrekturen gibt es
für die neueste Minor-Version: Sicherheitslücken bitte vertraulich melden, wie in [SECURITY.md](SECURITY.md)
beschrieben.

## Lizenz

MIT, siehe [LICENSE](LICENSE).
