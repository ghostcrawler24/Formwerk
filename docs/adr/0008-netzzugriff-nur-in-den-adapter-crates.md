# Netzzugriff nur in den Adapter-Crates, Lock nicht während des Aufrufs

Formwerk spricht mit einem KI-Anbieter **nur in den Adapter-Crates**: `ai-http` hält den einzigen HTTP-Client (`reqwest`) hinter dem schmalen `trait Transport` („schicke JSON an eine URL mit Kopfzeilen, gib Status und Text zurück“), und jedes Adapter-Crate (`ai-claude`, mit #219 `ai-openai`) ist eine **reine Übersetzung** zwischen den Typen von `ai-provider` und dem JSON des Anbieters um diesen Transport. Der Trait `AiProvider`, der Application Orchestrator und der Project Kernel haben keinen Netzzugriff. Und der **Aufruf des Anbieters hält den Lock des Orchestrators nicht**: Ein Auftrag (`run_ai_order`) und *Prüfen* eines Keys (`check_ai_key`) laufen als freie Funktionen über `&Mutex<Orchestrator>` und sperren ihn nur, um Kontext, Anbieter und Key zu holen und um je ein Werkzeug auszuführen. Gewählt, weil ein Anbieter Sekunden bis Minuten für eine Antwort braucht und der Nutzer währenddessen weiterzeichnen soll, und weil nur so die Übersetzung ohne Netz prüfbar ist und keine Abhängigkeit mit TLS in Crates wandert, die sie nicht brauchen. Beschlossen in der Spec von M10 ([#216](https://github.com/ghostcrawler24/Formwerk/issues/216)), gebaut mit dem Claude-Adapter ([#218](https://github.com/ghostcrawler24/Formwerk/issues/218)); der Lock-Schnitt stammt aus dem Ask-Grundgerüst ([#217](https://github.com/ghostcrawler24/Formwerk/issues/217)).

## Zuschnitt

| Crate | Inhalt | Netz |
| --- | --- | --- |
| `ai-provider` | `trait AiProvider`, Anfrage/Antwort/Fehlerarten, `KeyUse`, `trait SecretStore` mit `MemorySecretStore`, `trait PageFetcher` mit `FetchedPage`/`FetchError` (#230), der geskriptete Fake | nein |
| `http-transport` | `trait Transport` (`post_json`, `send(&HttpRequest)`), `HttpRequest` (`Method`, URL, Kopfzeilen, optionaler JSON-Body), `HttpResponse` (Status, Kopfzeilen, Text; `header(name)` z. B. für `Link`), `HttpReply`, `TransportError`, `HttpTransport` (reqwest blockierend). Weiß nichts von KI oder GitHub ([#408](https://github.com/ghostcrawler24/Formwerk/issues/408)) | ja |
| `ai-http` | reicht den Transport aus `http-transport` durch; `status_failure` (HTTP-Status → `AiError`, für alle KI-Adapter gleich), `HttpPageFetcher` (lädt die Links der Anhänge, #230) | ja (reqwest für den Lader) |
| `ai-claude` | `ClaudeProvider`: Anfrage → JSON der Messages API, Antwort-JSON → `AiResponse` | über `ai-http` |
| `ai-openai` | `OpenAiProvider` (#219): dasselbe für Chat Completions, auch für lokale OpenAI-kompatible Server | über `ai-http` |
| `remote-host` | `trait RemoteHost` für den Dienst des Remote (M9, [#409](https://github.com/ghostcrawler24/Formwerk/issues/409)): Device Flow (`start_sign_in`, `poll_sign_in` mit `SignInPoll`), Konto (`account`), Nutzername für Git an einer Adresse (`git_user`), `AccessToken`, Repositorys (`repositories`, `create_repository`, `repository_page`, [#410](https://github.com/ghostcrawler24/Formwerk/issues/410)) und Issues (`issues`, `issue_comments`, `create_issue`, [#411](https://github.com/ghostcrawler24/Formwerk/issues/411), [#412](https://github.com/ghostcrawler24/Formwerk/issues/412)), Fehlerarten `HostError` (401/403/404/422/5xx/keine Verbindung/unlesbare Antwort, Name vergeben) mit deutschen Meldungen, `FakeRemoteHost` | nein |
| `remote-github` | `GithubHost` (#409): reine Übersetzung der GitHub-API um `Transport` (Device Flow per POST an `github.com/login/…`, REST per GET und POST mit Kopfzeilen an `api.github.com`; alle Seiten einer Liste über `Link`, Pull Requests aus der Issue-Liste gefiltert); Client-ID der OAuth App aus dem Build (`FORMWERK_GITHUB_CLIENT_ID`) | über `http-transport` |
| `version-control-git` | das Git-Protokoll (Fetch, Push, Klonen) über libgit2 mit HTTPS (#409; unter Windows WinHTTP, kein OpenSSL-Build). Der Zugang kommt je Aufruf als `RemoteAccess` (Token als Passwort), libgit2 hält ihn nicht | ja (libgit2) |
| `application-orchestrator` | AI Orchestrator (`ai/`): Kontext, Schleife, Werkzeuge, Konten; GitHub-Konto (`github.rs`), Remote (`remote.rs`: Verbinden, Fetch, Push, Pull, Klonen) und Issues (`issues.rs`) als freie Funktionen ohne Lock während des Netzes | nein |
| `formwerk-desktop` | trägt die Adapter ein, hält die Keys und das GitHub-Token im Schlüsselbund (`keyring`) | über die Adapter |

`crates/geometry/tests/dependency_tree.rs` setzt es durch: `ai-provider`, `remote-host` und `application-orchestrator` dürfen weder `reqwest`/`hyper`/`ureq` noch `keyring` im Baum haben (`remote-host` auch kein libgit2). Die Adapter-Crates und `http-transport` stehen absichtlich nicht in der Liste; ein eigener Test prüft, dass `http-transport` den HTTP-Client hat, aber kein `ai-*`-Crate, kein `version-*`-Crate, kein OpenCascade, libgit2 oder `keyring` im Baum.

**Ein HTTP-Client für alle Adapter ([#408](https://github.com/ghostcrawler24/Formwerk/issues/408)):** Der Transport lag zuerst in `ai-http`; damit der GitHub-Adapter (M9) ihn nutzen kann, ohne vom KI-Code abzuhängen, ist er nach `http-transport` gewandert. `ai-http` reicht ihn durch (`pub use`), die KI-Adapter und ihre Vertragstests blieben unverändert. Neu ist `Transport::send` für Methoden außer POST und für die Kopfzeilen der Antwort (Seitenfolgen über `Link`); der Standard von `send` führt ein POST mit Body über `post_json` aus, damit bestehende Fakes weiter gelten.

**Zwei Wege ins Netz für GitHub ([#409](https://github.com/ghostcrawler24/Formwerk/issues/409), Spec #404):** Die GitHub-API (Anmeldung, Konto, Repositorys, Issues) geht über `remote-host` und den Adapter `remote-github` auf `http-transport`; das Git-Protokoll (Fetch, Push, Klonen; Pull ist Fetch plus Vorspulen oder Merge pro Bauteil, ADR 0016) über libgit2 in `version-control-git`. Beide sind Adapter mit Netz, das Trait `VersionControl` bleibt ohne Netztypen. Das Token liegt im `SecretStore` (Eintrag `github`); der Orchestrator reicht es nur an Adressen weiter, die der Host als seine nennt (`RemoteHost::git_user`). Die Anmeldung fragt GitHub im Abstand, den GitHub vorgibt: Die UI ruft *Status abfragen* nach jedem Abstand auf, jeder Aufruf fragt GitHub einmal ohne Lock; *Abbrechen* während einer Frage verwirft deren Token.

## Links der Anhänge

Die Spec ließ offen, wer die Links eines Auftrags lädt („lädt der Orchestrator selbst“); der Orchestrator hat aber kein Netz. Darum lädt sie **`ai-http` im Auftrag des Orchestrators** ([#230](https://github.com/ghostcrawler24/Formwerk/issues/230)): Der Orchestrator kennt nur `trait PageFetcher` aus `ai-provider` („lade diese Adresse, höchstens so viele Bytes“), macht HTML selbst zu Text und hält die Größengrenzen; die App setzt `HttpPageFetcher` aus `ai-http` mit `set_page_fetcher` ein, mit demselben reqwest wie der Transport (GET, 20 s). So bleibt es bei einem HTTP-Client im ganzen Programm, und die Tests des Orchestrators laden Seiten über einen Fake ohne Netz; `ai-http` prüft seinen Lader gegen einen lokalen `TcpListener` (`tests/fetch.rs`). Ein eigener Lader im Orchestrator hätte `reqwest` in dessen Baum gebracht, was `dependency_tree.rs` verbietet.

## Vertragstests der Adapter

Jedes Adapter-Crate prüft seine Übersetzung in `tests/contract.rs` mit einem Fake-Transport und JSON-Fixtures unter `tests/fixtures/` (wie Seam G für die Geometrie, [ADR 0001](0001-teststrategie.md)): Anfrage mit Werkzeugen, Anhängen und Werkzeugergebnissen → erwartetes HTTP-JSON samt Kopfzeilen; Antwort mit Text und mit Werkzeugaufruf → `AiResponse`; HTTP 401/429/500, unbekanntes Modell und ein Fehler des Transports → Fehlerart. In CI gibt es kein Netz.

## Transport

`reqwest` ohne Standard-Features, mit `blocking`, `native-tls` und `system-proxy`. Blockierend, weil ein Auftrag ohnehin auf einem eigenen Thread läuft; eine zweite async-Laufzeit brächte nichts. `native-tls` statt rustls, weil die Standard-TLS von reqwest 0.13 rustls mit `aws-lc-rs` ist, das C mit CMake baut; `native-tls` nimmt unter Windows SChannel (kein C-Build, die Zertifikate des Systems, auch die eines Firmen-Proxys), unter macOS das Security Framework und unter Linux OpenSSL. Der blockierende Client darf nicht in einer async-Laufzeit entstehen oder senden: Die App erzeugt ihn beim Start und ruft ihn aus eigenen `std::thread`s. Zeitlimit 10 Minuten je Anfrage, weil es kein Streaming gibt (Spec: nicht im MVP).

## Considered Options

- **HTTP im Orchestrator oder im Trait-Crate:** weniger Crates, aber jeder Test des Orchestrators baute TLS mit, und die Übersetzung wäre nur mit Netz oder einem Mock-Server prüfbar.
- **Transport je Adapter-Crate:** kein eigenes Crate `ai-http`, aber jedes Adapter-Crate hätte seinen eigenen HTTP-Code und seine eigene TLS-Wahl. Mit `ai-http` teilen Claude und OpenAI (#219) denselben Transport.
- **Async-Aufruf (`reqwest` async, Tauri-`async` Commands):** passt zu Tauri, aber der Orchestrator ist synchron und hinter einem `std::sync::Mutex`; ein async-Aufruf bräuchte eine Laufzeit im Orchestrator oder eine Brücke. Ein eigener Thread pro Auftrag ist einfacher und genügt für einen Auftrag zur Zeit.
- **Lock während des ganzen Auftrags:** einfacher, aber die UI stünde für die Dauer der Antwort still. Ohne Lock sieht jede Runde das Projekt, wie es dann ist; Werkzeuge laufen unter dem Lock und sehen einen festen Stand.

## Consequences

- Ein neuer Anbieter ist ein neues Crate auf `ai-http` mit eigenen Vertragstests; die App trägt ihn ein (ADR 0003).
- `Cargo.lock` hat mit #218 TLS (`native-tls`, unter Windows `schannel`) und `keyring`; das ändert den Cache-Schlüssel der CI für OpenCascade einmal.
- Ein laufender Aufruf lässt sich nicht abbrechen; *Abbrechen* verwirft seine Antwort (#217).
