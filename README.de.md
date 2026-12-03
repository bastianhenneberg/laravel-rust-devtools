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
        providers.add(DevtoolsServiceProvider::new());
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

### Wer sie sieht

Wer die DevTools sehen darf, bekommt auf jede Antwort der `web`-Routen einen Header
`x-devtools-trace` mit der ID der Trace und einen Header `Server-Timing` mit ihren Abfragen und
ihrer Dauer. Eine HTML-Seite bekommt außerdem das Skript der Leiste vor `</body>`. Downloads,
gestreamte Antworten, komprimierte Seiten und Seiten über 5 MB bleiben, wie sie sind. Alle anderen
bekommen nichts davon, und die Routen der DevTools unter `/_devtools` antworten ihnen mit `404`.

- **Ein Browser auf dem Rechner der Anwendung** kommt hinein: eine Anfrage von einer
  Loopback-Adresse, an `localhost`, einen Namen darunter oder eine Loopback-Adresse, ohne einen
  Header, den ein Proxy hinzufügt. Anfragen über einen Proxy, etwa in einem Docker-Aufbau, kommen
  nicht hinein. Ein Proxy auf demselben Rechner, der den Host auf `localhost` umschreibt und keinen
  dieser Header hinzufügt, ist von einem lokalen Browser nicht zu unterscheiden: Setze dort
  `DEVTOOLS_LOCAL=false`, dann lässt nur noch der Schlüssel jemanden hinein.
- **Alle anderen geben den Schlüssel** `DEVTOOLS_KEY` einmal unter `/_devtools/login` ein. Der
  Schlüssel steht nie in einer URL. Ein verschlüsseltes `HttpOnly`-Cookie hält ihn 12 Stunden; die
  Anwendung prüft das selbst. Es geht nur an dieselbe Website und bei HTTPS nur über HTTPS; ein
  neuer Schlüssel meldet alle ab. Mehr als fünf falsche Schlüssel in der Minute nimmt die Seite
  von einer Adresse nicht an. Sie antwortet auf Deutsch oder Englisch, wie der Browser es
  bevorzugt.
- **Ein Gate**, falls die Anwendung eines setzt, hat das letzte Wort, etwa damit nur ihre
  Administratoren hineinkommen. Es sieht die Anfrage, nachdem die Sitzung begonnen hat, kann also
  fragen, wer angemeldet ist. Ein Gate, das scheitert, zählt als Nein:

```rust
use laravel::http::Request;
use laravel_rust_devtools::{DevtoolsGate, DevtoolsServiceProvider};

struct Administrators;

impl DevtoolsGate for Administrators {
    async fn allows(&self, request: &Request) -> laravel::Result<bool> {
        let user: Option<User> = request.user().await?;
        Ok(user.is_some_and(|user| user.is_admin))
    }
}

providers.add(DevtoolsServiceProvider::new().with_gate(Administrators));
```

| Variable | Standard | Wirkung |
| --- | --- | --- |
| `DEVTOOLS_ENABLED` | nicht gesetzt | `false` schaltet die DevTools ab. `true` verlangt sie: Läuft ein Build mit Debug-Assertions dann mit einem anderen `APP_ENV` als `local`, startet er nicht; die Tests der Anwendung sind ausgenommen. Ein Build ohne sie enthält nichts, das starten könnte, und übergeht die Variable. |
| `DEVTOOLS_ERROR_TEXT` | `false` | Zeichnet auf, was Fehler sagen; das kann Werte zitieren. Diese Texte sieht jeder, der die Traces lesen kann, in der Leiste wie über den MCP-Server. |
| `DEVTOOLS_KEY` | nicht gesetzt | Der Schlüssel, der einen Browser auf einem anderen Rechner hineinlässt, 32 bis 72 Zeichen; `openssl rand -hex 24` erzeugt einen. Ein Build mit Debug-Assertions startet mit einem kürzeren oder längeren nicht. Ohne ihn gibt es keine Login-Seite. |
| `DEVTOOLS_LOCAL` | `true` | `false` lässt auch einen Browser auf dem Rechner der Anwendung nur noch mit dem Schlüssel hinein. |

Wird der Server mit Strg+C beendet, gehen die Traces der Anfragen verloren, die noch nicht
geschrieben waren.

## Lizenz

MIT, siehe [LICENSE](LICENSE).
