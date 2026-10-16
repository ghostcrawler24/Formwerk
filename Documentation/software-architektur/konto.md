# Formwerk-Konto

**Stand:** Beschlossen am 16.10.2026 für das MVP, nicht gebaut. Wird **als Letztes** gebaut, spätestens im Feinschliff vor dem User Testing (siehe [`docs/plan.md`](../../docs/plan.md), M17).

Formwerk bekommt ein eigenes Konto. Man meldet sich mit **E-Mail** oder mit dem **Google-Konto** an.

## Wofür

| Zweck | Was es bringt |
| --- | --- |
| **Einstellungen synchronisieren** | [Arbeitsumgebung und Werkzeug-Voreinstellungen](../ui/ui-README.md#einstellungen) sind auf allen Rechnern des Nutzers gleich. Sie bleiben lokal gespeichert; das Konto gleicht sie nur ab. |
| **Lizenz** | Das Konto legt fest, wer Formwerk nutzen darf. |
| **Vorbereitung Web und iPad** | Dort braucht es ohnehin ein Konto, weil das Projekt nicht lokal liegt (siehe [Plattformen](plattformen.md)). |

**Nicht** wofür: Die KI läuft weiter über die API-Keys des Nutzers (siehe [KI-Anbieter und Zugang](ki-aenderungsablauf.md#ki-anbieter-und-zugang)), Git weiter über GitHub (siehe [Git-Struktur](../git-struktur/git-struktur-README.md#umfang-im-mvp)). Das Konto speichert keine Projekte.

## Regeln

- **Gehosteter Dienst statt eigener Server:** Anmeldung, Nutzerdaten und Passwort-Reset übernimmt ein fertiger Dienst (z. B. Supabase, Firebase oder Clerk). Welcher, wird beim Bauen festgelegt.
- **Austauschbar** hinter `trait AccountService` (siehe [Modularität](software-architektur-README.md#modularität)), damit der Dienst gewechselt werden kann.
- **Ohne Internet** läuft Formwerk weiter. Das Projekt und Git sind lokal; nur der Abgleich der Einstellungen wartet, bis wieder eine Verbindung besteht.
- **In der Oberfläche:** Anmelden und Konto erstellen auf der [Startseite](../ui/ui-README.md#startseite). Verwaltet wird das Konto unter *Einstellungen › Konten*, zusammen mit den KI-Zugängen (API-Keys, Verbrauch, Kosten) und dem GitHub-Konto.

## Offen

- **Beim Bauen festzulegen:** der Dienst; wie lange eine Lizenz ohne Internet gilt; welche Einstellungen genau synchronisiert werden
- **API-Keys synchronisieren:** ja oder nein. Sie liegen im Schlüsselbund; sie über das Konto abzugleichen, hieße, sie verschlüsselt beim Dienst zu speichern.
