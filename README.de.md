# Laravel for Rust DevTools

Entwicklerwerkzeuge für Anwendungen mit [Laravel for Rust](https://laravel.com/rust).

> **Im Aufbau.** Noch ist nichts veröffentlicht. Bisher zeichnet das Crate Anfragen, Jobs und
> Befehle auf; die Leiste, die sie zeigt, kommt als Nächstes.
>
> English: [README.md](README.md)

Geplant ist eine schwebende Leiste für Anwendungen in der Entwicklung. Sie bringt einen Inspektor
für die Anwendung (Routen, Seiten, Schema, Migrationen, Queues, Feature-Flags, Übersetzungen) und
einen Debugger für jede Anfrage (Zeitleiste, Abfragen, Cache, ausgehendes HTTP, Logs,
Inertia-Props). Sie läuft nur in der Entwicklung, Release-Builds enthalten nichts davon.

## Installieren

Noch ist nichts veröffentlicht. Das Crate wird aus einem Checkout als Pfad-Abhängigkeit
eingebunden, und sein Service-Provider in `src/app.rs` registriert:

```rust
use laravel::Application;
use laravel_rust_devtools::DevtoolsServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(DevtoolsServiceProvider);
    })
```

Die DevTools laufen nur in einem Build mit Debug-Assertions, wie ihn `cargo run` und
`cargo build` standardmäßig bauen, mit `APP_ENV=local` und solange nicht `DEVTOOLS_ENABLED=false`
gesetzt ist. Dann zeichnen sie jede Anfrage, jeden Konsolenbefehl, jeden
Job und jede geplante Aufgabe in `storage/devtools` auf. Alle Prozesse der Anwendung teilen sich
dieses Verzeichnis. Es gehört in die `.gitignore` der Anwendung:

```gitignore
/storage/devtools
```

Überall sonst fügt der Provider nichts hinzu: nicht in den Tests der Anwendung und nicht in einem
Build ohne Debug-Assertions, wie ihn `cargo build --release` standardmäßig baut, der nichts von den
DevTools enthält. Es entscheidet `debug-assertions`, nicht der Name des Profils: Ein Profil, das sie
einschaltet, ob Release oder nicht, kompiliert die DevTools ein. Dann hält sie nur noch
`APP_ENV=local` aus.

| Variable | Standard | Wirkung |
| --- | --- | --- |
| `DEVTOOLS_ENABLED` | nicht gesetzt | `false` schaltet die DevTools ab. `true` verlangt sie: Läuft ein Build mit Debug-Assertions dann mit einem anderen `APP_ENV` als `local`, startet er nicht; die Tests der Anwendung sind ausgenommen. Ein Build ohne sie enthält nichts, das starten könnte, und übergeht die Variable. |
| `DEVTOOLS_ERROR_TEXT` | `false` | Zeichnet auf, was Fehler sagen; das kann Werte zitieren. Diese Texte sieht jeder, der die Traces lesen kann, in der Leiste wie über den MCP-Server. |

Wird der Server mit Strg+C beendet, gehen die Traces der Anfragen verloren, die noch nicht
geschrieben waren.

## Lizenz

MIT, siehe [LICENSE](LICENSE).
