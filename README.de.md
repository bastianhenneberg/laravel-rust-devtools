# Laravel Rust DevTools

Entwicklerwerkzeuge für Anwendungen mit [Laravel for Rust](https://laravel.com/rust): eine Pille unten
auf jeder Seite mit deren letzter Anfrage und ein Panel mit dem Verlauf der Anfragen,
Konsolenbefehle, Jobs und geplanten Aufgaben der Anwendung, jeweils mit Zeitleiste, Abfragen,
Log-Zeilen, ausgehendem HTTP, Cache, Mail und Fehlern. Sie läuft nur in der Entwicklung,
Release-Builds enthalten nichts davon.

Dies ist ein Community-Paket. Es stammt nicht von Laravel, wird nicht von Laravel gepflegt und ist
nicht offiziell von Laravel. English: [README.md](https://github.com/bastianhenneberg/laravel-rust-devtools/blob/main/README.md)

**Frühe Version.** Dieses Paket ist jung, seine API kann sich bis 1.0 noch ändern. Die Versionen folgen semver: Eine Änderung, die bestehenden Code bricht, kommt mit einer neuen Minor-Version (0.x) und einem Eintrag in CHANGELOG.md. Es ist bereits in einer echten Anwendung im Einsatz. Sicherheitslücken bitte vertraulich melden, wie in [SECURITY.md](https://github.com/bastianhenneberg/laravel-rust-devtools/blob/main/SECURITY.md) beschrieben.

![Das Panel: links der Verlauf, rechts die Abfragen einer Anfrage, mit dem Hinweis auf ein wahrscheinliches N+1](https://raw.githubusercontent.com/bastianhenneberg/laravel-rust-devtools/main/docs/images/sql-de.png)

## Voraussetzungen

- laravel-rust 0.3 (eine Anwendung auf laravel-rust 0.2 bleibt bei Version 0.5 dieses Crates, eine auf 0.1
  bei Version 0.2.1)
- Rust 1.99 oder neuer
- Kein Node und keine eigene Datenbank: Der Verlauf liegt in Dateien, und die Skripte der Pille und
  des Panels sind ins Crate eingebaut. Der Schalter liegt im Feature-Store der Anwendung (siehe
  [Migrieren](#3-migrieren)).
- Das Crate hat keine Cargo-Features.

## 1. Installieren

```shell
cargo add laravel-rust-devtools
```

Die DevTools zeichnen in `storage/devtools` auf; alle Prozesse der Anwendung teilen sich dieses
Verzeichnis. Es gehört in die `.gitignore` der Anwendung:

```gitignore
/storage/devtools
```

Einen Befehl `devtools:ui` gibt es nicht: Pille und Panel sind keine Seiten der Anwendung und kommen
fertig gebaut mit dem Crate.

## 2. Provider registrieren

Den Service-Provider in `src/app.rs` registrieren. In einer neuen Anwendung hat `src/app.rs` noch
kein `with_providers`: Es kommt in die Kette, die mit `Application::configure()` beginnt.

```rust,no_run
use laravel::Application;
use laravel_rust_devtools::DevtoolsServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(DevtoolsServiceProvider::new());
    })
# ;
```

## 3. Migrieren

Der Verlauf liegt in Dateien unter `storage/devtools`, nicht in der Datenbank. Der
[Schalter](#ausschalten) liegt im Feature-Store der Anwendung, unter `devtools`: Mit dem Store
`database`, der Vorgabe, sobald laravel-rust einen Datenbanktreiber hat, braucht die Anwendung die
Tabelle `features`. Hat sie noch keine, leg eine Migration mit dem Makro des Frameworks an und
migriere:

```rust,no_run
// database/migrations/2026_01_01_000000_create_features_table.rs
laravel::feature::table!();
```

Eine Anwendung ohne Datenbank nutzt den Store `memory` und braucht nichts; dort gilt der Schalter,
bis der Prozess endet. Ein Schalter, den der Store nicht liefern kann, etwa ohne die Tabelle, gilt
als aus, und der Prozess schreibt das einmal als Warnung ins Log, bis er ihn wieder lesen kann.

## 4. Benutzer anbinden

Die DevTools kennen die Benutzer und Rollen der Anwendung nicht: Wer sie sieht, entscheiden die
Regeln unten und, falls die Anwendung eines setzt, ihr `DevtoolsGate`.

Wer die DevTools sehen darf, bekommt auf jede Antwort der `web`-Routen einen Header
`x-devtools-trace` mit der ID der Trace und einen Header `Server-Timing` mit ihren Abfragen und
ihrer Dauer. Eine HTML-Seite bekommt außerdem das Skript der Leiste vor `</body>`. Downloads,
gestreamte Antworten, Teilantworten, komprimierte Seiten und Seiten über 5 MB bleiben, wie sie sind. Alle anderen
bekommen nichts davon, und für sie gibt es die Routen der DevTools unter `/_devtools` nicht: Vor dem
Routing, der Sitzung und der CSRF-Prüfung entscheiden die DevTools nach den Regeln unten, ob eine
Anfrage sie erreicht, und jede andere geht unverändert weiter. Die Anwendung beantwortet sie wie
jeden Pfad, den keine Route nimmt, mit ihrer eigenen Fallback, ihren Cookies, ihrer CSRF-Prüfung
und ihrem `Allow`-Header. Die Routen liegen in Wahrheit unter `/_devtools-routes`, und eine Anfrage
für diesen Pfad geht ebenfalls als unbekannte weiter: Fremde hält diese Entscheidung draußen, kein
geheimer Pfad. Keine Seite, Datei und kein API-Abruf der DevTools wird die Seite, die sich die
Sitzung merkt: `Redirect::back()` ohne `Referer` kehrt zur letzten Seite der Anwendung zurück, nie
zum Panel oder zum JSON der Leiste. Dafür kennzeichnen die DevTools die `GET`- und
`HEAD`-Anfragen, die sie zu ihren Routen durchlassen, mit `Sec-Purpose: prefetch`; einen Prefetch
merkt sich die Sitzung nie. Wen das Gate abweist, behandelt die Sitzung wie auf einem Pfad, den
keine Route nimmt.

- **Ein Browser auf dem Rechner der Anwendung** kommt hinein: eine Anfrage, deren Verbindung von
  einer Loopback-Adresse kommt, mit einem `Host`-Header, der `localhost`, einen Namen darunter oder
  eine Loopback-Adresse nennt, und ohne einen der Header, die ein Proxy hinzufügt. Eine Anfrage
  ohne genau einen gültigen `Host`-Header kommt nicht hinein, ebenso wenig eine, deren Ziel einen
  anderen Host nennt (`GET http://example.com/…`), oder eine über einen Proxy auf einem
  anderen Rechner oder in einem anderen Container, etwa in einem Docker-Aufbau.

  Ein Proxy oder Tunnel **auf demselben Rechner**, der an `127.0.0.1` oder `localhost` weiterleitet,
  ist von einem lokalen Browser allerdings nicht zu unterscheiden: nginx mit
  `proxy_pass http://127.0.0.1:8000;`, das `Host: 127.0.0.1:8000` schickt (und mit
  `proxy_set_header Host $host;` den Client von außen den Host selbst wählen lässt, `localhost`
  eingeschlossen), ein Vite- oder
  Node-Proxy, `ssh -L`, `socat`, `kubectl port-forward`. Seine Anfragen kommen von einer
  Loopback-Adresse, und die Header `Forwarded` und `X-Forwarded-*` eines Proxys, dem die Anwendung
  nicht vertraut, entfernt das Framework, bevor eine Middleware läuft. Wo ein solcher Proxy läuft,
  setze `DEVTOOLS_LOCAL=false`, dann lassen nur noch der Schlüssel oder ein einlassendes Gate
  jemanden hinein. Oder vertraue
  dem Proxy, `trust_proxies(["127.0.0.1"])`, und lass ihn `X-Forwarded-For` schicken (in nginx
  `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`): Dieser Header bleibt dann
  erhalten und schließt seine Anfragen aus.
- **Alle anderen geben den Schlüssel** `DEVTOOLS_KEY` einmal unter `/_devtools/login` ein. Der
  Schlüssel steht nie in einer URL, und das Cookie, das der Browser behält, enthält ihn nicht: Es
  enthält, wann es ausgestellt wurde, und einen HMAC-SHA256 dieser Zeit und des Schlüssels unter
  `APP_KEY`, zusätzlich verschlüsselt. Es lässt 12 Stunden lang hinein, was die Anwendung selbst
  prüft, ist `HttpOnly`, geht nur an dieselbe Website und bei HTTPS nur über HTTPS; ein neuer
  Schlüssel oder ein neuer `APP_KEY` meldet alle ab. Die Seite nimmt in der Minute fünf falsche
  Schlüssel von einer Adresse an, der, von der die Verbindung kommt, gleich welchen Client ein Proxy
  nennt. Hinter einem Proxy haben alle Clients die Adresse des Proxys, deshalb bekommt ein Browser,
  der den Schlüssel einmal eingegeben hat, ein zweites Cookie, `devtools_device`, wie es OWASPs
  [Device Cookies](https://owasp.org/www-community/Slow_Down_Online_Guessing_Attacks_with_Device_Cookies)
  vorsehen: 30 Tage lang zählen seine falschen Schlüssel für sich, fünf in der Minute, und falsche
  Schlüssel von anderen hinter dem Proxy halten ihn nicht ab. Dieses Cookie lässt niemanden hinein;
  es ist wie das Cookie des Schlüssels signiert, nur für diesen Zweck, geht nur an die
  Anmeldeseite, und ein neuer Schlüssel oder `APP_KEY` macht es ungültig. Die Seite antwortet auf
  Deutsch oder Englisch, je nachdem, was der Browser zuerst nennt.
- **Ein einschränkendes Gate** (`with_gate`), falls die Anwendung eines setzt, hat das letzte Wort,
  etwa damit nur ihre Administratoren hineinkommen. Es sieht die Anfrage, nachdem die Sitzung
  begonnen hat, kann also fragen, wer angemeldet ist. Ein Gate, das scheitert, zählt als Nein. Wen
  es abweist, der bekommt eine Antwort ohne etwas von dem, was die DevTools halten: `404`, vor
  jeder CSRF-Prüfung, oder für eine Methode, die eine Route nicht hat, `405` und für `OPTIONS`
  `200`, jeweils mit `Allow`. Das Gate verbirgt ihren Inhalt vor jemandem, den die Regeln
  hineinlassen, auf dem Rechner oder mit dem Schlüssel, nicht, dass es sie gibt:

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

## 5. Was nur deine Anwendung weiß

Ob ihre eigenen Benutzer ohne Schlüssel hineinkommen, welche heruntergeladenen Crates aufgezeichnet
werden und ob sie selbst etwas zu den DevTools zeigt.

**Ein einlassendes Gate** lässt selbst hinein: Wen es erlaubt, der kommt zusätzlich zu denen auf
dem Rechner oder mit dem Schlüssel hinein, etwa die Administratoren der Anwendung in einem
Browser hinter einem Proxy, ohne Schlüssel. Der Rechner und der Schlüssel bleiben ein zweiter Weg
hinein, was immer das Gate sagt. Weil das Gate erst gefragt werden kann, wenn die Sitzung
begonnen hat, nehmen die Routen der DevTools die Anfragen aller an, für die Methoden, die sie
haben, und antworten dem, den das Gate abweist, mit `404`, vor jeder CSRF-Prüfung: mit der
Antwort, die die Anwendung für einen Pfad gibt, den es nicht gibt, solange ihre `web`-Routen mit
einem Fallback enden, der `404` ohne CSRF-Prüfung antwortet, die dort nichts zu schützen hat. Zwei
Routen sind die Ausnahme, `POST /_devtools/logout` und `DELETE /_devtools/api/traces`: Seit
laravel-rust 0.3 erreicht ein Pfad, den keine Route nimmt, den Fallback nur mit `GET` und `HEAD`
und bekommt für andere Methoden die nackte `404` des Routers mit `Allow`-Header und ohne Sitzung,
während diese beiden nach dem Start der Sitzung antworten, mit ihrem Cookie und ohne `Allow`.
Daran kann, wen das Gate abweist, erkennen, dass es die DevTools gibt, bekommt aber nichts von dem,
was sie halten. Mit einem anderen Fallback oder ohne einen gilt dasselbe für jede Route: eine `404`
ohne etwas von den DevTools, deren Cookies sich von denen eines Pfads unterscheiden, den es nicht
gibt. Mit `APP_DEBUG=true` gilt das auch für die Fehlerseite eines
Fehlers vor dem Gate oder in ihm, etwa wenn der Sitzungsspeicher nicht erreichbar ist: Sie nennt
die Route:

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

// Am Ende von src/routes/web.rs:
route
    .fallback(async || laravel::abort(404))
    .without_middleware::<PreventRequestForgery>();
#     });
# });
```

Wer hineinkommt, durchläuft auf den Routen der DevTools die CSRF-Prüfung des Frameworks in ihrer
Grundform, nicht eine, die die Anwendung an ihre Stelle gesetzt hat, etwa `origin_only`.

Soll ein Crate dazukommen, das Cargo heruntergeladen hat, etwa ein Paket von crates.io, wird es
genannt:

```rust,no_run
# use laravel_rust_devtools::DevtoolsServiceProvider;
# laravel::Application::configure().with_providers(|providers| {
providers.add(DevtoolsServiceProvider::new().with_crates(["laravel-rust-permissions"]));
# });
```

Seine Zeilen gelten dann nach denselben Regeln: maskiert nach Feldnamen, sonst wie geschrieben.
Nur Crates nennen, deren Zeilen keine Werte tragen, die nicht jeder sehen soll, der die Traces lesen
kann. Die Bibliotheken, die [Was ein Trace aufzeichnet](#was-ein-trace-aufzeichnet) nennt, bleiben
auch benannt draußen.

Eine Anwendung, die selbst etwas zu den DevTools anbietet, etwa einen Schalter für ihr Gate, fragt
vorher `DevtoolsServiceProvider::runs_with(config)`, damit sie nichts davon zeigt, wo sie nicht
laufen. In ihren Tests, die sie nie laufen lassen, macht `DEVTOOLS_ENABLED=true` die Antwort zu
`true`. Das gehört dorthin, wo die Tests die Anwendung bauen, etwa in `with_envs`, nicht in die
`.env`: Ohne `.env.testing` lesen die Tests die `.env`, und die Antwort hinge vom Rechner ab.

```rust,no_run
# use laravel_rust_devtools::DevtoolsServiceProvider;
# mod app {
#     pub fn configure() -> laravel::foundation::ApplicationBuilder { laravel::Application::configure() }
# }
// Wo die Anwendung ihren Schalter anbietet:
if DevtoolsServiceProvider::runs_with(&laravel::config()) {
    // ...
}

// In tests/, wo die Tests die Anwendung bauen:
app::configure().with_envs([("DEVTOOLS_ENABLED", "true")])
# ;
```

## 6. Einschalten

Die DevTools sind ein Werkzeug für die Entwicklung, kein Modul der Anwendung, und dürfen in
Produktion nie an sein. Sie laufen nur in einem Build mit
Debug-Assertions, wie ihn `cargo run` und `cargo build` standardmäßig bauen, mit `APP_ENV=local`
und solange nicht `DEVTOOLS_ENABLED=false` gesetzt ist. Dann zeichnen sie jede Anfrage, jeden
Konsolenbefehl, jeden Job und jede geplante Aufgabe auf.

Überall sonst fügt der Provider nichts hinzu: nicht in den Tests der Anwendung und nicht in einem
Build ohne Debug-Assertions, wie ihn `cargo build --release` standardmäßig baut, der nichts von den
DevTools enthält: keine Aufzeichnung, keine Routen, keine Leiste, kein Skript. Nur `DevtoolsConfig`
bleibt, mit den Namen ihrer Einstellungen, damit eine Anwendung, die sie in `src/app.rs` setzt, in
beiden Builds baut. Ein solcher Build startet auch mit `DEVTOOLS_ENABLED=true` oder gesetztem
`DEVTOOLS_KEY` und schreibt für jede eine Warnung ins Log, bei jedem Start der Anwendung, also auch
bei jedem Konsolenbefehl wie `schedule:run` jede Minute: Sie werden übergangen, und die Warnung sagt,
wo sie zu entfernen sind. Es entscheidet `debug-assertions`, nicht der Name des Profils: Ein Profil, das sie
einschaltet, ob Release oder nicht, kompiliert die DevTools ein. Dann hält sie nur noch
`APP_ENV=local` aus.

Einen Menüeintrag zum Einhängen gibt es nicht: Die Pille ist auf jeder Seite für alle, die sie
sehen dürfen, und `Shift+Alt+D` blendet sie aus und ein.

### Ausschalten

Wo sie laufen, haben die DevTools einen Schalter für die ganze Installation, an, bis er
ausgeschaltet wird. Eine Anwendung bietet ihn dort an, wo sie ihre übrigen Einstellungen hat, auf
einer eigenen Seite oder als MCP-Werkzeug:

```rust,no_run
# async fn example() -> laravel::Result<()> {
laravel_rust_devtools::deactivate().await?;
laravel_rust_devtools::activate().await?;
let on = laravel_rust_devtools::is_active().await?;
# let _ = on;
# Ok(())
# }
```

Aus sind die DevTools für alle weg, auf dem Rechner der Anwendung und mit dem Schlüssel genauso:
Jeder Pfad unter `/_devtools`, auch die Anmeldeseite, antwortet wie einer, den es nicht gibt, keine
Seite bekommt die Pille, und nichts wird aufgezeichnet. Der Verlauf bleibt und ist wieder da, sobald
sie wieder an sind. Der Schalter liegt unter `devtools` im [Feature-Store](#3-migrieren), und jeder
Prozess liest ihn:

- wenn er startet;
- mit jeder Anfrage an die DevTools, die jede Seite mit der Pille stellt, damit sie dort sofort weg
  sind;
- solange er sie als aus kennt, mit einer Seite höchstens alle 30 Sekunden, damit sie von selbst
  wiederkommen, auch nach einem Start, als die Datenbank noch nicht erreichbar war;
- der Prozess, der schaltet, mit seiner nächsten Anfrage, damit ein Schalten in einer Transaktion,
  die zurückgerollt wird, nichts ändert;
- ein Queue-Worker nach jedem Job; der Scheduler vor jeder Aufgabe.

Ein Schalter, den der Store nicht liefern kann, gilt als aus, und der Prozess schreibt das einmal als
Warnung ins Log, bis er ihn wieder lesen kann.

## Was ein Trace aufzeichnet

Jede Anfrage, jeder Konsolenbefehl, jeder Job, jede geplante Aufgabe, jeder Workflow-Schritt und
jeder Tick wird zu einem Trace: die Spans und Log-Zeilen darin ab `DEBUG`, vom Framework, von den
eigenen Crates der Anwendung und von den Paketen, die sie aus einem Pfad baut. Ein Trace behält
höchstens 1 000 Spans und 500 Log-Zeilen und zählt die, die er weglässt; ein längerer Wert wird
nach 4 KiB abgeschnitten.

Werte werden aufgezeichnet, wie sie geschrieben wurden, mit diesen Ausnahmen:

- Ein Feld, dessen Name nach einem Geheimnis klingt, wird als `[masked]` aufgezeichnet, nach der
  Liste, die sich die Pakete von Laravel for Rust in `laravel-rust-support` teilen
  (`is_secret_name`): ein Name, der `passw`, `secret`, `token`, `crypt`, `credential`,
  `authorization`, `bearer`, `cookie`, `certificate`, `signature`, `session`, `sessid`,
  `api_key`, `apikey` oder `private_key` enthält, ein Wort wie `pin`, `otp` oder `jwt` hat oder
  auf `key` oder `code` endet, etwa `x-api-key`, `session_id` oder `recovery_codes`, aber nicht
  `primary_key` oder `zip_code`.
- In jedem anderen Text, der Meldung einer Log-Zeile und einem Feld mit gewöhnlichem Namen, wird ein
  Geheimnis, das sich an seiner Form zeigt, für sich maskiert: das Token nach `Bearer `, die
  Zugangsdaten nach `Authorization: Basic `, ein JSON Web Token, signiert oder verschlüsselt, ein
  privater Schlüssel in PEM und das Passwort einer URL (`postgres://app:[masked]@db/app`), auch
  eines mit rohem `/` oder `@`, nicht aber eines mit rohem Leerzeichen, das bleibt, wie es
  geschrieben wurde; hat auch der Pfad der URL ein `@`, wird mehr von ihr maskiert. Ebenso ein
  API-Schlüssel mit dem Präfix eines Dienstes, das Präfix bleibt stehen, damit man sieht, wessen
  Schlüssel es war: die Tokens von GitHub und GitLab (`ghp_[masked]`, `github_pat_…`, `glpat-`), die
  geheimen, eingeschränkten und Webhook-Schlüssel von Stripe (`sk_live_`, `rk_prod_`, `whsec_` …),
  die Zugangsschlüssel-IDs von AWS (`AKIA`, `ASIA`, `ABIA`, `ACCA`), die Tokens von Slack (`xoxb-`,
  `xoxp-`, `xoxa-`, `xoxr-`, `xoxs-`, `xoxe-`, `xapp-`), die API-Schlüssel von Google (`AIza`), die
  Tokens von npm und Hugging Face (`npm_`, `hf_`) und die Schlüssel von OpenAI und Anthropic
  (`sk-proj-`, `sk-svcacct-`, `sk-admin-`, `sk-ant-`), auch direkt nach einem kodierten oder
  escapten Zeichen wie `%3D` oder `\n`. Jedes andere Geheimnis dort, etwa ein Passwort in einem Satz
  oder ein Schlüssel ohne eigene Form, wird aufgezeichnet, wie es geschrieben wurde.
- Der Pfad einer Anfrage verliert jedes Segment, das wie ein Token aussieht, eine Folge von
  mindestens 16 Buchstaben und Ziffern mit beidem darin, etwa das in `/reset-password/[masked]`: im
  Namen des Traces, in `path` und `url.path` und in der Zeile, die die Anfrage beendet; die `route`
  des Traces nennt es weiter (`/reset-password/{token}`). Wörter, Zahlen und UUIDs bleiben, eine ID
  wie eine ULID, deren Folge so lang ist, wird dagegen maskiert. Ein Token nur aus Buchstaben oder
  nur aus Ziffern, oder eines, dessen Folgen kürzer bleiben, weil `-` oder `_` sie teilen, bleibt,
  wie es geschrieben wurde: Halte Tokens wo möglich aus Pfaden heraus, im Body eines `POST`.
- Was die Fehler des Frameworks sagen, und jedes Feld namens `error`, wird als `[masked]`
  aufgezeichnet, bis `DEVTOOLS_ERROR_TEXT=true` gesetzt ist: Ein Trace behält die Art des Fehlers,
  wo er entstand und wann.
- Was eine Mail, SMS oder ein Broadcast sagt, bleibt draußen: Ein Trace behält, welche Nachricht es
  war, nicht Empfänger, Betreff, Text oder Inhalt.
- Bibliotheken, deren Zeilen Werte tragen, werden nie aufgezeichnet: die Datenbanktreiber des
  Frameworks `tokio_postgres`, `mysql_async`, `mysql_common` und `rusqlite`, dazu `sqlx` und jedes
  Crate namens `sqlx_*` (das SQL einer Abfrage mit seinen Parametern oder Werten), `lettre` (das
  SMTP-Gespräch) und `aws_smithy_runtime` (der Schlüssel eines S3-Objekts). Erkannt werden heruntergeladene Crates
  daran, wo Cargo ihre Quellen ablegt; ein Build, der sie anderswo hat, etwa mit `cargo vendor`, Nix
  oder `--remap-path-prefix`, zeichnet auch die Zeilen anderer heruntergeladener Crates auf.

## Die Pille

Das Skript, `/_devtools/launcher.js`, setzt eine Pille unten auf die Seite. Sie zeigt die letzte
Anfrage der Seite mit Methode, Pfad, Status, Dauer und Zahl der Abfragen, dazu, was einen Blick
lohnt: einen Serverfehler, Log-Zeilen ab `warn`, eine mehrfach ausgeführte Abfrage. Sie folgt jeder
Anfrage, die die Seite mit `fetch` oder `XMLHttpRequest` stellt, auch Inertias Besuchen, und zählt
die seit dem Laden der Seite. Man zieht sie an jeden Rand; die Pfeiltasten auf ihrem Logo tun das
auch, und das Logo klappt sie ein. `Shift+Alt+D` blendet sie aus und wieder ein. In einem Fenster
schmaler als 768 Pixel, etwa auf dem Handy, beginnt sie am rechten Rand, wo sie nur verdeckt, was
vorbeirollt, und zeigt in Ruhe nur ihr Logo; ein Tipp auf das Logo öffnet das Panel. In einer
senkrechten Pille bricht die Dauer in eine zweite Zeile um. Auf einer deutschen Seite spricht sie
Deutsch, sonst Englisch, und sie folgt dem hellen oder dunklen Modus des Systems.

Die Pille lebt im Shadow Root eines eigenen Elements zwischen `<head>` und `<body>`: Die Stile der
Seite erreichen sie nicht, und ihre erreichen die Seite nicht. Um die Anfragen zu sehen, umhüllt
sie `fetch` und `XMLHttpRequest` der Seite und liest nur die Antworten vom Ursprung der Anwendung.
Das Skript ist ins Crate eingebaut; eine Anwendung braucht dafür kein Node.

Unter einer `Content-Security-Policy` funktioniert die Pille weiter. Ihre Stile sind ein
übernommenes Stylesheet (`adoptedStyleSheets`), das ein `style-src` ohne `'unsafe-inline'` erlaubt.
Das Skript-Tag trägt die Nonce der Skripte der Seite, aus dem Header der Richtlinie oder, für eine
Richtlinie in einem `<meta>`-Tag, aus einem `<script nonce>` der Seite. Eine Richtlinie, die weder
`'self'` noch eine Nonce erlaubt, etwa eine mit nur Hashes oder mit `'strict-dynamic'` ohne Nonce,
sperrt den Launcher aus; das Log der Anwendung sagt das dann einmal. Solange jemand in einem Feld
der Seite tippt, gehört `Shift+Alt+D` der Seite, und gedruckt wird die Pille nicht.

Hat die Seite `fetch` vor dem Launcher umhüllt, sieht ihre Hülle auch die Anfragen des Launchers:
bis zu sieben je Anfrage der Seite an `/_devtools/api/traces/…`, solange deren Trace geschrieben
wird. Ein Logger oder Fehlertracker der Seite kann sie melden.

## Das Panel

Das Logo der Pille öffnet das Panel, unten am Fenster angedockt oder, in einem Fenster schmaler als
768 Pixel, über das ganze Fenster. Seine Oberkante ändert die Höhe, mit der Maus oder den
Pfeiltasten, und der Browser merkt sie sich. `Escape` außerhalb eines Eingabefelds, sein
Schließen-Knopf, das Logo und `Shift+Alt+D` schließen es.

Links steht der Verlauf: jeder aufgezeichnete Trace aller Prozesse der Anwendung, die neueste
zuerst, mit Art, Status, Dauer, Abfragen und dem, was einen Blick lohnt, zu filtern nach Art, zu
durchsuchen und auf die mit Hinweisen einzugrenzen. Solange das Panel offen ist, zeigt es den Trace
der neuesten Antwort der Seite, bis eine andere gewählt wird. Vor dem Leeren des Verlaufs fragt es
nach. Einem Browser, den die DevTools nicht mehr einlassen, sagt es das, und hat die Anwendung einen
Schlüssel, zeigt es auf die Login-Seite.

Ein Trace hat sechs Ansichten:

- **Übersicht**: was lief und was geloggt wurde, nach Art und Stufe, die Felder der Arbeit und was
  der Trace ausgelassen hat. Zeit, die die Arbeit außerhalb jedes Spans verbrachte, etwa beim
  Hashen eines Passworts, wird genannt.
- **Zeitleiste**: die Spans auf einer Zeitachse, jeder im Span um ihn eingerückt, die Log-Zeilen als
  Marken. Ein Span zeigt Art, Target, Beginn, Dauer, Felder und die Zeilen, die in ihm geschrieben
  wurden.
- **SQL**: die Abfragen der Reihe nach oder nach Anweisung. Markiert werden eine Anweisung, die
  mehrfach lief, langsame Abfragen (ab 100 ms), fehlgeschlagene und Transaktionen mit Beginn, Commit
  oder Rollback. Dasselbe `SELECT` dreimal oder öfter im selben Span oder in Aufrufen derselben
  Funktion (einer `#[tracing::instrument]`-Funktion, die je Zeile aufgerufen wird) nennt es als
  wahrscheinliches N+1. Dieselbe Abfrage aus Funktionen mit verschiedenen Namen wird nur als
  mehrfach ausgeführt markiert.
- **Logs**: die Zeilen, gefiltert nach Stufe und Text.
- **Weitere**: ausgehendes HTTP, Cache, Redis, Mail, SMS und verschachtelte Arbeit, nach Art.
- **Fehler**: die fehlgeschlagene Arbeit, auch eine Antwort mit Serverfehler, ihre fehlgeschlagenen
  Spans und die Zeilen auf `error`.

Aus jeder Ansicht öffnet ein Knopf einen Span in der Zeitleiste.

![Die Zeitleiste einer Anfrage, dunkel](https://raw.githubusercontent.com/bastianhenneberg/laravel-rust-devtools/main/docs/images/timeline-de-dark.png)

**Für KI kopieren** legt den Trace als Markdown in die Zwischenablage, für eine Frage an eine KI:
was er war und wie er endete, seine Zeitleiste, seine Abfragen nach Anweisung mit dem, was auffällt,
was fehlschlug, die Zeilen ab `warn` und die Felder der Arbeit. Es nimmt die ersten 60 Spans und
die ersten 30 Anweisungen, fehlgeschlagenen Spans und Zeilen, zählt den Rest und endet bei 100 000
Zeichen mit einem Hinweis. Darin steht, was das Panel zeigt,
maskiert wie aufgezeichnet, und nicht mehr: Ein Wert in einer Meldung oder in einem Feld mit
gewöhnlichem Namen wird kopiert, wie er geschrieben wurde. Also lesen, bevor man es irgendwohin
schickt. Über einfaches HTTP, außer auf `localhost`, gibt der Browser dem Panel keine
Zwischenablage; es sagt das dann. **Als JSON exportieren** speichert den Trace so, wie die API der
DevTools sie geliefert hat.

Das Panel ist eine eigene Seite, `/_devtools`, in einem Rahmen: Die Stile der Anwendung erreichen
es nicht, und es läuft unter einer eigenen `Content-Security-Policy`, nur mit eigenem Skript und
eigenen Stilen, gerahmt nur von Seiten der Anwendung. Es spricht Deutsch oder Englisch und kennt
hell, dunkel und die Einstellung des Systems. Skript und Stile sind ins Crate eingebaut; die
Lizenzen der Pakete darin stehen in `dist/THIRD-PARTY-LICENSES.txt`.

## Die Routen

Alle unter `/_devtools`, für alle, die die DevTools sehen dürfen, solange sie
[eingeschaltet](#ausschalten) sind; für alle anderen, und für alle, solange sie aus sind, gibt es
sie nicht.

| Methode | Pfad | Wirkung |
| --- | --- | --- |
| `GET` | `/_devtools` | Das Panel, eine eigene Seite in einem Frame |
| `GET` | `/_devtools/launcher.js` | Das Skript der Pille, das die Seiten der Anwendung bekommen |
| `GET` | `/_devtools/panel.js`, `/_devtools/panel.css` | Skript und Styles des Panels |
| `GET` | `/_devtools/api/traces` | Der Verlauf als JSON, der neueste zuerst; `kind` und `limit` grenzen ihn ein |
| `GET` | `/_devtools/api/traces/{id}` | Ein Trace als JSON |
| `GET` | `/_devtools/api/traces/{id}/summary` | Was die Pille von einem Trace zeigt |
| `DELETE` | `/_devtools/api/traces` | Leert den Verlauf; `204` |
| `GET`, `POST` | `/_devtools/login` | Die Seite für den Schlüssel, nur mit gesetztem `DEVTOOLS_KEY` |
| `POST` | `/_devtools/logout` | Vergisst das Cookie des Schlüssels |

## Ohne Inertia

Die DevTools brauchen weder Inertia noch React noch sonst ein Frontend der Anwendung. Die Pille
kommt in jede HTML-Seite der `web`-Routen, wie auch immer die Anwendung sie rendert, und das Panel
ist eine eigene Seite. Eine Anwendung, die eine eigene Ansicht des Verlaufs baut, liest ihn als JSON
unter `/_devtools/api/traces`.

## Konfiguration

| Variable | Standard | Wirkung |
| --- | --- | --- |
| `DEVTOOLS_ENABLED` | nicht gesetzt | `false` schaltet die DevTools ab. `true` verlangt sie: Läuft ein Build mit Debug-Assertions dann mit einem anderen `APP_ENV` als `local`, startet er nicht; die Tests der Anwendung sind ausgenommen. Ein Build ohne sie enthält nichts, das starten könnte: Er übergeht die Variable und schreibt eine Warnung ins Log. Jeder andere Wert als ein Ja oder ein Nein hält die Anwendung an. |
| `DEVTOOLS_ERROR_TEXT` | `false` | Zeichnet auf, was Fehler sagen; das kann Werte zitieren. Diese Texte sieht jeder, der die Traces lesen kann, so wie die API der DevTools unter `/_devtools/api` sie ausgibt. |
| `DEVTOOLS_KEY` | nicht gesetzt | Der Schlüssel, der einen Browser auf einem anderen Rechner hineinlässt, 32 bis 72 Bytes; `openssl rand -hex 24` erzeugt einen. Ein Build mit Debug-Assertions startet mit einem kürzeren oder längeren nicht. Ohne ihn gibt es keine Login-Seite. Ein Build ohne Debug-Assertions übergeht den Schlüssel und warnt im Log, dass er gesetzt ist: Er gehört in keine Umgebung, in der ein solcher Build läuft. |
| `DEVTOOLS_LOCAL` | `true` | `false` lässt auch einen Browser auf dem Rechner der Anwendung nur noch mit dem Schlüssel hinein. |

## Grenzen

Wird der Server mit Strg+C beendet, gehen die Traces der Anfragen verloren, die noch nicht
geschrieben waren. Ein Konsolenbefehl oder ein Job in einem Prozess, der direkt danach endet,
kann seinen Trace selten verlieren: Der Trace wird übergeben, wenn der Span der Arbeit schließt,
und das kann eine Datenbankbibliothek bis nach dem Ende der Arbeit hinauszögern.

Einen Proxy oder Tunnel auf dem Rechner der Anwendung können die DevTools nicht von einem lokalen
Browser unterscheiden: siehe „Ein Browser auf dem Rechner der Anwendung" oben, für
`DEVTOOLS_LOCAL=false` oder einen vertrauten Proxy.

Geplant für spätere Versionen: ein Inspektor für die Anwendung selbst (Routen, Seiten, Schema,
Migrationen, Queues, Feature-Flags, Übersetzungen), Inertia-Props und `EXPLAIN` für eine Abfrage.

## Entwickeln

Das Repository ist ein Workspace: das Crate in `crates/laravel-rust-devtools` und in `frontend/` das
TypeScript der Pille und das React des Panels, mit Vite in das `dist/` des Crates gebaut, das
eingecheckt ist. `docs/images` enthält die Bilder dieser README, aufgenommen von
`frontend/tests/panel-screens.spec.ts`.

```shell
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
cargo package -p laravel-rust-devtools --locked
scripts/rust-like-ci.sh   # die Rust-Jobs der CI mit deren Rust, in Docker
```

Die Tests nutzen eine SQLite-Datenbank im Speicher und brauchen weder `.env` noch Datenbankserver:
die der öffentlichen API in `crates/laravel-rust-devtools/tests/devtools`, die der inneren Abläufe in
`src/tests`.

```shell
cd frontend
npm ci
npm run check   # Typen, Formatierung (oxfmt) und Lints (oxlint); `npm run fmt` formatiert
npm run build   # dieselben Bytes für denselben Lockfile
npx playwright test
```

## Starter-Kit

[laravel-rust-react-starter-kit](https://github.com/bastianhenneberg/laravel-rust-react-starter-kit) ist eine Laravel-for-Rust-Anwendung mit React und Inertia, in der dieses Paket schon eingebaut ist: die Pille und das Panel in der Entwicklung, mit Anfragen, Konsolenbefehlen, Jobs in der Warteschlange und geplanten Aufgaben. Leg damit eine neue App an (Use this template auf GitHub), um das Paket in Aktion zu sehen oder gleich damit anzufangen.

## Lizenz

MIT, siehe [LICENSE](https://github.com/bastianhenneberg/laravel-rust-devtools/blob/main/LICENSE).
