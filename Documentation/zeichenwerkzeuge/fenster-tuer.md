# Fenster (`window`) und Tür (`door`)

**Rolle:** Subblock (in einer [Wand](wand.md)) · **Priorität:** 1 · **Stand:** Prototyp (Öffnung); Teile beschlossen am 13.10.2026, für M5 ergänzt am 02.11.2026 (siehe [Beschlossen für M5](#beschlossen-für-m5)); Fenster setzen mit Loch in der Wand gebaut mit [#331](https://github.com/ghostcrawler24/Formwerk/issues/331), Fenster auswählen und einstellen mit [#332](https://github.com/ghostcrawler24/Formwerk/issues/332), Öffnung entlang der Wand verschieben mit [#337](https://github.com/ghostcrawler24/Formwerk/issues/337), Öffnung in eine andere Wand verschieben mit [#338](https://github.com/ghostcrawler24/Formwerk/issues/338), Öffnung entlang der Wand multiplizieren mit [#339](https://github.com/ghostcrawler24/Formwerk/issues/339), Fang auf Wandmitte und Nachbaröffnungen mit [#340](https://github.com/ghostcrawler24/Formwerk/issues/340), Rahmen, Glas, Fensterbank und Einbau mit [#333](https://github.com/ghostcrawler24/Formwerk/issues/333), Laibung und Umschlag einer Wandschicht mit [#343](https://github.com/ghostcrawler24/Formwerk/issues/343), Teilung des Fensters und Fensterband mit [#341](https://github.com/ghostcrawler24/Formwerk/issues/341), Höhe mit Bezug und Anker mit [#334](https://github.com/ghostcrawler24/Formwerk/issues/334) und Tür setzen mit [#335](https://github.com/ghostcrawler24/Formwerk/issues/335), Tür im Detail mit [#336](https://github.com/ghostcrawler24/Formwerk/issues/336) und Panel Prüfung mit In Wand einpassen und Hinweis schmale Tür mit [#347](https://github.com/ghostcrawler24/Formwerk/issues/347) (siehe [Gebaut in M5](#gebaut-in-m5)); Herausragen erlaubt, Berühren Pflicht mit [#432](https://github.com/ghostcrawler24/Formwerk/issues/432), Schiebetür vor der Wand mit [#442](https://github.com/ghostcrawler24/Formwerk/issues/442), Türblatt mit Kassetten mit [#444](https://github.com/ghostcrawler24/Formwerk/issues/444), Eckfenster im Kernel und in der Geometrie mit [#440](https://github.com/ghostcrawler24/Formwerk/issues/440), Eckfenster in der UI mit [#441](https://github.com/ghostcrawler24/Formwerk/issues/441), Rund- und Bogenfenster mit [#439](https://github.com/ghostcrawler24/Formwerk/issues/439), Schiebetür in die Wand mit [#443](https://github.com/ghostcrawler24/Formwerk/issues/443), KI legt Fenster an mit [#433](https://github.com/ghostcrawler24/Formwerk/issues/433), KI legt Türen an und bearbeitet Fenster, Türen und Typen mit [#434](https://github.com/ghostcrawler24/Formwerk/issues/434), Meldungen in der Übersicht der KI mit [#437](https://github.com/ghostcrawler24/Formwerk/issues/437), Kriterien Typ und Wand mit [#438](https://github.com/ghostcrawler24/Formwerk/issues/438), KI kennt die neuen Formen mit [#445](https://github.com/ghostcrawler24/Formwerk/issues/445) und das „Fertig, wenn“ von M5.1 mit [#446](https://github.com/ghostcrawler24/Formwerk/issues/446) (siehe [Gebaut in M5.1](#gebaut-in-m51)), das Übrige nicht gebaut

- **Gehören immer zu einer Wand.** Die Datei liegt im Ordner der Wand, und `hostRef` nennt die Wand.
- **Gemeinsamer Teil `opening`:** `centerDistanceAlongHost` (Abstand der Öffnungsmitte vom Wandanfang), `width` und `height`. Mittig zu messen macht Verschieben und symmetrisches Vergrößern einfach.
- **Einbauposition in der Wandtiefe** (beschlossen am 13.10.2026): Bezug außen, innen, Mitte oder Kernschicht, plus Abstand. Gilt für Fenster und Tür.
- **Teile mit Baustoff:** Rahmen, Glas, Türblatt und Zarge haben jeweils einen [Baustoff](cad-attribute.md#baustoff), der Schnittschraffur und Oberfläche mitbringt.

## Bedienung

### Fenster setzen
<!-- Stichwörter: Fenster einfügen, Brüstung, Fensterband -->
Werkzeug **Fenster** (Taste N), mit der Maus über eine Wand fahren. In der Infobox wählt man den Ankerpunkt (linke Kante, Mitte, rechte Kante). Der erste Klick setzt die Lage (oder den Abstand tippen und Enter), der zweite klickt auf die Seite, die außen sein soll. Die Maße kommen aus den Voreinstellungen (Doppelklick auf den Knopf *Fenster*). Fang auf Wandmitte, gleiche Abstände und Nachbarfenster.

### Eckfenster setzen
<!-- Stichwörter: über Eck, Ecke, L-Ecke -->
Werkzeug **Fenster**, in der Infobox die *Methode* auf *Eckfenster* stellen und an einer verbundenen Wandecke setzen. Die Breite des zweiten Schenkels und Eckpfosten oder Ganzglasecke stehen dort ebenfalls.

### Tür setzen
<!-- Stichwörter: Tür einfügen, Aufschlag, Bandseite, Schiebetür -->
Werkzeug **Tür** (Taste D), über die Wand fahren, erster Klick setzt die Lage. Danach bestimmt der Quadrant unter dem Zeiger Bandseite und Aufschlagseite, der zweite Klick setzt die Tür. Art der Tür (Drehtür, zweiflügelig, Schiebetür) steht in den Voreinstellungen (Doppelklick auf den Knopf *Tür*).

### Fenster und Türen ändern und verschieben
<!-- Stichwörter: Breite, Höhe, Typ, Laibung, Teilung, spiegeln, in andere Wand -->
Auswählen (Klick, sonst Tab zum Durchschalten). Breite, Höhe und Brüstung stehen in der Infobox, alles Weitere (Rahmen, Verglasung, Teilung, Laibung, Typ) im Dialog per Doppelklick oder Strg+T. In der Pet Palette: *Entlang der Wand verschieben*, *Öffnung multiplizieren*, *In andere Wand verschieben*, Aufschlag wechseln. Fenster- und Türtypen mit Kürzel bearbeitet man im Menü *Attribute*.

## Fenster

**Stand:** Beschlossen am 13.10.2026

- **Brüstungshöhe** `sillHeight`, gemessen **ab Wandunterkante**; seit 02.11.2026 mit wählbarem Bezug und Anker (siehe [Höhe](#höhe)).
- **Rahmen** (Pflicht): Ansichtsbreite, Rahmentiefe, Baustoff. Die Breiten der vier Seiten sind wie in ArchiCAD **gekoppelt oder entkoppelt** einstellbar.
- **Verglasung** (Pflicht): Glasdicke und Baustoff. Ob 2- oder 3-fach verglast, ist vorerst **nur eine Info**; genauer wird es, wenn Zeit bleibt.
- **Flügel** (im MVP): Anzahl, Öffnungsart pro Flügel (fest, Dreh, Drehkipp, Kipp) und Anschlag (links/rechts). Seit 02.11.2026 über die freie [Teilung](#fenster-1) mit Pfosten und Kämpfern.
- **Fensterbank:** innen und außen, **jede für sich optional**, mit eigener Ausladung, Dicke und eigenem Baustoff.

## Tür

**Stand:** Beschlossen am 13. und 14.10.2026

- **Schwellenhöhe** `thresholdHeight`.
- **Im MVP:** nur **einflügelige Drehflügeltüren**. Zweiflügelige, Schiebe- und Falttüren kommen später. **Geändert am 02.11.2026:** Die zweiflügelige Drehflügeltür kommt in M5, die Schiebetür in M5.1; Falt- und Pendeltür bleiben später (siehe [Tür in M5](#tür-1)).
- **Aufschlagrichtung** aus zwei Angaben, zusammen 4 Varianten:
  - **Bandseite:** links oder rechts.
  - **Aufschlagseite:** zu welcher Wandseite die Tür aufgeht. In einer Außenwand heißt das **innen/außen**, in einer Innenwand **Seite A/B**, im Plan mit einem Pfeil angezeigt. Gespeichert wird beides gleich, als Wandseite.
  - Im Plan gibt es dafür zwei Knöpfe wie in ArchiCAD: „links/rechts spiegeln“ und „Aufschlag wechseln“.
- **Öffnungswinkel** des Aufschlag-Symbols: frei wählbar, **Standard 90°**.
- **Türblatt:** Dicke (Standard 40 mm) und Baustoff.
- **Zarge:** zwei Arten, jeweils mit Baustoff:
  - **Blockzarge:** Ansichtsbreite und Tiefe frei.
  - **Umfassungszarge:** umgreift die Wand, ihre Tiefe ist automatisch die Wanddicke.

## Förderbare Details

Seit M7 lässt sich ein Detail zu einem eigenen Bauteil der Art `part` machen ([Gefördertes Detail](detail.md), [ADR 0022](../../docs/adr/0022-verschachtelung-und-promotion.md)): *Detail fördern*, zurück mit *Detail zurücknehmen*. Danach kann es selbst Host sein.

| Bauteil | Detail (`parameters.part`) | Feld |
| --- | --- | --- |
| Fenster | `frame` (Rahmen), `glazing` (Verglasung), `sill-interior`, `sill-exterior` (Fensterbank innen, außen) | `frame`, `glazing`, `sillInterior`, `sillExterior` |
| Tür | `door-frame` (Zarge), `leaf` (Türblatt) | `doorFrame`, `leaf` |

Der Griff bleibt bei der Tür. Ein leeres Fenster hat weder Rahmen noch Verglasung, eine Fensterbank gibt es nur, wenn sie an ist.

## Prüfung und Wandänderungen

- **Nodes:** Die Parameter bilden den Haupt-Node. Dazu gehören die Pflicht-Teile als werkzeugspezifische Nodes: Rahmen, Verglasung und Flügel beim Fenster, Türblatt, Zarge und Aufschlag-Symbol bei der Tür. Optionale Teile wie Laibungsbekleidung oder Oberlicht hängen als Ergänzungs-Nodes außen (M11.2) (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#fenster)).
- **Der Kernel prüft:**
  - Der Host ist eine Wand.
  - Breite und Höhe sind größer als 0.
  - Zwei Öffnungen derselben Wand überschneiden sich nicht (**Validation Error**, Code `openingsOverlap`, gebaut mit [#330](https://github.com/ghostcrawler24/Formwerk/issues/330)): Die Meldung nennt beide Öffnungen („window opening window-002 overlaps door opening door-001“) und steht an der mit der größeren ID. Gemeint ist die Fläche in der Wand, Länge entlang der Achse (bei der Bogenwand entlang des Bogens) und Höhe über der Wandunterkante; Öffnungen, die sich nur berühren oder übereinander liegen, sind gültig. Eine Änderung, die eine Überschneidung erzeugt, ist blockiert.
  - Die Öffnung **berührt ihre Wand** (seit [ADR 0018](../../docs/adr/0018-subblock-darf-herausragen-muss-beruehren.md), beschlossen am 22.11.2026, umgesetzt in M5.1): Ihr Rohbaumaß (Länge entlang der Achse, bei der Bogenwand entlang des Bogens, und Höhe über der Wandunterkante) hat mindestens einen Punkt mit der Wandfläche gemeinsam; Berühren an einer Kante genügt. Sonst ist es ein **Validation Error** (Code `subblockDetached`), der die Änderung blockiert, den Model Commit und den Abschluss eines Merge sperrt.
- **Herausragen ist erlaubt** ([ADR 0018](../../docs/adr/0018-subblock-darf-herausragen-muss-beruehren.md), ändert ADR [0016](../../docs/adr/0016-merge-pro-bauteil-in-zwei-schritten.md) und [0014](../../docs/adr/0014-warnung-statt-sperre.md)): Eine Öffnung darf über die Länge oder die Höhe ihrer Wand hinausragen, z. B. ein Fenster in einer Brüstungswand von 1,20 m, das oben darüber hinausreicht. Das ist **weder Fehler noch Warnung**; kein Befehl wird deshalb blockiert, auch keiner der KI. Die Öffnung wird in Grundriss und 3D **voll** dargestellt, das Loch schneidet nur, was in der Wand liegt. Ihr **Einstellungsdialog** zeigt eine kleine Benachrichtigung „ragt aus der Wand heraus“ mit der Richtung; sie ist ein abgeleiteter Wert, nicht im Panel *Prüfung*, nicht im Zähler, nicht im Model Commit, ohne Warnsymbol im Grundriss. Beim Merge erzeugt Herausragen keinen Widerspruch. *In Wand einpassen* bleibt als Befehl auf Wunsch. Formwerk verschiebt oder verkleinert die Öffnung nie von selbst.
- **Vorher** (bis M5.1): Herausragen war ein Validation Error (Code `openingDoesNotFit`, seit [#352](https://github.com/ghostcrawler24/Formwerk/issues/352), ADR 0016), davor eine Warnung (ADR 0014, [#330](https://github.com/ghostcrawler24/Formwerk/issues/330)). Die Abschnitte unter *Gebaut in M5* nennen den heutigen Stand.

```json
{
  "id": "window-001", "recordSchemaVersion": 1,
  "type": "window", "role": "subblock", "name": "Hosted Window",
  "references": { "hostRef": "wall-001" },
  "placement": { "coordinateFrame": "host" },
  "parameters": {
    "opening": { "centerDistanceAlongHost": 2.0, "width": 1.0, "height": 1.2 },
    "sillHeight": 0.9
  }
}
```

## Beschlossen für M5

**Stand:** Beschlossen am 02.11.2026 (Fragerunde vor dem Spec von M5), gebaut in M5 und M5.1 (siehe [Gebaut in M5](#gebaut-in-m5) und [Gebaut in M5.1](#gebaut-in-m51)). Was mit M5.1 kam, ist markiert. Die vereinfachte Stufe im Grundriss kam mit M24 ([#589](https://github.com/ghostcrawler24/Formwerk/issues/589)). Nicht gebaut sind Falt- und Pendeltür, die Öffnungslinien in Ansicht und Schnitt (M25), die Node-Ansicht (M11) und die Ergänzungs-Nodes (M11.2).

### Gemeinsam für Fenster und Tür

#### Platzieren und bewegen

- **Setzen wie in Archicad:** Der erste Klick auf die Wand setzt den **Ankerpunkt**, in der Infobox wählbar: linke Kante, Mitte oder rechte Kante. Der zweite Klick legt die Seite fest: beim Fenster die Außenseite, bei der Tür Bandseite und Aufschlagseite zugleich (einer der vier Quadranten um die Tür). Gespeichert wird immer die **Mitte** (`centerDistanceAlongHost`), der Ankerpunkt nicht.
- **Entlang der Wand verschieben:** Ziehen oder Verschieben mit Abstand ändert nur `centerDistanceAlongHost` (siehe [Wand](wand.md), *Verschieben*). Gebaut mit [#337](https://github.com/ghostcrawler24/Formwerk/issues/337), siehe [Gebaut in M5](#gebaut-in-m5).
- **In eine andere Wand ziehen:** Die Datei wandert in den Ordner der neuen Wand, `hostRef` nennt sie; ein Undo-Schritt. Gebaut mit [#338](https://github.com/ghostcrawler24/Formwerk/issues/338), siehe [Gebaut in M5](#gebaut-in-m5).
- **Multiplizieren entlang der Wand:** *n* Kopien mit Abstand in derselben Wand, je mit neuer ID. Gebaut mit [#339](https://github.com/ghostcrawler24/Formwerk/issues/339), siehe [Gebaut in M5](#gebaut-in-m5).
- **Fang** beim Setzen und Verschieben auf die Mitte der Wand und auf Abstände zu den Nachbaröffnungen. Gebaut mit [#340](https://github.com/ghostcrawler24/Formwerk/issues/340), siehe [Gebaut in M5](#gebaut-in-m5).

#### Höhe

- **Bezug wählbar:** Wandunterkante (Standard beim Fenster), Geschoss oder Projektnull. Gebaut mit [#334](https://github.com/ghostcrawler24/Formwerk/issues/334), siehe [Gebaut in M5](#gebaut-in-m5).
- **Anker wählbar:** Brüstung bzw. Schwelle fest (Standard) oder **Sturz fest**. Mit Anker Sturz wächst die Öffnung bei mehr Höhe nach unten.
- **Tür ab Oberkante Decke** (Standard der Tür): Steht die Wand auf einer Decke, misst die Schwelle ab deren Oberkante (Fertigboden) und folgt ihr, wenn sich der Aufbau ändert; ohne Decke ab Wandunterkante. Die Decke wird **berechnet**, nicht gespeichert: der Kernel sucht die Decke unter der Öffnung (gleiches Geschoss, Oberkante unter der Oberkante der Wand und am nächsten zur Wandunterkante; eine Decke über dem Raum zählt nicht, seit [#448](https://github.com/ghostcrawler24/Formwerk/issues/448)). Gespeichert ist nur der Bezug „Decke“. Gebaut mit [#348](https://github.com/ghostcrawler24/Formwerk/issues/348), siehe [Gebaut in M5](#gebaut-in-m5).

#### Maße

- **`width` und `height` sind das Rohbaumaß**, also das Loch in der Wand. Der Rahmen bzw. die Zarge sitzt um eine **Einbaufuge** (Parameter, z. B. 10 mm) kleiner darin. Das Rahmenmaß wird berechnet und in Infobox und Mengen gezeigt.
- **Lichtes Maß der Tür** (Durchgangsbreite und -höhe) wird aus Rohbaumaß, Zarge und Fuge berechnet und angezeigt.

#### Laibung und Wandschichten

- **Laibung:** gerade (Standard). Wählbar sind die **schräge Laibung** (Winkel innen und außen getrennt), der **Maueranschlag** (die äußere Schale steht um ein Maß ins Loch vor, der Rahmen sitzt dahinter) und ein **schräger Sturz bzw. eine schräge Brüstung** (eigener Winkel oben und unten).
- **Wandschichten an der Öffnung:** Standardmäßig enden alle Schichten gerade am Loch. Pro Öffnung lässt sich wählen, dass die Dämmung (oder eine gewählte Schicht) bis an den Rahmen **umgeschlagen** wird, wie die Endbearbeitung am Wandende.
- **Gebogene Wand:** Fenster und Tür bleiben eben und sitzen als **Sehne** im Bogen; die Laibung passt sich an.

#### Typen

Fenster und Türen verweisen wahlweise auf einen **Fenstertyp** bzw. **Türtyp** (`typeRef`), einen Eintrag der [CAD-Attribute](cad-attribute.md#fenster--und-türtypen). Der Typ hält, was viele Öffnungen teilen: Rahmen, Teilung, Verglasung, Fensterbank, Türblatt, Zarge. Am Fenster bleiben Lage und Maße und die Werte, die es **überschreibt**.

- **Eine Änderung am Typ** ändert alle Fenster dieses Typs, die den Wert nicht überschreiben. Der Diff zeigt eine Zeile am Typ statt einer pro Fenster.
- **Ein Fenster ohne Typ** bleibt erlaubt; es trägt dann alle Werte selbst.
- **Als Typ speichern** macht aus einem ausgewählten Fenster einen neuen Typ. Überschriebene Werte sind in Infobox und Einstellungsdialog markiert, mit *In Typ übernehmen* und *Auf Typ zurücksetzen*. Gebaut in [#345](https://github.com/ghostcrawler24/Formwerk/issues/345): *Als Typ speichern* in der Pet Palette der Öffnung, die Knöpfe am markierten Feld; eine Fensterbank des Typs, die das Fenster ausschaltet, steht als `null` in seiner Datei (Einzelheiten unter [Fenster- und Türtypen](cad-attribute.md#fenster--und-türtypen)).
- Archicad kennt dafür nur Favoriten, die kopiert werden. Formwerk verweist, wie bei Aufbauten.

#### Prüfung und Hilfe

- **Validation Error:** Zwei Öffnungen in derselben Wand überschneiden sich.
- **Kein Fehler, keine Warnung** (seit [ADR 0018](../../docs/adr/0018-subblock-darf-herausragen-muss-beruehren.md), 22.11.2026; vorher Validation Error seit #352): Die Öffnung ragt aus der Wand, nur eine Benachrichtigung im Einstellungsdialog. **Validation Error** ist nur, wenn sie die Wand nicht mehr berührt (`subblockDetached`), siehe [Prüfung und Wandänderungen](#prüfung-und-wandänderungen).
- **In Wand einpassen:** ein Befehl im Panel *Prüfung* und im Rechtsklick-Menü. Er schiebt bzw. verkleinert die Öffnung, bis sie passt (ein Undo-Schritt). Formwerk tut das nie von selbst. Gebaut mit [#347](https://github.com/ghostcrawler24/Formwerk/issues/347), siehe [Gebaut in M5](#gebaut-in-m5).
- **Hinweis bei schmaler Tür:** Liegt das lichte Maß unter einem Grenzwert (z. B. 0,80 m nach SIA 500), gibt es einen abschaltbaren Hinweis, keinen Error. Der Grenzwert ist Daten. Gebaut mit [#347](https://github.com/ghostcrawler24/Formwerk/issues/347), siehe [Gebaut in M5](#gebaut-in-m5).
- **Liste der Warnungen im Panel *Prüfung*:** das bestehende Panel *Prüfung* (entschieden am 03.11.2026 im Spec [#302](https://github.com/ghostcrawler24/Formwerk/issues/302), statt eines eigenen Panels *Warnungen*): Ein Klick auf eine Zeile wählt das Bauteil aus, dazu der Zähler in der Statusleiste (das Warnsymbol am Bauteil im Grundriss entfiel mit M5.1, ADR 0018).

#### Darstellung

- **Grundriss** in M5 voll wie 1:50: Rahmen, Glaslinien, Fensterbank, Laibungslinien und Anschlag im Schnitt, bei der Tür Zarge, Blatt und Aufschlag-Symbol.
- **Grundriss vereinfacht** ([#589](https://github.com/ghostcrawler24/Formwerk/issues/589), M24), gewählt je Art mit den [Modellansichtsoptionen](cad-attribute.md#modellansichtsoptionen):
  - Der **Umriss der Öffnung** ist eine geschlossene Ansichtslinie (`view`) um das Loch in der gezeichneten Wand, mit schrägen Laibungen, Anschlag und Bogenwand; beim Eckfenster ein Umriss um die Ecke.
  - **Fenster:** dazu eine **Glaslinie** in der Mitte der Rahmentiefe von Laibung zu Laibung, geschnitten als Kontur, unter der Schnittebene als Ansichtslinie; ein leeres Fenster hat keine.
  - **Tür:** dazu Blatt und Aufschlag wie in der vollen Stufe, bei der Schiebetür ihr Blatt und der Pfeil; ohne Zarge.
  - Zeigt der Grundriss von der Wand „nur Kern“, enden in beiden Stufen Umriss, Fensterbänke und Wandtasche mit dem Kern; Rahmen, Zarge, Glas, Blatt und Aufschlag bleiben ganz und an ihrer echten Lage, auch in der Dämmebene.
  - Liegt die Öffnung ganz über der Schnittebene, fehlt sie wie in der vollen Stufe. Trefferfläche (die Öffnung über die ganze Wanddicke, auch bei „nur Kern“), Fangpunkte, 3D und Mengen sind in beiden Stufen gleich.
  - Gebaut in `geometry` (`simplified_plan_lines` von `WindowBody` und `DoorBody`, Umriss `OpeningInWall`); die Szene wählt die Stufe. Der Mock zeichnet beide Stufen in `mock/OpeningLines.ts`; Parität `fenster-und-tueren-vereinfacht.json`.
- **3D:** Flügel und Türblätter geschlossen. Öffnungslinien (Dreieck für Dreh, Kipp) in Ansicht und Schnitt kommen mit M25.

#### Mengen

Berechnet, nie gespeichert: Rohbau- und Rahmenmaß, Rohbaufläche, **Glasfläche** und **Rahmenanteil**, **lichtes Maß** der Tür, **Laibungsflächen** innen und außen.

*Gebaut (M5, #349).* Die Mengen stehen im Panel *Bauteile* (Zeile unter dem Fenster bzw. der Tür, aufklappbar) und sind für die KI über die bestehenden Wege lesbar. Flache Schlüssel in Metern und Quadratmetern, auf 1e-6 gerundet:

| Schlüssel | Bedeutung |
| --- | --- |
| `roughWidth`, `roughHeight`, `roughArea` | Rohbaumaß, das Loch in der Wand, und seine Fläche |
| `frameWidth`, `frameHeight` | Rahmenmaß: Rohbaumaß abzüglich der Einbaufuge ringsum; beim Eckfenster beider Schenkel, die Breite als Summe, je ohne Fuge an der Ecke ([#648](https://github.com/ghostcrawler24/Formwerk/issues/648)) |
| `glassArea` | Fenster: Summe der Felder der Teilung, ohne Flügelrahmen (ungeteilt ein festes Feld mit der lichten Rahmenöffnung, leeres Fenster 0). Tür: Glasausschnitt mal Anzahl der Blätter, bei Ganzglas die Blattbreiten mal (lichte Höhe − Bodenluft), glattes Blatt 0 |
| `frameShare` | Rest der Rohbaufläche ohne Glas, `1 − glassArea / roughArea`; leeres Fenster 0 |
| `clearWidth`, `clearHeight` | lichtes Maß, nur Tür (zweiflügelig: Gangflügel) |
| `revealAreaInterior`, `revealAreaExterior` | Laibungsfläche von der Rahmenmitte zur Innen- bzw. Außenfläche der Wand: Seiten, Sturz und (bei Öffnung über dem Boden) Brüstung; bei schräger Laibung die Mantelflächen (Länge `Tiefe / cos(Winkel)`); Sturz und Brüstung neigen sich nur innen. Anschlag und Umschlag zählen nicht mit |

Die älteren Schlüssel `width`, `height`, `openingArea` und `hostCount` bleiben.

### Fenster

- **Teilung mit Pfosten und Kämpfern:** senkrechte Pfosten und waagrechte Kämpfer mit eigener Breite. Die Felder dazwischen sind frei bemessen (z. B. 1/3 – 2/3), und jedes Feld hat seine Öffnungsart (fest, Dreh, Drehkipp, Kipp) und seinen Anschlag. Das ersetzt die „Anzahl Flügel“ und deckt auch ein Oberlicht im Fenster ab.
- **Fensterband:** viele Felder in einer langen Öffnung mit Pfosten, in M5.
- **Leeres Fenster:** ein Fenster ohne Rahmen und Glas (Durchgang, Nische mit Tiefe), in M5, wie die „Leere Öffnung“ in Archicad. Es ist ein Fenster, kein [Durchbruch](oeffnung.md): Der allgemeine Durchbruch beliebiger Form, auch über mehrere Bauteile, bleibt in M20.
- **Mit M5.1:** **Eckfenster** über eine verknüpfte Wandecke (mit Eckpfosten oder Ganzglasecke) und **Rund- und Bogenfenster** (oberer Abschluss als Bogen oder ganz rund).

### Tür

- **Türarten:** einflügelige und **zweiflügelige** Drehflügeltür (gleich oder ungleich breit, Stand- und Gangflügel) in M5; **Schiebetür** (vor der Wand laufend gebaut mit [#442](https://github.com/ghostcrawler24/Formwerk/issues/442) und in die Wand laufend mit [#443](https://github.com/ghostcrawler24/Formwerk/issues/443), siehe [Gebaut in M5.1](#gebaut-in-m51)) in M5.1. Falt- und Pendeltür bleiben später.
- **Türblatt:** glatt, mit **Glasausschnitt** (Lage, Größe, Verglasung wie beim Fenster) oder **Ganzglas** in M5; **Füllung/Kassetten** mit M5.1.
- **Bodenluft** (Unterschnitt, z. B. 7 mm) und ein **einfacher Griff** in 3D (Seite aus der Bandseite, später durch einen Node *Objekt* ersetzbar).
- **Aufschlag-Symbol wählbar:** Bogen voll, gestrichelt oder aus, dazu das geöffnete Blatt als Linie im Öffnungswinkel; Stift wählbar.
- **Drehrichtung nach DIN:** Infobox und Türliste zeigen „DIN links“ oder „DIN rechts“ (gesehen von der Aufschlagseite), berechnet aus Bandseite und Aufschlag. Gespeichert bleiben Bandseite und Wandseite.
- **Oberlicht und Seitenteil** bleiben Ergänzungs-Nodes mit M11.2.

### Nodes

M5 speichert alles als Parameter des Haupt-Nodes und seiner werkzeugspezifischen Teile (Rahmen, Teilung, Verglasung, Fensterbank, Laibung, Türblatt, Zarge, Aufschlag-Symbol), so dass M11 sie ohne Umbau als Nodes zeigt. Die Ergänzungs-Nodes (Laibungsbekleidung, Storen, Sturz, Oberlicht, Seitenteil) kommen mit M11.2 (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#fenster)).

## Gebaut in M5

**Fenster setzen: Loch in der Wand** ([#331](https://github.com/ghostcrawler24/Formwerk/issues/331), Tracer Bullet von Fenster und Tür):

- **Werkzeug *Fenster*** (Symbol `window`, Taste N) in der Werkzeugleiste nach *Decke*. Über einer Wand zeigt die Vorschau das Fenster in der Wand (Rohbaumaß der Voreinstellung über die Wanddicke), die Live-Anzeige und der Tracker den **Abstand** des Ankerpunkts vom Wandanfang; der Abstand lässt sich tippen (Enter setzt die Lage). Der **Ankerpunkt** steht in der Infobox als Symbol-Knöpfe *Linke Kante*, *Mitte*, *Rechte Kante* (`anchor-left`, `anchor-center`, `anchor-right`, Standard Mitte, für die Sitzung); die linke Kante ist die zum Wandanfang. Der erste Klick setzt die Lage, der zweite auf eine Seite der Wand die Außenseite. Über keiner Wand setzt das Werkzeug nichts („Fenster nur in eine Wand setzen“), über einer anderen Öffnung der Wand auch nicht und nennt sie.
- **„Fenster anlegen“** (Befehl `createWindow`, ein Undo-Schritt): Wand, Abstand des Ankerpunkts, Ankerpunkt, Außenseite und die **Werkzeug-Voreinstellung *Fenster*** (nutzerlokal, `tool-presets.json` → `window`). Der Kernel rechnet die Mitte aus dem Ankerpunkt (± halbe Breite) und schreibt genau eine Datei `objects/<wand>/<window-NNN>.json` (`role: subblock`, `placement.coordinateFrame: host`, `references.hostRef`, `layerRef`, Name „Fenster“). Fehlt eine Voreinstellung, gilt der Standard der Feldtabelle; einen Layer, den das Projekt nicht hat, ersetzt der erste Layer mit Hinweis. Überschneidet das Fenster eine andere Öffnung oder berührt es die Wand nicht, ist es blockiert (`openingsOverlap`, `subblockDetached`); Herausragen ist erlaubt (ADR 0018).
- **Feldtabelle** (Parameterliste des Fensters): siehe [Feldtabelle Fenster](#feldtabelle-fenster).
- **Typisierte Öffnungsparameter** (`OpeningParameters`, ADR 0004): ID, Wand, Art, Mitte, Breite, Unter- und Oberkante über der Wandunterkante, Außenseite, die **beiden Enden im Grundriss** (in der Bogenwand auf dem Bogen, so weit auseinander wie die Breite: das Fenster bleibt eben und sitzt als Sehne), ob es eine Warnung trägt, Cache-Key (Record und Wand). Die typisierten Wandparameter tragen die Öffnungen ihrer Wand; der Cache-Key der Wand enthält ihre Öffnungen und keine anderen.
- **Loch in der Wand:** je Wandschicht ein Quader des Rohbaumaßes durch die ganze Wand per Difference (gerade Laibung); die Flächen im Loch heißen `reveal-left`, `reveal-right` (gesehen von außen), `reveal-bottom`, `reveal-top`. Im Grundriss schneidet das Loch jede Schicht, wenn die Schnittebene (1,10 m) zwischen Unter- und Oberkante liegt, mit Kontur an den Laibungen; darüber oder darunter bleibt die Wand ganz. Der Grundriss entsteht dabei analytisch aus dem Wandstreifen (Kerben wie an einem T-Anschluss), nicht aus dem Schnitt der Meshes.
- **Szene:** `StoreyScene.openings` mit den Fenstern und Türen des Geschosses ihrer Wand (`SceneOpening`: ID, Wand, Art, Mitte, Breite, Unter-/Oberkante, Enden, Außenseite, Warnung ja/nein, Sperre, AI Access). Den eigenen Körper des Fensters (Rahmen, Glas) gibt es seit [#333](https://github.com/ghostcrawler24/Formwerk/issues/333).

**Fenster auswählen und einstellen** ([#332](https://github.com/ghostcrawler24/Formwerk/issues/332)):

- **Im Grundriss** ist eine Öffnung die Fläche ihres Lochs über die ganze Wand (`SceneOutline` mit der ID der Öffnung, Art `cut`, Stift der Wandkontur; `WallOpening::plan_outline`): zwischen den Linien durch ihre Enden quer zur Sehne, von der rechten bis zur linken Wandfläche. Sie hat keine eigenen Linien; sie ist die Fläche, die ein Klick trifft und die Hervorhebung färbt. Geht die Schnittebene durch das Fenster, trifft ein Klick ins Loch nur das Fenster; liegt es darüber oder darunter, trifft der Klick die Wand und **Tab** schaltet zum Fenster weiter. In *3D* wählt ein Klick das Fenster an seinem Körper (seit #333).
- **Auswahl:** Klick, Shift+Klick, Rechteck, Tab und *Suchen & Auswählen* nehmen Fenster wie andere Bauteile; die Auswahl kennt sie aus `StoreyScene.openings` (`SelectableScene.openings`), auch ohne Mesh. Strg+A und der Markierungsbereich gehen über die Meshes und nehmen Fenster mit ihrem Körper mit (seit #333; ein leeres Fenster ohne Fensterbank hat keinen). Ein Fenster auf einem **gesperrten** Layer ist zu sehen, aber weder auswählbar noch änderbar (der Kernel blockiert jede Änderung mit „Das Fenster window-001 liegt auf dem gesperrten Layer …“); eines auf einem **ausgeblendeten** Layer fehlt in Szene und Grundriss, sein Loch in der Wand bleibt (es gilt der eigene `layerRef` des Fensters, nicht der der Wand). Blendet dagegen der [Umbau-Filter](cad-attribute.md#umbau-filter) das Fenster aus, ist die Wand dort ganz, im Grundriss (#587) und in 3D (#655).
- **Einstellungsdialog** (Doppelklick, Strg+T) und **Infobox** aus der Parameterliste des Fensters, gruppiert in *Lage* (`exteriorSide`), *Maße* (`width`, `height`), *Höhe* (`sillHeight`), *Darstellung* (`layerRef`) und *Allgemein* (`renovationStatus`, `description`); seit #333 auch *Rahmen*, *Verglasung* und *Fensterbank*; die übrigen Gruppen kommen mit ihren Tickets. Die Infobox des ausgewählten Fensters zeigt Breite, Höhe, Brüstungshöhe, Außenseite, Layer und Umbau-Status, jede Änderung ist „Einstellungen ändern“. Mehrere Fenster ändert man gemeinsam (verschiedene Werte „verschieden“). Überschneidet ein geändertes Fenster eine andere Öffnung oder berührt es die Wand nicht mehr, ist die Änderung blockiert.
- **Umbau-Status** (`renovationStatus`, Teil A) wie an Wand und Decke, im Rahmen des Records nach dem Namen.
- **Löschen** eines Fensters ändert nur seine Datei; die Wand rechnet ihr Loch über den Cache-Key neu. Mit ihrer Wand werden Fenster weiter verschoben, gedreht, gespiegelt (auch in sich, siehe *Öffnung spiegeln*), kopiert und gelöscht.
- **Pipette und Spritze:** Alt+Klick auf ein Fenster übernimmt seine Werte in die Werkzeug-Voreinstellung *Fenster* und schaltet das Werkzeug ein; Strg+Alt+Klick überträgt sie auf ein Fenster (Undo-Schritt „Spritze“), ohne seine Lage in der Wand.

**Öffnung entlang der Wand verschieben** ([#337](https://github.com/ghostcrawler24/Formwerk/issues/337)):

- **Befehl „Öffnung verschieben“** (`moveOpenings`, Kernel `ProjectChange::MoveOpenings(Vec<OpeningMove>)`, `OpeningMove { entityId, centerDistance }`): setzt die neue Mitte von einer oder mehreren Öffnungen (Fenster und Türen, auch in verschiedenen Wänden) in **einem** Undo-Schritt. Geschrieben wird nur `parameters.opening.centerDistanceAlongHost` der jeweiligen Datei (auf 1e-9 m gerundet); Seite, Höhen und Wand bleiben. Dieselbe Mitte ist kein Schritt. Eine Öffnung, die danach aus der Wand ragt, ist erlaubt ([ADR 0018](../../docs/adr/0018-subblock-darf-herausragen-muss-beruehren.md)); blockiert ist eine, die die Wand nicht mehr berührt (`subblockDetached`), ebenso eine Überschneidung mit einer anderen Öffnung (`openingsOverlap`), ebenso ein gesperrter Layer. Keine Öffnung, eine ID, die kein Fenster und keine Tür ist, und eine Mitte, die keine Zahl ist, sind ein Fehler des Kernels.
- **Pet Palette:** Auf einer ausgewählten Öffnung (Hotspot `body`) bietet die Pet Palette nur *Entlang der Wand verschieben* (Symbol `move-along`, `MOVE_ALONG_ACTION`); die Wandaktionen gehören den Wänden, bei einer Auswahl aus Wänden und Öffnungen sind sie ausgegraut. Der Klick auf den Körper startet es (Bezugspunkt), der nächste Klick ist der Zielpunkt („Zielpunkt klicken, Escape bricht ab.“). Jede Öffnung rückt um den Teil des Wegs, der entlang **ihrer** Wand verläuft (Richtung der Sehne zwischen ihren Enden), auf den Millimeter gerundet; der Weg quer zur Wand zählt nicht. Die Vorschau zeigt die Umrisse der Öffnungen an ihrem neuen Ort, die Live-Anzeige den Weg der ersten. Den **Abstand tippen** geht wie beim Verschieben im Tracker (Eingabefeld am Zeiger, Enter).
- **Mock:** `mock/changes/MoveOpenings.ts` rechnet wie der Kern (Passt-nicht-Fehler, Überschneidung, Sperre); Parität `oeffnung-verschieben.json`.

**Öffnung entlang der Wand multiplizieren** ([#339](https://github.com/ghostcrawler24/Formwerk/issues/339)):

- **Befehl „Öffnung multiplizieren“** (`multiplyOpening`, Kernel `ProjectChange::MultiplyOpening(MultiplyOpening)`, `MultiplyOpening { entityId, count, distance }`): macht `count` Kopien eines Fensters oder einer Tür entlang **derselben** Wand; Kopie *i* liegt *i* · `distance` von der Mitte des Originals entfernt (negativ: zum Wandanfang). Jede Kopie ist eine Datei im Ordner der Wand (`objects/<wand>/<id>.json`) mit neuer ID (`window-NNN`, `door-NNN`, in `ChangeOutcome::new_entity_ids`) und dem Zähler in `id-counters.json`; nur `id` und `parameters.opening.centerDistanceAlongHost` weichen vom Original ab. **Ein** Undo-Schritt „Öffnung multiplizieren“. Eine Kopie, die die Wand nicht berührt (`subblockDetached`; Herausragen ist erlaubt), oder eine, die eine andere Öffnung (auch eine andere Kopie) überschneidet (`openingsOverlap`, Meldung nennt beide), lehnt die **ganze** Änderung ab, ebenso ein gesperrter Layer. Keine Öffnung, keine Kopie (`count` 0) und ein `distance`, das keine Zahl ist, sind ein Fehler des Kernels.
- **Pet Palette:** Auf einer ausgewählten Öffnung steht hinter *Entlang der Wand verschieben* der Eintrag *Öffnung multiplizieren* (Symbol `multiply`, `MULTIPLY_OPENING_ACTION`, `kinds` nur Fenster und Tür): ein Dialog mit *Anzahl* (ganze Zahl ab 1) und *Abstand je Kopie* (Längeneinheit des Projekts, nicht 0), OK schickt die Änderung. Nur eine Öffnung auf einmal; der Dialog *Multiplizieren* der Wände bleibt unverändert.
- **Mock:** `mock/changes/MultiplyOpening.ts` rechnet wie der Kern (Passt-nicht-Fehler, Überschneidung, Sperre); Parität `oeffnung-multiplizieren.json`.

**Fang auf Wandmitte und Nachbaröffnungen** ([#340](https://github.com/ghostcrawler24/Formwerk/issues/340)):

- **Fangarten** (Modul `app/src/workspace/OpeningSnap.ts`, reine Funktionen entlang der Wand; Toleranz 0,10 m): die **Mitte der Öffnung** fängt auf die Mitte der Wand (`openingCentre`, „Wandmitte“), auf einen **gleichen Abstand** wie ihn die Öffnungen der Wand sonst lassen, also vom Wandanfang zur ersten, zwischen zwei Öffnungen und von der letzten zum Wandende (`openingGap`, „Gleicher Abstand 0.50 m“), auf die **Kante** einer Nachbaröffnung, der Abstand 0 (`openingEdge`, „An Kante von window-001“), und auf die **Flucht** einer Kante einer Nachbaröffnung in anderer Höhe (`openingFlush`, „Flucht mit window-003“; in gleicher Höhe wäre es eine Überschneidung). Vorrang bei gleichem Abstand: Wandmitte, Abstand und Kante, Flucht. Die Marke ist die Vorschauform `snapMarker` auf der Wandachse; die Fangarten haben Symbol und Namen in `SNAP_LOOKS`, die Zeichenhilfe sucht sie nicht (`find` liefert `null`), sie hängen nicht am Schalter *Fang*.
- **Setzen** (Werkzeug *Fenster*): fängt der Zeiger auf einen Nachbarn, zeigt der Tracker (Feld *Länge*) und die Live-Anzeige den **Abstand zum Nachbarn** (Kante zu Kante), sonst den Abstand des Ankerpunkts vom Wandanfang. **Ein getippter Abstand bezieht sich auf das, was der Tracker zeigt:** im Beispiel „0,8“ setzt die Öffnung 0,8 m neben den Nachbarn, auf der Seite, auf der der Zeiger stand. Die Tür (#335) benutzt `snapOpening` und `centreForDistance` ebenso.
- **Verschieben** (*Entlang der Wand verschieben*): die neue Mitte der ersten ausgewählten Öffnung fängt auf Wandmitte, Abstände, Kanten und Fluchten der **übrigen** Öffnungen der Wand; die anderen ausgewählten Öffnungen behalten ihren Weg relativ dazu. Der Tracker bleibt der des Verschiebens (Weg vom Bezugspunkt, getippt gilt er ungefangen); der Abstand zum Nachbarn steht im Text der Marke.
- Test: `app/tests/opening-snap.test.tsx`.

**Öffnung in eine andere Wand verschieben** ([#338](https://github.com/ghostcrawler24/Formwerk/issues/338)):

- **Befehl „Öffnung in andere Wand verschieben“** (`rehostOpening`, Kernel `ProjectChange::RehostOpening(OpeningRehost)`, `OpeningRehost { entityId, hostRef, centerDistance }`; Fehlertext „Die Öffnung wurde nicht in die andere Wand verschoben“): Das Fenster oder die Tür behält ID und alle Werte; `references.hostRef` nennt die neue Wand, `parameters.opening.centerDistanceAlongHost` die neue Mitte (auf 1e-9 m gerundet), und die **Datei wandert** von `objects/<alte-wand>/<id>.json` nach `objects/<neue-wand>/<id>.json` (alter Pfad gelöscht). Git zeigt das im Status als **Umbenennung**; Undo und Redo stellen den alten Pfad wieder her. Ein Undo-Schritt.
- **Gegenrichtung:** Laufen die Achsen der alten und der neuen Wand gegeneinander (Skalarprodukt der Richtungen kleiner null), tauschen `left` und `right` bei `exteriorSide` (und, wo vorhanden, `hingeSide`, `swingSide`), damit die **Seite im Raum** bleibt: außen bleibt außen, nicht die Wandseite. Bei gleicher Richtung bleiben die Werte.
- Überschneidung mit einer Öffnung der neuen Wand blockiert (`openingsOverlap`), Herausragen ist erlaubt (ADR 0018), ein gesperrter Layer blockiert; eine ID, die kein Fenster und keine Tür ist, eine Wand, die keine Wand ist, und eine Mitte, die keine Zahl ist, sind ein Fehler des Kernels.
- **Pet Palette:** Auf einer ausgewählten Öffnung steht *In andere Wand verschieben* (Symbol `rehost`, `REHOST_ACTION` in `RehostAction.ts`, Hotspot `body`, `kinds` nur Fenster und Tür) hinter *Öffnung multiplizieren*; nur für genau eine Öffnung. Nach der Wahl klickt man in die andere Wand („In die andere Wand klicken, Escape bricht ab.“): Die Mitte liegt dort, wo der Klick auf die Achse der Zielwand fällt, auf den Millimeter gerundet. Ein Klick in die eigene Wand oder neben jede Wand tut nichts.
- **Mock:** `mock/changes/RehostOpening.ts` rechnet wie der Kern (Seitentausch, Warnung, Überschneidung, Sperre); Parität `oeffnung-andere-wand.json`.

**Öffnung spiegeln und Aufschlag wechseln** ([#342](https://github.com/ghostcrawler24/Formwerk/issues/342)):

- **Befehl** `flipOpenings` (Kernel `ProjectChange::FlipOpenings(OpeningFlip)`, `OpeningFlip { entityIds, flip }` mit `flip` = `hinge` oder `swing`; Datei `opening_flip.rs`). Es ist ein „Einstellungen ändern“ der Öffnungen mit **eigenem Undo-Titel**, deshalb ein eigener Arm der Befehls-Beschreibung (ADR 0011) statt `ChangeObjectParameters`: „Links/rechts spiegeln“ (Fehlertext „Die Öffnung wurde nicht gespiegelt“) und „Aufschlag wechseln“ („Der Aufschlag wurde nicht gewechselt“). Ein Undo-Schritt, auch für mehrere Öffnungen.
- **Tür, Spiegeln:** `hingeSide` tauscht `left`/`right`, der Aufschlag `swingSide` bleibt. **Tür, Aufschlag wechseln:** `swingSide` tauscht, die Bandseite bleibt. Die Drehrichtung `handing` (DIN) wird berechnet und folgt von selbst.
- **Fenster, Spiegeln** (`window/fields.rs::mirrored_values`): Das Fenster wird von außen gesehen links/rechts gespiegelt. Die Felder jeder Reihe tauschen Platz **und** Anschlag (`hinge`), die Pfosten stehen so weit vom rechten Rand des Rahmenmaßes, wie sie vom linken standen (`position → frameWidth − position`, wieder aufsteigend; beim Eckfenster reicht der Rahmen des eigenen Schenkels bis zur Ecke, also Breite minus eine Einbaufuge), Kämpfer bleiben, und bei Breiten je Seite tauschen `frame.widths.left` und `.right`. Zweimal spiegeln gibt die Datei zurück; ein Fenster ohne Teilung und mit gleichen Breiten ändert nichts (keine Änderung, kein Undo-Schritt).
- **Werte aus dem Typ** ([#654](https://github.com/ghostcrawler24/Formwerk/issues/654)): Gespiegelt werden die Werte, die gelten. Ungleiche Breiten, Pfosten oder Felder aus dem Typ stehen danach als eigene Werte am Fenster (*überschrieben*), der Typ bleibt. Ist ein gespiegelter Wert gleich dem des Typs, fällt der eigene weg; deshalb gibt zweimal spiegeln auch hier die Datei zurück. Ausnahme: Ein eigener Wert, der schon vorher gleich dem des Typs war, steht danach nicht mehr in der Datei; das Fenster sieht gleich aus.
- **Mit der Wand** (#654): *Spiegeln* einer Wand, auch als Kopie, spiegelt ihre Fenster und Türen mit derselben Regel (`component/opening/mirror.rs`), dazu den Abstand vom Anfang der Achse und bei einem Eckfenster das Wandende und die Pfosten des zweiten Schenkels (`position → legWidth − Einbaufuge − position`), siehe [Wand spiegeln](wand.md#wand-spiegeln). *Links/rechts spiegeln* lässt die Ecke, wo sie ist.
- **Fehler:** eine ID, die kein Fenster und keine Tür ist, und „Aufschlag wechseln“ an einem Fenster sind ein Fehler des Kernels (ungültige Änderung). Schreiben und Prüfen laufen wie bei jeder Änderung (gesperrter Layer blockiert).
- **Pet Palette:** Auf einer ausgewählten Öffnung stehen hinter *In andere Wand verschieben* *Links/rechts spiegeln* (Symbol `flip-hinge`, `FLIP_HINGE_ACTION`) und, nur wenn die Auswahl nur Türen enthält, *Aufschlag wechseln* (Symbol `flip-swing`, `FLIP_SWING_ACTION`, `kinds` nur `door`). Beides in `FlipOpeningActions.ts`, sofort ausgeführt, die Auswahl bleibt; bei einem Fenster **fehlt** *Aufschlag wechseln*. Die DIN-Anzeige der Infobox folgt.
- **Mock:** `mock/MirroredOpenings.ts` hat die Regel für beide; `mock/changes/FlipOpenings.ts` ruft damit „Einstellungen ändern“ der Öffnungen, `mock/changes/TransformObjects.ts` spiegelt und kopiert die Öffnungen einer Wand. Kopien nehmen im Mock mit, was in der Wand sitzt (`mock/HostedCopies.ts`), auch *Auf Geschoss kopieren* und *Einfügen* (Parität `geschoss-mit-oeffnungen.json`). Parität `tuer-spiegeln.json`, `aufschlag-wechseln.json`, `fenster-spiegeln.json`, `wand-mit-oeffnungen-spiegeln.json`, `eckfenster-spiegeln.json`; Tests `crates/project-kernel/tests/mirrored_openings.rs`, `crates/geometry/tests/mirrored_openings.rs` (Bild vorher gespiegelt gleich Bild nachher), `crates/project-kernel/tests/opening_flip.rs`, `crates/application-orchestrator/tests/opening_flip.rs`, `app/tests/window-flip.test.tsx`.

**Rahmen, Glas, Fensterbank und Einbau** ([#333](https://github.com/ghostcrawler24/Formwerk/issues/333)):

- **Feldnamen** (in `parameters`, Gruppe in Klammern):
  - **Einbau** (gemeinsam mit der Tür, `opening/fields.rs`): `installationGap` (Einbaufuge ab 0, *Maße*, Standard 1 cm), `insetReference` (`exterior`, `interior`, `center`, `core` = Außenseite der ersten Kernschicht von außen; *Lage*, Standard `center`), `insetOffset` (Abstand von dort in die Wand hinein, bei `center` nach innen; *Lage*, Standard 0).
  - **Rahmenmaß** `frameWidth`, `frameHeight` (*Maße*): Rohbaumaß minus zweimal Einbaufuge (Breite beim Eckfenster: die des eigenen Schenkels minus einmal, weil sein Rahmen an der Ecke ohne Fuge endet, [#648](https://github.com/ghostcrawler24/Formwerk/issues/648)), **berechnet, nie gespeichert**; die Parameterliste führt sie als nur lesbar (`ParameterDefinition.readOnly`), Setzen ist eine ungültige Änderung, in den Werkzeug-Voreinstellungen fehlen sie.
  - **Art** `windowKind` (`standard`, `empty` = leeres Fenster ohne Rahmen und Glas; *Rahmen*, Standard `standard`).
  - **Rahmen** (*Rahmen*, nur bei `standard`): `frame.sides` (`coupled`/`perSide`, kein Feld der Datei: `perSide`, solange `frame.widths` steht), `frame.width` (gekoppelt, > 0, Standard 7 cm) oder `frame.widths.{top, bottom, left, right}` (je Seite, links/rechts **von außen gesehen**; eine fehlende Seite liest die gekoppelte Breite), `frame.depth` (> 0, Standard 7 cm), `frame.materialRef` (Baustoff, optional). Je Seite → gekoppelt nimmt die Breite oben.
  - **Verglasung** (*Verglasung*, nur bei `standard`): `glazing.thickness` (> 0, Standard 2,4 cm), `glazing.materialRef` (optional), `glazing.panes` (1–3, Standard 2, nur Info).
  - **Fensterbank** (*Fensterbank*): `sillInterior`, `sillExterior` je als Schalter (an, solange das Objekt in der Datei steht); ihre Felder `projection` (Ausladung über die Wandfläche, ab 0), `thickness` (> 0), `sideOverhang` (seitlicher Überstand über das Rohbaumaß, ab 0) und `materialRef` gelten nur, wenn sie an ist. Standard innen 3 / 2,5 / 2 cm, außen 5 / 3 / 2 cm. Ein neues Fenster hat keine Fensterbank.
- **Prüfung:** Ein Wert außerhalb seiner Grenzen ist ein **Validation Error** („window opening window-001 frame.width must be greater than zero“, „… glazing.panes must be from 1 to 3“). Jede Ansichtsbreite muss kleiner sein als das halbe Rahmenmaß quer zu ihr (links/rechts gegen die Rahmenbreite, oben/unten gegen die Rahmenhöhe): „… frame.width must be less than half the frame width 1.18“.
- **Neues Fenster:** schreibt Einbaufuge, Einbauposition, Art, `frame.width`, `frame.depth` und `glazing.thickness`/`panes` mit; das alte Format ohne sie bleibt gültig und liest die Standardwerte.
- **Typisierte Öffnungsparameter** ergänzt um `floor` (z der Wandachse), `installation_gap`, `frame_size`, `wall_faces` und `inset_faces` (Außen- und Innenfläche von Wand und Rahmen quer zur Achse, nach links positiv; beim leeren Fenster eine Ebene) und `window()` mit den Teilen `WindowParts { frame: WindowFrame { widths [oben, unten, links, rechts], depth, material, surface }, glazing: WindowGlazing { thickness, panes, material, surface }, sill_interior / sill_exterior: WindowSill { projection, thickness, side_overhang, material, surface } }`. Der Cache-Key des Fensters enthält zusätzlich die Baustoffe seiner Teile und deren Oberflächen.
- **Körper** (`geometry::WindowBody`, aus den typisierten Öffnungsparametern): Rahmen aus vier Quadern (Seitenteile über die ganze Höhe, oben und unten dazwischen), Glas in der Mitte der Rahmentiefe, Fensterbänke auf der Unterkante des Rohbaumaßes vom Rahmen bis über die Wandfläche; alles Extrusionen im Bezugssystem der Wand, in der Bogenwand auf der Sehne, vereinigt zu **einem Mesh je Fenster** mit seiner ID. Flächennamen `frame`, `glass`, `sill-interior`, `sill-exterior`. Ein leeres Fenster ohne Fensterbank hat keinen Körper.
- **3D:** Jede Gruppe zeigt die Oberfläche ihres Baustoffs; **Glas ist durchsichtig**, wenn die Oberfläche seines Baustoffs eine Transparenz hat (`SceneSurface.transparency`). Neue Projekte bringen den Baustoff „Glas“ mit einer zu 80 % transparenten Oberfläche „Glas“ mit; die Verglasung von F01–F03 und das Blatt der Glastür T03 nennen ihn (#302).
- **Einstellungsdialog:** Gruppen *Rahmen* (Art, Ansichtsbreiten gekoppelt/je Seite, Rahmentiefe, Baustoff), *Verglasung* und *Fensterbank*; die Felder einer Fensterbank erscheinen erst, wenn sie eingeschaltet ist, die Breiten je Seite erst bei *Je Seite*, beim leeren Fenster fehlen Rahmen und Verglasung (eine Bedingung gilt nur, solange das Feld, an dem sie hängt, selbst gilt). Das Rahmenmaß steht in *Maße* und ist nur lesbar; die Infobox lässt es weg.
- **Grundriss** (Grundriss-Stücke der Szene, `SceneLine` mit der ID des Fensters im Stift der Wandkontur): was die Schnittebene schneidet (Seitenteile des Rahmens, Glas), als Kontur (`contour`), was darunter liegt (unterer Rahmen, Fensterbänke), als Ansichtslinie (`view`), was darüber liegt, nicht. Die Fläche der Öffnung aus #332 bleibt als Trefferfläche.
- **Höhe mit Bezug und Anker** (#334, gemeinsam für Fenster und Tür in `component/opening/height.rs`): Felder der Gruppe *Höhe* `parameters.heightReference` (`wallBase`, `storey`, `projectZero`, `slabTop` seit #348; Standard `wallBase`), `parameters.heightAnchor` (`bottom`, `top`; Standard `bottom`), `parameters.sillHeight` (beim Fenster, bei der Tür `thresholdHeight`; nur bei Anker unten) und `parameters.headHeight` (Sturzhöhe, nur bei Anker oben, in der Parameterliste als Bedingung `heightAnchor` = `top`). **Gespeichert wird der Wert an der festen Kante**; er misst von der Wandunterkante (z der Wandachse), von der Höhe (`elevation`) des Base Storey der Wand oder von Projektnull. Die typisierten Öffnungsparameter rechnen daraus `bottom` und `top` über der Wandunterkante (`OpeningParameters::bottom/top` bleiben wie bisher; `floor()` ist das z der Achse). Mit festem Sturz verschiebt eine neue Höhe die Unterkante. Ohne `headHeight` liest der Kernel bei Anker oben die Oberkante aus Brüstung plus Höhe; setzt eine Änderung den Anker auf oben, ohne `headHeight` zu nennen, schreibt der Kernel die jetzige Oberkante als `headHeight` mit, damit die Öffnung stehen bleibt; setzt sie ihn zurück auf unten, ohne `sillHeight` (Tür `thresholdHeight`) zu nennen, schreibt er entsprechend die jetzige Unterkante. Ein Record ohne Bezug und Anker (altes Format) ist `wallBase` und `bottom`. Hebt man das Geschoss oder die Wand, folgt die Öffnung ihrem Bezug (bei `projectZero` bleibt sie stehen); ragt sie danach aus der Wand, ist das erlaubt (ADR 0018); berührt sie die Wand nicht mehr, ist die Änderung blockiert (`subblockDetached`). Die Fenster-Voreinstellungen (Werkzeug) führen Bezug, Anker und Sturzhöhe ohne Wert. Der Mock rechnet die Bezüge `storey` und `projectZero` nicht (er kennt keine Geschosshöhen der Wand): er misst sie ab Wandunterkante; `slabTop` rechnet er (#348).


**Laibung und Umschlag einer Wandschicht** ([#343](https://github.com/ghostcrawler24/Formwerk/issues/343)):

- **Felder** (gemeinsamer Teil `opening`, Gruppe *Laibung*): siehe [Feldtabelle](#feldtabelle). Ein neues Fenster lässt `reveal` weg und hat eine gerade Laibung; ein Fenster ohne `reveal` liest alles als Standard.
- **Prüfung** (Validation Error am Fenster): ein Winkel oder Anschlag außerhalb der Grenzen („window opening window-001 parameters.reveal.interiorAngle must be a number from 0 to 60“), ein Anschlag nicht kleiner als die äußere Schicht der Wand, die auf der Außenseite („… rebateDepth must be less than 0.115, the thickness of the outer layer of its wall“), eine umgeschlagene Schicht, die der Aufbau der Wand nicht hat („… wrapLayer must be a whole number from 1 to 3, a layer of its wall“). „Einstellungen ändern“ ist dann blockiert.
- **Laibungsknick:** Die Laibung knickt in der **Mitte des Rahmens**, an der Einbauposition (`insetReference`, `insetOffset`, #333; `OpeningParameters::inset_faces`); beim Standard *Mitte* ist das die Mitte der Wanddicke. Dort ist das Loch so breit und hoch wie das Rohbaumaß. Schräg gibt jede Seite zur Wandfläche hin um den Tangens ihres Winkels je Meter Tiefe nach: außen mit `exteriorAngle`, innen mit `interiorAngle` (im Grundriss je ein Trapez). Sturz und Brüstung schräg steigen bzw. fallen vom Knick zur Innenfläche (`headAngle`, `sillAngle`), als Keil über bzw. unter dem Loch, geschnitten mit „Schnitt mit einer Ebene“ (`Solid::Trim`); außen bleiben sie waagrecht.
- **Anschlag:** Die äußere Schicht (bei `exteriorSide` `left` die erste, bei `right` die letzte; bei der Tür die erste) steht um `rebateDepth` an beiden Seiten und oben ins Loch vor; an der Brüstung nicht. In einer Wand mit einer Schicht ist das die ganze Wand.
- **Umschlag:** Die umgeschlagene Schicht reicht als Streifen ihrer Dicke von ihrer vom Rahmen abgewandten Fläche bis an die ihr zugewandte Fläche des Rahmens in die Laibung, an beiden Seiten und oben (`Union` mit der Schicht), bündig mit ihrer eigenen, dadurch schmaleren Laibung. Liegt der Rahmen in ihr, hat sie keinen Streifen. Ohne Umschlag enden alle Schichten gerade am Loch.
- **Flächennamen:** Die Laibungsflächen der Wand heißen weiter `reveal-left`, `reveal-right` (von außen gesehen), `reveal-top`, `reveal-bottom`, auch wo sie schräg sind; die Flächen des Streifens auf der Laibung der anderen Schichten `wrap`.
- **Grundriss:** Die Schnittflächen der Schichten enden an den schrägen Laibungen (mit Knick in der Mitte des Rahmens) und am Anschlag; Laibung und Stufe des Anschlags sind Kontur. Der Streifen des Umschlags in der Laibung der anderen Schichten ist eine eigene Schnittfläche der umgeschlagenen Schicht (ihr Baustoff) mit Kontur rundum, an beiden Seiten (#302). Der Mock zeigt ihn nicht (Grundriss im Mock nicht in der Parität).
- **Szene:** `SceneOpening.reveal` (`interiorAngle`, `exteriorAngle`, `headAngle`, `sillAngle`, `rebateDepth`, `wrapLayer` wie im Record), weggelassen bei gerader Laibung ohne Anschlag und Umschlag.

**Teilung des Fensters und Fensterband** ([#341](https://github.com/ghostcrawler24/Formwerk/issues/341)):

- **Feldnamen** (in `parameters`, Gruppe *Teilung*, nur beim Fenster `standard`):
  - `division` als Schalter (an, solange das Objekt `parameters.division` in der Datei steht; aus nimmt Pfosten, Kämpfer und Felder mit). Ein neues Fenster ist nicht geteilt.
  - `division.mullions` (*Pfosten*) und `division.transoms` (*Kämpfer*), je eine Tabelle mit einer Zeile `{position, width}` je Pfosten bzw. Kämpfer. Gemessen wird im **Rahmenmaß**: `position` ist die Lage der **Mitte**, beim Pfosten von der linken Rahmenkante **von außen gesehen**, beim Kämpfer von der Unterkante des Rahmens; `width` ist die Ansichtsbreite (> 0). Ein Pfosten läuft über die ganze lichte Höhe des Rahmens, ein Kämpfer je Feldspalte zwischen Rahmen und Pfosten.
  - `division.fields` (*Felder*): in der Datei ein **Raster** `fields[[{operation, hinge}]]`, die Reihen zwischen den Kämpfern **von unten**, in jeder Reihe ein Feld je Platz zwischen den Pfosten **von links, von außen gesehen**. `operation` ist `fixed` (fest), `turn` (Dreh), `tiltTurn` (Drehkipp) oder `tilt` (Kipp), `hinge` der Anschlag `left`/`right` von außen gesehen (nur bei Dreh und Drehkipp; ohne ihn `left`). Ohne Raster ist jedes Feld fest. Im Einstellungsdialog ist es eine Tabelle mit einer Zeile je Feld, Reihe für Reihe.
- **Felder passen sich an:** Ein neuer Pfosten oder Kämpfer gibt jedem neuen Platz ein festes Feld, ein entfernter nimmt die Felder seines Platzes mit; schickt der Dialog weniger Felder, als die Teilung Plätze hat (etwa das eine Feld von vor dem neuen Pfosten), sind die übrigen fest. Der Kernel schreibt die Tabellen in der Reihenfolge der Felder (Teilung, Pfosten, Kämpfer, Felder), egal in welcher Reihenfolge die Einstellungen kommen.
- **Prüfung** (Validation Error, wie beim Rahmen „window opening window-001 …“): `division.mullions 1 width must be greater than zero`, `division.mullions 1 must lie inside the frame from 0.07 to 1.11` (ganz in der lichten Rahmenöffnung), `division.fields column 2 must be wider than zero` bzw. `row 2 must be higher than zero` (Felder in der Reihenfolge der Datei, so dass Pfosten aufsteigend liegen), `division.fields must be a grid of 1 × 2 fields (rows × columns)` (Raster passt nicht zu Pfosten und Kämpfern).
- **Typisierte Öffnungsparameter:** `WindowParts::division() -> Option<&WindowDivision>` (beim leeren Fenster `None`, sonst immer, ungeteilt mit einem festen Feld): `mullions()`/`transoms()` (`DivisionBar { position, width }`, `extent()`), `columns()`, `rows()` und `fields()` (Reihen von unten, je `DivisionField { operation: FieldOperation, hinge() -> Option<FieldHinge>, across, up, sash_width(), glass() }`), alles im Rahmenmaß. Der **Flügelrahmen** eines öffenbaren Felds ist 5 cm breit und so tief wie der Rahmen (kein Feld der Datei); das Glas sitzt darin, bei einem festen Feld direkt im Feld.
- **Körper:** Pfosten (`mullion`), Kämpfer (`transom`), Flügelrahmen (`sash`) und ein Glas je Feld (`glass`) als Extrusionen wie der Rahmen, alle mit der Oberfläche des Rahmenbaustoffs außer dem Glas. Mit einem Kämpfer entsteht ein **Oberlicht**; ein **Fensterband** ist ein breites Fenster mit vielen Pfosten.
- **Grundriss:** geschnittene Pfosten und Flügelrahmen als Kontur, je Feld eine Glaslinie.
- **Einstellungsdialog:** Gruppe *Teilung* nach *Rahmen*, zuerst nur der Schalter *Teilung*; eingeschaltet die Tabellen *Pfosten*, *Kämpfer* und *Felder* (Öffnungsart, Anschlag).

**Panel *Prüfung*: zum Bauteil springen, In Wand einpassen, Hinweis schmale Tür** ([#347](https://github.com/ghostcrawler24/Formwerk/issues/347)):

- **Zeile anklicken:** Eine Zeile des Panels *Prüfung* mit einer Bauteil-ID wählt das Bauteil in der Ansicht aus und bewegt den Grundriss auf die Mitte von Fenster, Tür oder Wand (`SelectionTarget.reveal`, `Viewport.centerOn`). Zeilen ohne ID sind keine Sprünge.
- **Stufen:** *Fehler*, *Warnung*, *Hinweis* (die Hinweise der Arbeitsumgebung: kleines Gefälle und schmale Tür, erkannt am `code`) und *Geometrie-Hinweis*. Die Statusleiste zählt Hinweise bei den Warnungen mit, solange ihr Schalter und der Gesamtschalter *Hinweise anzeigen* (`environment.hints.shown`, #302) an sind.
- **„In Wand einpassen“** (Befehl `fitOpenings`, `ProjectChange::FitOpenings(Vec<String>)`, ein Undo-Schritt, Fehlertext „Die Öffnung wurde nicht in die Wand eingepasst“; `crates/project-kernel/src/opening_fit.rs`): Je Öffnung der Liste wird die Mitte in den Bereich `Breite/2 ≤ Mitte ≤ Länge − Breite/2` geschoben (Bogenwand: Länge = Bogenlänge); nur wenn die Öffnung breiter als die Wand ist, wird sie auf die Wandlänge verkleinert, um die Mitte der Wand. Ebenso die Höhe über der Wandunterkante in `0 … Wandhöhe`; verkleinert wird nur eine Öffnung, die höher als die Wand ist, ab der Wandunterkante. **Der Anker bleibt**: geschrieben wird der Wert an der festen Kante (`sillHeight`/`thresholdHeight` bzw. `headHeight` mit Anker oben), gemessen vom Bezug (`heightReference`). Eine Öffnung, die passt, bleibt unberührt (kein Schritt, wenn keine sich ändert). Eine Überschneidung danach blockiert die Änderung (`openingsOverlap`); keine ID oder eine ID ohne Fenster/Tür ist ein Fehler. Die Prüfung lässt eine Öffnung genau an der Kante gelten (Toleranz 1e-9 m).
- **Bedienen:** Zeilen mit dem Code `subblockDetached` haben den Knopf *In Wand einpassen*; dieselbe Edit Action (`FIT_ACTION`, Symbol `fit-to-wall`, Hotspot `body`, nur für Öffnungen, zuletzt in `EDIT_ACTIONS`) steht in der Pet Palette einer Öffnung und im Rechtsklick-Menü, ausgegraut, wo nichts herausragt.
- **Warnsymbol:** entfallen mit M5.1 (ADR 0018, siehe [Gebaut in M5.1](#gebaut-in-m51)).
- **Hinweis schmale Tür:** Ein lichtes Maß (`clearWidth`) unter `settings.minimumDoorClearWidth` der Projekt-Einstellungen (Standard 0,80 m, Gruppe *Allgemein*) ist eine Validation Warning mit dem Code `narrowDoor` („door door-001 has a clear width of 0.78 m, below the minimum of 0.8 m“); ein lichtes Maß genau am Grenzwert genügt. Der Schalter *Hinweis bei schmaler Tür* in der Gruppe *Hinweise* der Arbeitsumgebung (`environment.hints.narrowDoor`) blendet ihn in Panel und Zähler aus; der Kernel meldet ihn weiter.

**Tür setzen** ([#335](https://github.com/ghostcrawler24/Formwerk/issues/335), Tracer Bullet der Tür: einflügelige Drehflügeltür mit glattem Blatt und Blockzarge):

- **Werkzeug *Tür*** (Symbol `door`, Taste D) in der Werkzeugleiste nach *Fenster*, gesetzt wie das Fenster: Feld *Methode* in der Infobox mit der einen Methode *Tür* (Symbol `door`, seit [#555](https://github.com/ghostcrawler24/Formwerk/issues/555)), Ankerpunkt in der Infobox (dieselben Symbol-Knöpfe, eigene Sitzungseinstellung), Vorschau in der Wand, Abstand im Tracker, Fang auf Wandmitte und Nachbarn wie das Fenster (`snapOpening`, #340), erster Klick die Lage. Danach gibt der **Quadrant** unter dem Zeiger (links oder rechts der Türmitte × Wandseite) Bandseite und Aufschlagseite zugleich: die Vorschau zeigt das geöffnete Blatt mit Aufschlagbogen in diesem Quadranten (zweiflügelig beide Blätter, der Gangflügel mit seinem Anteil an der Bandseite), der Hinweis die Drehrichtung („Tür 1,00 × 2,10 m, DIN rechts: in den Quadranten des Aufschlags klicken.“); der zweite Klick setzt die Tür. Die Taste D ist auch die der Segmentart *Bogen: drei Punkte*; solange die Palette *Segment* offen ist, geht sie vor.
- **„Tür anlegen“** (Befehl `createDoor`, `ProjectChange::CreateDoor(NewDoor { host_ref, distance, anchor, hinge_side, swing_side, parameters })`, ein Undo-Schritt, Fehlertext „Die Tür wurde nicht angelegt“): Wand, Abstand des Ankerpunkts, Ankerpunkt, Quadrant und die **Werkzeug-Voreinstellung *Tür*** (`tool-presets.json` → `door`). Eine Datei `objects/<wand>/<door-NNN>.json` (Name „Tür“); Überschneidung blockiert, Herausragen ist erlaubt (wie beim Fenster).
- **Feldnamen** der Tür: siehe [Feldtabelle Tür](#feldtabelle-tür).
- **Typisierte Öffnungsparameter:** `OpeningParameters::door() -> Option<&DoorParts>` mit `hinge_side()`, `swing_side()`, `clear_size()`, `leaf()` (`DoorLeaf { thickness, material, surface }`) und `frame()` (`DoorFrame { width, depth, material, surface }`); die Einbauposition legt die Zarge in die Wandtiefe (die linke Wandfläche zählt als außen). Der Cache-Key enthält die Baustoffe von Blatt und Zarge.
- **Körper** (`geometry::DoorBody`): Blockzarge aus drei Quadern (Seitenteile vom Boden bis unter den Sturz, Kopfstück dazwischen), Türblatt geschlossen in der Zarge, bündig mit ihrer Fläche auf der Aufschlagseite; ein Mesh je Tür mit den Flächennamen `door-frame` und `leaf`, jede Gruppe mit der Oberfläche ihres Baustoffs. Das Loch in der Wand reicht bis zur Wandunterkante.
- **Grundriss:** geschnittene Seitenteile der Zarge als Kontur, das Kopfstück darüber nicht, das geschlossene Blatt nicht; dazu das **Aufschlag-Symbol** als neue Linienart `symbol` (`LineKind::Symbol`, `PlanLineKind::Symbol`): das Blatt als Linie im rechten Winkel zur Wand vom Band aus (auf der Zargenfläche der Aufschlagseite, so lang wie die lichte Breite) und der volle Aufschlagbogen bis zum geschlossenen Blatt (Sehnen höchstens 1 mm vom Bogen), im Stift der Wandkontur. Die Trefferfläche bleibt die Fläche des Lochs.
- **Szene:** `SceneOpening.hingeSide`, `SceneOpening.swingSide` (nur bei der Tür, in TypeScript optional).
- **Auswählen und Einstellen** wie beim Fenster: Infobox der ausgewählten Tür (mit der Drehrichtung ausgegraut), Einstellungsdialog mit den Gruppen *Lage*, *Maße* (mit lichtem Maß, nur lesbar), *Höhe*, *Türblatt*, *Zarge*, *Aufschlag* (Drehrichtung ausgegraut), Pipette und Spritze mit der Voreinstellung *Tür*.
- **Mock:** `mock/Doors.ts` (Parameterliste, Voreinstellung, berechnete Werte), `mock/changes/CreateDoor.ts`; Parität `tuer-anlegen.json` (vier Quadranten, Überschneidung, Rückgängig).

**Tür im Detail** ([#336](https://github.com/ghostcrawler24/Formwerk/issues/336): zweiflügelig, Blatt, Zarge, Aufschlag-Symbol):

- **Felder** (Kernel `door/fields.rs`, Gruppen *Türblatt*, *Zarge*, *Aufschlag*). Ein Feld mit Bedingung erscheint nur, wo sie gilt, und wird nur dann geschrieben; „Tür anlegen“ und „Einstellungen ändern“ schreiben in der Reihenfolge der Felder (`in_field_order`). Ein Wert für ein Feld, dessen Bedingung danach nicht gilt, ist ein Fehler des Kernels („… does not apply …“).
  - **Türblatt:** `doorKind` (`single`/`double`, Standard `single`), `activeLeafShare` (Anteil des Gangflügels an der Breite zwischen den Zargen, größer als 0 und kleiner als 1, Standard 0,5; nur bei `double`), `leaf.kind` (`plain`/`glazedCutout`/`allGlass`, Standard `plain`), `leaf.cutout.{x, y, width, height, glazing}` (nur bei `glazedCutout`: Abstand von der Bandkante des Blatts und von seiner Unterkante, Breite und Höhe größer als 0, Baustoff der Verglasung; Standard 0,20 / 1,00 / 0,40 / 0,80 m), `undercut` (Bodenluft ab 0), `handle` (Griff ein/aus). Eine **neue Tür** bekommt 1 cm Bodenluft und einen Griff, eine Tür ohne die Felder (altes Format, vor #336) hat keine.
  - **Prüfung:** Der Glasausschnitt muss **ganz innerhalb jedes Blatts** liegen, von allen Kanten weg (bei zweiflügeligen zählt das schmalere): „door opening door-001 leaf.cutout must lie inside the leaf 0.78 × 2.03“ (Breite × Höhe des Blatts, die Höhe über der Bodenluft bis zur Zarge). Grenzen der Zahlen wie bei den anderen Feldern als Validation Error.
  - **Zarge:** `doorFrame.kind` (`block`/`wraparound`, Standard `block`). `doorFrame.depth` gilt nur für die **Blockzarge**; die **Umfassungszarge** ist so tief wie die Wand an der Öffnung und reicht von Wandfläche zu Wandfläche, unabhängig von der Einbauposition (berechnet, nicht gespeichert). Ihr Querschnitt in der Öffnung ist die Ansichtsbreite wie bei der Blockzarge; Spiegel auf den Wandflächen sind nicht modelliert.
  - **Aufschlag:** `swingSymbol.angle` (Öffnungswinkel, größer als 0 und höchstens 180°, Standard 90°), `swingSymbol.arc` (`solid`/`dashed`/`none`, Standard `solid`), `swingSymbol.pen` (Stift des Symbols, optional; ohne ihn der Konturstift der Wand).
- **Zweiflügelig:** `hingeSide` ist die Bandseite des **Gangflügels**; der Standflügel hängt an der anderen Zarge, beide gehen zur Aufschlagseite auf. Das **lichte Maß** einer zweiflügeligen Tür ist die Breite des Gangflügels (Anteil × Breite zwischen den Zargen); mit Umfassungs- und Blockzarge gleich gerechnet.
- **Typisiert:** `DoorParts::{kind() -> DoorKind, leaf_widths() (Gangflügel, dann Standflügel), undercut(), handle(), swing_symbol() -> SwingSymbol { angle(), arc() -> SwingArc, pen() }}`, `DoorLeaf::{kind() -> LeafKind, cutout() -> Option<LeafCutout>, glass_surface()}`, `DoorFrame::kind() -> DoorFrameKind`; der Cache-Key enthält auch den Baustoff der Verglasung.
- **Körper:** jedes Blatt ab der Bodenluft bis unter die Zarge; der Glasausschnitt als Loch im Blatt (`Difference`) mit Glas 1 cm dick in der Mitte des Blatts (`leaf-glass`, Oberfläche des Baustoffs der Verglasung); das Ganzglasblatt als `leaf-glass` mit dem Baustoff des Blatts; der Griff (`handle`) am Gangflügel auf beiden Seiten, 1,05 m über der Schwelle, 12 cm lang ab 4 cm von der Kante gegenüber dem Band, 5 cm vor dem Blatt, 2 cm hoch.
- **Grundriss:** je Blatt (Gangflügel zuerst) das geöffnete Blatt als Linie im Öffnungswinkel und sein Aufschlagbogen (Radius = Blattbreite) voll, **gestrichelt** (Striche von 5 cm mit 5 cm Lücke im Modell, vom geöffneten Blatt aus, jeder Strich eine eigene Linie der Art `symbol`) oder **ohne Bogen**; alles im Stift des Symbols.
- **Mock:** `mock/Doors.ts` mit den Feldern, Bedingungen, Grenzen (auch Obergrenzen), der Prüfung des Ausschnitts und dem lichten Maß zweiflügelig; `inDoorFieldOrder`. Parität `tuer-zweifluegelig.json`, `tuer-blattarten.json`, `tuer-zargenarten.json`, `tuer-aufschlag.json`.

**Schwelle der Tür ab Oberkante der Decke** ([#348](https://github.com/ghostcrawler24/Formwerk/issues/348)):

- **Bezug** `parameters.heightReference` = `slabTop` (*Oberkante der Decke* in der Gruppe *Höhe*), für Fenster und Tür wählbar: Der gespeicherte Wert an der festen Kante (`thresholdHeight`, `sillHeight` oder `headHeight`) misst ab der Oberkante der **Decke unter der Öffnung**. Ohne Decke darunter misst er ab Wandunterkante.
- **Decke unter der Öffnung** (`component/opening/slab_below.rs`, Oberkante an einer Stelle `component/slab/typed.rs::slab_top_at`): von den Decken auf dem Base Storey der Wand, deren Umriss die Mitte der Öffnung im Grundriss enthält (Rand zählt, in einer Aussparung nicht) und deren Oberkante dort unter der Oberkante der Wand liegt (seit [#448](https://github.com/ghostcrawler24/Formwerk/issues/448)), die, deren Oberkante an dieser Stelle der Wandunterkante am nächsten liegt; bei Gleichstand die erste in der Reihenfolge der 3D-Objekte. Mit Gefälle zählt die Oberkante an der Stelle (die Schichten über einer Schicht im Gefälle folgen ihr). Die Decke ist **nicht gespeichert**; der Kernel sucht sie bei jeder Ableitung neu.
- **Cache-Key:** Die gefundene Decke steht mit Record, CAD-Einträgen, Geschossen und Layer (`met_inputs` in `component/cache_inputs.rs`) im Cache-Key der Öffnung und über die Öffnungen auch in dem ihrer Wand, keine andere Decke. Ändert sich Aufbau, Versatz oder Gefälle der Decke darunter, wandert die Tür mit, und die Szene wird neu gebaut. Bei anderen Bezügen bleibt der Cache-Key wie bisher.
- **Neue Tür:** Die Werkzeug-Voreinstellung *Tür* hat `heightReference` = `slabTop` (Anfangswert), „Tür anlegen“ schreibt ihn in die Datei. Eine Tür im alten Format ohne Bezug misst weiter ab Wandunterkante. Beim Fenster ist der Bezug nur wählbar.
- **Mock** (`mock/SlabBelow.ts`): sucht die Decke unter der Öffnung in der Szene ihres Geschosses wie der Kernel; Gefälle nur über den ersten Pfeil einer Decke ohne Teilungslinien. Ändert sich die Decke, verschiebt der Mock die Tür nicht. Parität `tuer-oberkante-decke.json`.

## Gebaut in M5.1

**Feldnamen** (Spec [#431](https://github.com/ghostcrawler24/Formwerk/issues/431), *Further Notes*, bestätigt am 22.11.2026; Regel *Feldnamen* in `docs/plan.md`):

| Bereich | Felder und Werte |
| --- | --- |
| Eckfenster | `parameters.corner` mit `end`, `legWidth`, `post` (`{ width }` oder `null`), `division` |
| Form | `parameters.shape` (`rectangle`, `segmentalArch`, `roundArch`, `round`) mit `archRise` |
| Schiebetür | `parameters.doorKind` `sliding` mit `slidingKind` (`surface`, `pocket`), `slideTo` (`left`, `right`), `overlap` |
| Kassetten | `leaf.kind` `panelled` mit `leaf.panels` (`rows`, `columns`, `stileWidth`, `depth`) |
| KI | Befehl `changeOpeningTypes`; Kriterienfelder `typeRef`, `host`; Kennwerte `exteriorDirection`, `top`, `outline`, `findings`, `cornerPartner`, `cornerLegWidth`, `slideTo`, `protrudes` |
| Codes | `cornerWithoutConnection`, `cornerWindowNotAtCorner`, `shapeInvalid`, `shapeWithoutDivision`, `revealNotForShape`, `subblockDetached`, `pocketOverlap`, `wallTooThinForPocket`, `slideBeyondWall`, `panelsDoNotFit` |

**Subblock darf herausragen, muss seine Wand berühren** ([#432](https://github.com/ghostcrawler24/Formwerk/issues/432), [ADR 0018](../../docs/adr/0018-subblock-darf-herausragen-muss-beruehren.md)):

- **Kernel** (`component/opening/mod.rs`, `component/opening/protrusion.rs`): Der Validation Error `openingDoesNotFit` ist weg. Neu ist der Validation Error **`subblockDetached`** („window opening window-001 does not touch its host wall wall-001“, an der Öffnung), wenn das Rohbaumaß (entlang der Achse bzw. des Bogens von `Mitte − Breite/2` bis `Mitte + Breite/2`, über der Wandunterkante von Unterkante bis Oberkante) keinen Punkt mit der Wandfläche `[0, Länge] × [0, Wandhöhe]` gemeinsam hat; Berühren an einer Kante oder Ecke genügt (Toleranz 1e-9 m). Er blockiert wie jeder Fehler die Änderung, den Model Commit und den Abschluss eines Merge; Verschieben, Einpassen und Löschen der Öffnung bleiben erlaubt, wenn der Fehler schon da war.
- **Abgeleiteter Wert `protrudes`:** die Richtungen, in die das Rohbaumaß aus der Wand ragt, in der Reihenfolge `top`, `bottom`, `start`, `end` (Kernel `Protrusion`, `OpeningParameters::protrudes()`); berechnet bei jeder Ableitung, nie gespeichert, keine Diagnose. Die Prüfung arbeitet auf einem Teil (`HostArea::protrusions`/`touches` mit einer Fläche entlang und über der Wand), damit spätere Teile eines Subblocks (Schenkel des Eckfensters, Wandtasche) dieselbe Rechnung nutzen.
- **Szene:** `SceneOpening.warning` ist weg; neu `SceneOpening.protrudes` (optional, nur wenn die Öffnung herausragt, z. B. `["top", "end"]`). Kein Warnsymbol im Grundriss mehr (die Vorschauform `warningSign` ist entfernt).
- **UI:** Der **Einstellungsdialog** einer einzelnen Öffnung zeigt über den Feldern die Benachrichtigung „ragt aus der Wand heraus (oben, Ende)“ (Richtungen *oben*, *unten*, *Anfang*, *Ende*; `ProtrusionNote.tsx`) mit dem Knopf *In Wand einpassen*, der sofort einen eigenen Undo-Schritt macht und die Werte neu lädt. Das Panel *Prüfung* zeigt Herausragen nicht; Zeilen mit dem Code `subblockDetached` haben den Knopf *In Wand einpassen*. In Pet Palette und Rechtsklick-Menü ist *In Wand einpassen* ausgegraut, wo nichts herausragt.
- **KI:** Die Regeln von Fenster und Tür (`describe_type`, Agent Guide) sagen, dass Herausragen erlaubt ist (nur `protrudes`, nichts zu reparieren) und `subblockDetached` der Fehler ist; die Übersicht trägt den Kennwert `protrudes` (Richtungen), nur wenn die Öffnung herausragt.
- **Merge:** Herausragen ist kein Fehler im Ergebnis; *Einpassen*, *Verschieben…*, *Weglassen* gibt es nur noch für Fehler (`openingsOverlap`, `subblockDetached`). Das Beispiel `fixtures/merge/einzeln-passend-zusammen-nicht/` kürzt die Wand jetzt auf 4,5 m, so dass das Fenster sie im Ergebnis nicht mehr berührt.
- **Mock** (`mock/Openings.ts`): rechnet `protrudes` und `subblockDetached` wie der Kernel (`detachedErrors`).
- **Feldgruppen vorab für M5.1:** `ParameterGroup` hat die Gruppen *Form* (`shape`, Werte des Typs) und *Eckfenster* (`corner`, bleibt beim Fenster, kein Wert des Typs); beide sind noch leer und daher im Dialog unsichtbar.

**Türblatt mit Kassetten** ([#444](https://github.com/ghostcrawler24/Formwerk/issues/444)):

- **Feld:** neue Blattart `leaf.kind` = `panelled` (*Kassetten*) neben `plain`, `glazedCutout`, `allGlass`, für jede Tür (ein- und zweiflügelig; die Schiebetür bekommt dieselben Blattarten). Nur bei `panelled` gelten und werden geschrieben (Gruppe *Türblatt*, Kernel `door/fields.rs`):
  - `leaf.panels.rows` (*Kassettenzeilen*, ganze Zahl ab 1, Standard 2) und `leaf.panels.columns` (*Kassettenspalten*, ganze Zahl ab 1, Standard 1),
  - `leaf.panels.stileWidth` (*Friesbreite*, > 0, Standard 12 cm): Breite der Friese am Rand des Blatts und zwischen den Kassetten, waagrecht und senkrecht gleich,
  - `leaf.panels.depth` (*Kassettentiefe*, > 0, Standard 1 cm): Tiefe jeder Kassette auf **jeder** Seite des Blatts.
  - Im Datensatz `parameters.leaf.panels = { "rows": 2, "columns": 1, "stileWidth": 0.12, "depth": 0.01 }`. Die Werkzeug-Voreinstellung *Tür* hat die Standardwerte; eine Tür ohne `leaf.panels` liest sie.
- **Typ:** Die Gruppe *Türblatt* gehört zum Türtyp, also auch Blattart und Kassetten (`values.leaf.panels` im Eintrag von `cad/door-types.json`); eine Tür überschreibt sie einzeln wie die anderen Typwerte.
- **Prüfung:** Validation Error mit dem Code **`panelsDoNotFit`**, wenn die Friese das Blatt ausfüllen (Kassettenbreite = (Blattbreite − (Spalten + 1) × Friesbreite) / Spalten oder Kassettenhöhe = (Blatthöhe − (Zeilen + 1) × Friesbreite) / Zeilen nicht größer als 0; bei zweiflügeligen zählt das schmalere Blatt) oder wenn `2 × depth` nicht kleiner als die Blattdicke ist: „door opening door-001 leaf.panels do not fit in the leaf 0.78 × 2.03 × 0.04“ (Breite × Höhe × Dicke des Blatts). Zeilen und Spalten unter 1 sind Grenzfehler wie bei den anderen Feldern („leaf.panels.rows must be of at least 1“).
- **Typisiert:** `DoorLeaf::panels() -> Option<&LeafPanels>` mit `rows()`, `columns()`, `stile_width()`, `depth()`; `LeafKind::Panelled`.
- **Mengen:** Glasfläche (`glassArea`) 0, Rahmenanteil wie beim glatten Blatt.
- **Körper:** In jedem Blatt sitzen die Kassetten in Zeilen von unten nach oben und Spalten entlang der Wand, zwischen Friesen der Friesbreite, als Vertiefungen auf beiden Seiten (`Difference` je Kassette und Seite, 1 mm über die Blattfläche hinaus, damit OpenCascade sauber schneidet); die Flächen der Vertiefungen heißen wie das Blatt (`leaf`) und tragen dessen Oberfläche. Ein Blatt, in das die Kassetten nicht passen, bleibt glatt. **Grundriss unverändert** (das geschlossene Blatt wird nicht gezeichnet).
- **UI:** Einstellungsdialog generisch aus der Parameterliste (alle vier Felder), Infobox mit Blattart, Friesbreite und Kassettentiefe (Zeilen und Spalten als ganze Zahlen nur im Dialog, wie die Scheiben des Fensters).
- **Mock:** `mock/Doors.ts` mit den Feldern, Standardwerten und der Prüfung `panelsDoNotFit` wie im Kernel. Parität `tuer-kassetten.json`.

**Schiebetür vor der Wand** ([#442](https://github.com/ghostcrawler24/Formwerk/issues/442)); Feldnamen nach [#431](https://github.com/ghostcrawler24/Formwerk/issues/431), *Further Notes* (bestätigt am 22.11.2026):

| Feld (`parameters.…`) | Werte | Gilt bei | Gruppe | Typwert |
| --- | --- | --- | --- | --- |
| `doorKind` | `single`, `double`, `sliding` | immer | Türblatt | ja |
| `slidingKind` | `surface` (vor der Wand), `pocket` (in die Wand, seit #443) | `doorKind` = `sliding` | Türblatt | ja |
| `slideTo` | `left` (zum Anfang der Wandachse), `right` (zum Ende) | `doorKind` = `sliding` | Aufschlag | nein (eine Seite, bleibt an der Tür) |
| `overlap` | Länge ab 0, Standard 0,05 m aus der Werkzeug-Voreinstellung | `doorKind` = `sliding` | Türblatt | ja |
| `hingeSide`, `handing` (berechnet), `swingSymbol.angle`, `.arc`, `.pen` | wie bisher | `doorKind` ≠ `sliding` | Aufschlag | wie bisher |

- **Modell:** Ein Blatt, das **vor der Wand** auf der Wandseite `swingSide` läuft, ohne die Wand zu berühren (6 cm Abstand zur Wandfläche), in die Richtung `slideTo`. Es deckt die Öffnung an beiden Rändern um `overlap` ab: Das Blatt ist so breit wie das Rohbaumaß plus zweimal `overlap` und reicht vom Boden (plus Bodenluft) bis zur Oberkante der Öffnung. Es hat **keine Zarge**; das Loch in der Wand bleibt das der Wand. Blattarten (glatt, Glasausschnitt, Ganzglas), Bodenluft und Griff wie bei der Drehflügeltür, der Glasausschnitt misst von der Kante, von der das Blatt wegläuft, der Griff sitzt an der Kante, zu der es läuft. Bandseite, Drehrichtung nach DIN, Aufschlag-Symbol und Öffnungswinkel gelten nicht und fehlen in der Parameterliste (Bedingung `doorKind` ≠ `sliding`); eine Einstellung, die nicht gilt, ist eine ungültige Änderung („hingeSide does not apply …“). „Tür anlegen“ schreibt für eine Schiebetür kein `hingeSide`: die Seite der Bandseite aus dem zweiten Klick des Werkzeugs ist die Schieberichtung.
- **Läuft über das Wandende:** Läuft das Blatt aus seiner geschlossenen Lage (Rohbaumaß plus `overlap` je Rand) um seine Laufstrecke (Breite der Öffnung plus `overlap`) in Richtung `slideTo` über das Ende der Wandachse (auf der Bogenwand der Bogenlänge) hinaus, gibt es die **Warnung `slideBeyondWall`** („door door-001 slides beyond its wall wall-001: its leaf runs from -0.85 m to 1.1 m of 4 m“), keine Sperre; sie erscheint wie `narrowDoor` nur, solange die Tür sonst gültig ist.
- **Lichtes Maß** wie bisher (Rohbaumaß minus Einbaufuge und Ansichtsbreite der Zarge links und rechts); der Hinweis `narrowDoor` gilt.
- **Spiegeln** („Links/rechts spiegeln“ und *Spiegeln* der Wand) tauscht `slideTo`, „Aufschlag wechseln“ die Wandseite `swingSide`; *In andere Wand* tauscht `slideTo` mit den anderen Seiten, wenn die Wände gegeneinander laufen.
- **Grundriss** (`geometry/src/door_body/sliding.rs`): das geschlossene Blatt als Kontur, wo die Schnittebene es schneidet, sonst als Ansichtslinie; das Blatt in der Endlage **gestrichelt** (Striche von 5 cm mit 5 cm Lücke, Symbollinien) und ein **Pfeil** von der Mitte des geschlossenen zur Mitte des offenen Blatts. Kein Aufschlagbogen. **3D:** das Blatt geschlossen (`leaf`, `leaf-glass`, `handle`).
- **UI:** Die Türart *Schiebetür* steht in der Werkzeug-Voreinstellung *Tür* (Feld *Art der Tür*) und im Einstellungsdialog; *Laufart*, *Schieberichtung* und *Überdeckung* erscheinen nur bei dieser Türart, *Bandseite*, *Drehrichtung* und das Aufschlag-Symbol nur bei den anderen. Die Vorschau des Türwerkzeugs zeigt statt des Aufschlagbogens einen Pfeil in Schieberichtung.
- **Mock:** `mock/Doors.ts` (Parameter, Bedingungen), `slideBeyondWallHints` in `mock/OpeningSettings.ts`, Anlegen, Spiegeln und *In andere Wand* in `mock/changes/`. Parität `schiebetuer.json`.

**Eckfenster im Kernel und in der Geometrie** ([#440](https://github.com/ghostcrawler24/Formwerk/issues/440)) und **in der UI** ([#441](https://github.com/ghostcrawler24/Formwerk/issues/441)):

- **Feldnamen** (nach #431, *Further Notes*, bestätigt am 22.11.2026): `parameters.corner` mit `end` (`start` oder `end` der eigenen Wandachse, Standard `end`), `legWidth` (Breite des Schenkels in der Partnerwand, > 0, Standard 1,0 m), `post` (`{ "width": 0.1 }` für den Eckpfosten, Breite > 0, Standard 0,1 m; `null` für die Ganzglasecke; fehlt er, gilt der Eckpfosten mit Standardbreite) und optional `division` (Teilung des zweiten Schenkels, aufgebaut wie `division`). Parameterliste, Gruppe *Eckfenster* (Werte des Fensters, nicht des Typs): `corner` (Schalter *Eckfenster*), `corner.end` (*Ecke am Wandende*), `corner.legWidth` (*Breite Schenkel Partnerwand*), `corner.post` (Schalter *Eckpfosten*), `corner.post.width` (*Breite Eckpfosten*). Mit #441 kommt die Teilung des zweiten Schenkels dazu: `corner.division` (Schalter *Teilung zweiter Schenkel*, im Datensatz das Objekt `parameters.corner.division`) mit den Tabellen `corner.division.mullions` (*Pfosten zweiter Schenkel*) und `corner.division.transoms` (*Kämpfer zweiter Schenkel*), Zeilen `{position, width}` wie bei `division`; alle Felder des zweiten Schenkels sind fest (kein Raster). Die Voreinstellungen des Fensters nennen `corner` und `corner.division` aus (Standard), die Methode *Eckfenster* gibt die Werte der Ecke mit.
- **Partnerwand** (`component/opening/corner.rs`): nicht gespeichert, sondern berechnet aus der Verknüpfung am Ende `corner.end` der eigenen Wand: genau ein verknüpftes Wandende (L), kein T an diesem Ende, beide Wände gerade (`corner_partner` für #441/#445). Beide Schenkel messen entlang ihrer Achse ab dem Schnittpunkt der Achsen; der eigene (`opening.width`, Mitte `centerDistanceAlongHost`) endet dort, der zweite beginnt dort. Der zweite Schenkel ist das Fenster selbst, gelesen in der Partnerwand: gleiche Höhe über Projektnull, Rahmen, Verglasung, Fensterbänke, Laibung und Typ; seine Außenseite ist die Seite der Partnerwand, die auf derselben Seite der Ecke liegt wie die Außenseite der eigenen Wand.
- **Prüfung** (Validation Errors, blockieren die Änderung, nennen das Fenster): `cornerWithoutConnection` („window opening window-001 has no L corner with a straight wall at the end of its wall wall-001“: keine L-Verknüpfung, mehr als eine Wand, T, Bogenwand); `cornerWindowNotAtCorner` (der eigene Schenkel endet nicht am Schnittpunkt der Achsen, Toleranz 1e-6 m); `openingsOverlap` auch zwischen dem zweiten Schenkel und den Öffnungen der Partnerwand (gemeldet an der Öffnung mit der größeren ID); ein leeres Fenster oder eine andere Form als das Rechteck mit `corner` ist ein Fehler ohne Code; `corner.division` wie `division` („window opening window-001 corner.division.mullions 1 …“). Pfosten beider Schenkel liegen im Rahmen, wie er gebaut wird (seit [#654](https://github.com/ghostcrawler24/Formwerk/issues/654)): eine Einbaufuge nur am fernen Ende, an der Ecke der halbe Eckpfosten bzw. nichts (Ganzglas). Ein Schenkel darf herausragen (ADR 0018); `subblockDetached` nur, wenn keiner der beiden Schenkel seine Wand berührt. Folge: Verschieben entlang der Wand, Löschen der Partnerwand, Ecke lösen und Krümmen der Partnerwand sind blockiert.
- **Ableitung** (`OpeningParameters::corner()` → `OpeningCorner`): Partnerwand, welches Ende des Schenkels an der Ecke liegt (`at`), Schnittpunkt der Achsen, die **Gehrung** (senkrechte Ebene durch die Schnittpunkte der Außen- und der Innenflächen beider Rahmen, bei gleichen Rahmen die Winkelhalbierende), wie weit das Loch über die Ecke reicht (`beyond`, durch beide Wände) und der zweite Schenkel (`leg()`, eigene `OpeningParameters` in der Partnerwand). Je Schenkel läuft der Rahmen von der Einbaufuge am fernen Ende bis zum Schnittpunkt der Achsen und endet dort mit dem halben Eckpfosten bzw. ohne Rahmen (Ganzglas). Die Partnerwand trägt den zweiten Schenkel in `WallParameters::openings`, und ihr Cache-Key enthält jedes Eckfenster, dessen Partner sie ist. Wird eine Wand dicker, bleiben die Schenkel auf den Achsen stehen; Loch, Rahmen und Gehrung folgen.
- **Geometrie:** Jede Wand schneidet ihren Schenkel aus sich heraus, das Loch reicht am Eckende um `beyond` über den Schnittpunkt hinaus, so dass die Ecke beider Wände offen ist (3D und Grundriss). Der Fensterkörper ist ein Körper aus beiden Schenkeln: Was am Eckende des Rahmens anliegt (Rahmen oben und unten, Eckpfosten, bei Ganzglas das Glas, Kämpfer, Fensterbänke), wird bis über die Gehrung verlängert und dort abgeschnitten (`Solid::Trim`), im Grundriss ebenso.
- **Mengen:** `roughWidth` ist die Summe der Schenkel entlang der Achsen, `roughArea` damit, `glassArea` und die Laibungsflächen zählen beide Schenkel (Laibung je nur am fernen Ende).
- **Szene:** `SceneOpening.corner` (optional): `partnerId`, `end`, `legWidth`, `legEnds`, `postWidth` (fehlt bei Ganzglas); die Fläche für den Treffer im Grundriss gibt es je Schenkel.
- **Werkzeug *Fenster*, Methode *Eckfenster*** (`WindowTool.ts`, `plan/CornerWindow.ts`): Die Infobox hat das Feld *Methode* mit den Symbolknöpfen *Fenster* und *Eckfenster* (für die Sitzung); bei *Eckfenster* weichen die Ankerpunkte den Feldern *Breite Schenkel Partnerwand* (Standard 1,0 m), *Eckpfosten* (*Eckpfosten* oder *Ganzglasecke*) und *Teilung zweiter Schenkel* (*Keine* oder *Ein Pfosten* mittig im Rahmen des Schenkels). Der erste Klick nahe einer **verknüpften L-Ecke** (bis 0,6 m vom Schnittpunkt der Achsen, beide Wände gerade) wählt Ecke und Wand, und zwar die, deren Achse dem Zeiger näher liegt; der zweite Klick gibt die Außenseite. Die Vorschau zeigt beide Schenkel im Grundriss. Das Werkzeug schickt „Fenster anlegen“ (`createWindow`) mit `corner`, `corner.end`, `corner.legWidth`, `corner.post` und gegebenenfalls `corner.division` und `corner.division.mullions`; der eigene Schenkel endet an der Ecke (Mitte = Abstand der Ecke vom Wandanfang ∓ halbe Breite, Ankerpunkt Mitte). An einer nicht verknüpften Ecke und fern jeder Ecke setzt es nichts; der Hinweis lautet „Eckfenster nur an eine verknüpfte Ecke setzen“.
- **Infobox und Dialog des gewählten Fensters:** Die Infobox zeigt die Längen *Breite Schenkel Partnerwand* und *Breite Eckpfosten* und die Auswahl *Eckpfosten*/*Ganzglasecke* sowie *Teilung zweiter Schenkel*; der Einstellungsdialog hat die Gruppe *Eckfenster* (nach *Lage*) mit allen Feldern der Ecke.
- **Mock** (`mock/Corner.ts`, `mock/Openings.ts`): rechnet Partnerwand, zweiten Schenkel (`SceneOpening.corner`, Szene und Grundriss: Schenkel schneidet die Partnerwand und hat seine Fläche), die Prüfungen `cornerWithoutConnection`, `cornerWindowNotAtCorner`, `openingsOverlap` über beide Schenkel, die Teilung des zweiten Schenkels und `subblockDetached` für das Fenster als Ganzes wie der Kernel (Texte gleich); Golden `app/tests/parity/eckfenster.json`. Nicht im Mock: Blockieren beim Löschen der Partnerwand, Lösen der Ecke und Krümmen (Kernel blockiert).

**Rund- und Bogenfenster** ([#439](https://github.com/ghostcrawler24/Formwerk/issues/439)):

- **Felder** (Gruppe *Form*, nur Fenster, Kernel `component/opening/shape.rs`): `parameters.shape` (*Form*: `rectangle` *Rechteck*, `segmentalArch` *Stichbogen*, `roundArch` *Rundbogen*, `round` *Rund*); ohne Feld ein Rechteck, ein neues Fenster schreibt es nicht. `parameters.archRise` (*Stichhöhe*, > 0, Standard 0,20 m) gilt nur beim Stichbogen; der Rundbogen steigt um die halbe Breite (berechnet), das Rundfenster ist ein Kreis. Beide sind Werte des Fenstertyps (`values.shape`, `values.archRise`) und vom Fenster überschreibbar.
- **Höhe bis zum Scheitel:** `opening.height` misst von der Unterkante bis zum Scheitel des Bogens, der Bogenansatz liegt um die Stichhöhe darunter. Herausragen, Berühren und Überschneidung prüfen das umschreibende Rechteck (unverändert).
- **Prüfung** (Validation Errors an der Öffnung): **`shapeInvalid`** – „window opening window-001 shape round must be as wide as high, not 1.2 × 1.4“; „… archRise must be greater than 0 and at most half the width 0.6“; „… archRise 0.6 must be at most the height 0.5“ (Bogen höher als das Fenster, auch beim Rundbogen); „… archRise 0.08 must be greater than 0.08, the installation gap and the frame width at the top“ (beim Fenster mit Rahmen muss der Bogen über Einbaufuge und Ansichtsbreite oben steigen); „… division.transoms 1 must lie below the springline of the arch at 0.79“ (Kämpfer über dem Bogenansatz, im Rahmenmaß); ein unbekannter Name der Form. **`shapeWithoutDivision`** – Rundfenster mit Teilung. **`revealNotForShape`** – Bogen oder Kreis mit schräger Laibung, schrägem Sturz, schräger Brüstung oder umgeschlagener Schicht („… parameters.reveal must be straight or with a rebate only for shape roundArch“); gerade Laibung und Anschlag sind erlaubt. Die Stichhöhe hat keine eigene Grenzmeldung (die Form meldet sie).
- **Typisiert:** `OpeningParameters::shape()` (`OpeningShape`), `arch_rise()`, `outline()` (`ShapeOutline`: Rechteck entlang der Sehne × Höhe, Art `Rectangle`, `Arch { spring }` mit dem Bogen durch Bogenansatz und Scheitel, `Circle` als größter Kreis im Rechteck) und `glass_outline()` (lichter Umriss im Rahmenmaß). `ShapeOutline::inset` rückt einen Umriss ein: Beim Bogen bleibt der Bogenansatz, der Scheitel sinkt um die Breite oben (der innere Bogen läuft durch die Rahmenseiten am Bogenansatz und den tieferen Scheitel), beim Kreis wird es der größte Kreis im kleineren Rechteck.
- **Mengen:** `roughArea` und `openingArea` sind die echte Fläche unter dem Bogen bzw. im Kreis, `glassArea` die Felder, soweit sie im lichten Umriss liegen (analytisch, Kreissegmente); `frameShare` folgt daraus.
- **Geometrie:** neue Solid-Art `Solid::Placed { solid, placement }` (`Placement` mit Ursprung, x- und y-Achse): Ein Profil in der Wandebene (entlang der Sehne, nach oben) wird als horizontales Profil extrudiert und aufgestellt. OpenCascade baut es mit verschobenen Punkten, `names.rs` ordnet die Flächen im eigenen Koordinatensystem zu; Vorprüfung `SolidDefect::Skewed` für Achsen, die nicht senkrecht aufeinander stehen oder nicht Länge 1 haben, flache Bögen wie bisher `Degenerate`. Das **Loch** ist der Umriss quer durch die Wand (mit Anschlag schmaler und tiefer in der äußeren Schicht), Flächen `reveal-bottom`, `reveal-top` (Bogen bzw. obere Kreishälfte), `reveal-left`, `reveal-right`. Der **Rahmen** ist der Umriss in der Einbaufuge minus dem lichten Umriss, das **Glas** füllt den lichten Umriss; Pfosten, Kämpfer, Flügel und Glas der Felder enden am Bogen (Quader minus dem Teil über dem Bogen). Ein Flügel im Bogenfeld wird am Bogen abgeschnitten (kein eigener Bogenflügel).
- **Grundriss:** Nur wo die Schnittebene den Bogen oder Kreis trifft, ändert sich etwas: Die Kerbe in der Wand ist so breit wie der Umriss auf Schnitthöhe, Rahmen und Glas sind dort so breit geschnitten (beim Kreis der Rahmen links und rechts vom Glas, über dem Glas ein Stück).
- **Szene:** `SceneOpening.shape` (nur wenn kein Rechteck) und `SceneOpening.archRise` (Stich- und Rundbogen).
- **UI:** Felder *Form* und *Stichhöhe* im Einstellungsdialog (Gruppe *Form* nach *Maße*) und in der Infobox, generisch aus der Parameterliste.
- **Mock** (`mock/WindowShape.ts`): Felder, Prüfungen mit Codes und die schmalere Kerbe im Grundriss wie der Kernel. Parität `bogenfenster.json`, `rundfenster.json`.

**Schiebetür in die Wand, Wandtasche** ([#443](https://github.com/ghostcrawler24/Formwerk/issues/443)): `slidingKind` `pocket` („In die Wand“) und die Projekt-Einstellung `settings.pocketClearance` (*Spiel Wandtasche je Seite*, Gruppe *Allgemein*, Länge ab 0, Standard 0,01 m).

- **Modell** (`component/door/pocket.rs`): Die **Wandtasche** ist ein Hohlraum in der Mitte der Wand (quer durch alle Schichten, die sie trifft) neben der Öffnung auf der Seite `slideTo`, so hoch wie die Öffnung, so lang wie das Blatt und so dick wie das Blatt (`leaf.thickness`) plus `pocketClearance` auf jeder Seite. Das Blatt der Taschentür schließt an der anderen Kante der Öffnung (es greift dort nicht in die Laibung) und steckt um `overlap` in der Tasche: Es ist so breit wie die Öffnung plus `overlap` und läuft die Breite der Öffnung in die Tasche; die Tasche reicht von der Kante der Öffnung um Öffnungsbreite plus `overlap` in die Wand. Kernel: `SlidingKind::Pocket`, `Sliding::pocket()` → `WallPocket` (`along` ab dem Ende der Öffnung am Wandanfang entlang der Sehne, `along_in_wall` der Teil in der Wand, `across` quer zur Achse). Die Tasche gehört zur Tür und wandert mit ihr; der Cache-Schlüssel der Tür und ihrer Wand enthält `pocketClearance`.
- **Prüfung** (Validation Errors, blockieren die Änderung): **`pocketOverlap`**, wenn die Tasche eine andere Öffnung derselben Wand überschneidet („the pocket of door door-001 overlaps window opening window-001“) oder die Tasche einer anderen Tür (an der Tür mit der größeren ID: „the pocket of door door-002 overlaps the pocket of door door-001“); Berühren ist keine Überschneidung. **`wallTooThinForPocket`**, wenn die Wand nicht dicker ist als die Tasche („door door-001 needs a pocket 0.06 m thick in its wall wall-001, which is only 0.06 m thick“).
- **Herausragen** (ADR 0018): Reicht die Tasche über ein Wandende, ragt die Tür heraus (`protrudes` mit `start` bzw. `end`), ohne Warnung `slideBeyondWall` (die gilt nur vor der Wand); die Tür berührt ihre Wand auch mit der Tasche allein. *In Wand einpassen* schiebt Öffnung und Tasche zusammen in die Wand; sind beide zusammen länger als die Wand, wird nur die Öffnung schmaler (Breite = (Wandlänge − `overlap`) / 2).
- **3D** (`geometry/src/wall_pocket.rs`): Die Tasche wird mit dem Loch der Tür als ein Hohlraum aus jeder Schicht geschnitten (Flächen `pocket`), an einem Wandende offen; das Blatt steht geschlossen in der Mitte der Tasche, der Griff an der Kante, die die Öffnung schließt. Eine Tasche ohne Dicke meldet die Prüfung vor OpenCascade (`Degenerate`).
- **Grundriss** (wie 1:50): das geschlossene Blatt als Kontur, die **Tasche als Linien in der Wand** (ihre beiden Seiten und ihr Ende, soweit sie in der Wand liegen, als Kontur; die Schnittfläche der Wand bleibt ganz) und ein **Pfeil** in die Tasche um die Breite der Öffnung; keine gestrichelte Endlage.
- **UI:** *Laufart* *In die Wand* im Einstellungsdialog und in der Voreinstellung, das Spiel im Dialog *Projekt-Einstellungen*. Die Aufschlagseite bleibt sichtbar, wirkt bei der Taschentür aber nicht.
- **Mock** (`mock/Pockets.ts`): Tasche, `pocketOverlap`, `wallTooThinForPocket`, `protrudes` mit Tasche und Einpassen wie der Kernel; Parität `taschenschiebetuer.json`. Nicht im Mock: eine Taschentür, die ihre Wand nur mit der Tasche berührt (bekannter Unterschied).

**KI** für Fenster und Tür und für die neuen Formen ([#433](https://github.com/ghostcrawler24/Formwerk/issues/433), [#434](https://github.com/ghostcrawler24/Formwerk/issues/434), [#437](https://github.com/ghostcrawler24/Formwerk/issues/437), [#438](https://github.com/ghostcrawler24/Formwerk/issues/438), [#445](https://github.com/ghostcrawler24/Formwerk/issues/445)): siehe [KI](#ki).

**„Fertig, wenn“ von M5.1** ([#446](https://github.com/ghostcrawler24/Formwerk/issues/446)):

- **KI (Seam B, ohne Netz):** `crates/application-orchestrator/tests/ai_m5_1.rs` – Decke aus Wänden, Fenster in der Südwand, Tür in der Ostwand, Fenster breiter, Tür verschoben, ein überschneidendes Fenster mit AI Repair Attempt; im Approval Mode angenommen, danach Fenster und Tür in der Übersicht unter ihrer Wand mit neuer Breite bzw. Lage und `exteriorDirection` nach Süden bzw. Osten (siehe [KI-Änderungsablauf](../software-architektur/ki-aenderungsablauf.md#prüfen-im-modell)).
- **Demo (Seam D):** `app/e2e/demo-m5-1.e2e.ts` (Ablauf in `app/README.md` › *End-to-End-Test*) – ein Fenster in einer Brüstungswand von 1,20 m ragt oben heraus, ohne Fehler oder Warnung, wird in 3D ganz dargestellt, sein Einstellungsdialog zeigt „ragt aus der Wand heraus (oben)“, das Panel *Prüfung* bleibt leer; ein Eckfenster (Methode *Eckfenster*) an einer verknüpften L-Ecke bleibt gültig und in seiner Datei unverändert, wenn eine der Wände 0,36 m dick wird, das Loch seines zweiten Schenkels geht durch die ganze neue Dicke; ein Rundbogenfenster (Feld *Form*) und eine Taschenschiebetür (Felder *Art der Tür* und *Laufart* im Einstellungsdialog) stehen in Grundriss und 3D, die Tasche als Linien im Grundriss und als Hohlraum (`pocket`) in der Wand.

**Decke unter der Tür** ([#448](https://github.com/ghostcrawler24/Formwerk/issues/448), Befund aus dem KI-Lauf `lauf-1795369458`):

- **Regel** (Kernel `component/opening/slab_below.rs`, Mock `mock/SlabBelow.ts`, gilt für Fenster und Tür mit `heightReference` = `slabTop`): Als Decke unter der Öffnung zählen nur Decken, deren Oberkante an der Mitte der Öffnung **unter der Oberkante der Wand** liegt (Wandunterkante plus aufgelöste Wandhöhe, auch mit Oberkante an einem Geschoss); von diesen die, deren Oberkante der Wandunterkante am nächsten liegt, wie bisher. Eine Decke über dem Raum (Oberkante auf oder über der Oberkante der Wand, z. B. 3,00 m über Wänden von 2,80 m) ist keine Decke unter der Tür: Gibt es sonst keine, misst die Schwelle ab der Wandunterkante (Rückfall wie bisher). Vorher nahm der Bezug die Decke über dem Raum, wenn es keine darunter gab, und die neue Tür lag losgelöst über der Wand (`subblockDetached`).
- **Warum nicht „Oberkante nicht über der Wandunterkante“:** Steht die Wand auf der Rohdecke und liegt die Oberkante der Decke (Fertigboden) darüber, muss diese Decke weiter zählen (Story 18, Test `door_slab_top.rs` mit Oberkante 0,10 m); die Oberkante der Wand trennt Boden und Decke darüber ohne neuen Wert.
- **KI:** Regel der Tür in `describe_type door` und Doc von `createDoor` nennen die Decke unter der Tür und den Rückfall. Seam B `ai_m5_1.rs`: Decke über dem Raum zuerst, dann die Tür in der Ostwand – beide Einträge gültig, kein Reparaturversuch. Parität `tuer-decke-darueber.json` (bekannter Unterschied „Decke über der Schnittebene“: der Kern zeichnet sie im Grundriss nicht, der Mock jede Decke als Ansicht).

**Außenseite und Aufschlag der Tür in der Übersicht** ([#449](https://github.com/ghostcrawler24/Formwerk/issues/449), Befund aus dem KI-Lauf `lauf-1795369458`: die KI las bei der Ostwand die Aufschlagrichtung Westen als Außenseite):

- **`exteriorDirection` der Tür** ist jetzt wie beim Fenster die **Außenseite der Wand** als Einheitsvektor im Grundriss. Die Tür hat keine eigene Außenseite (kein Feld `exteriorSide`, das Werkzeug *Tür* wählt nur Bandseite und Aufschlag); der Kernel bestimmt sie aus den Wänden um sie (`component/opening/mod.rs::wall_exterior_side`, `slab_from_walls.rs::enclosed_by_axes`): 1 cm links und rechts der Achse an der Mitte der Tür wird geprüft, ob die Achsen der Wände des Geschosses einen Bereich darum umschließen, wie beim Zauberstab *Decke aus Wänden* mit Kante *Achsen*. Außen ist die Seite, die nicht umschlossen ist. Sind beide Seiten umschlossen (Innenwand zwischen zwei Räumen) oder keine (freistehende Wand), fehlt der Kennwert. Die Regel der Wand („Innen und außen“) gilt damit unverändert; das Fenster nimmt weiter seine `exteriorSide`.
- **`swingDirection`** (neu): Einheitsvektor von der Wand zur Aufschlagseite `swingSide`, nur bei der Drehflügeltür (bei der Schiebetür fehlt er, bei der Taschentür auch `swingSide`). Die Taschentür nennt jetzt `exteriorDirection` (die Außenseite ihrer Wand).
- **KI:** Regel der Tür in `describe_type door` erklärt beide Kennwerte und `swingSide` (links/rechts vom Wandanfang aus, nach außen = gleich `exteriorDirection`, nach innen = entgegengesetzt); Regel der Wand nennt Fenster und Tür; Doc von `createDoor`. Agent Guide neu (Version 6).
- **Nicht gebaut** (optional laut Ticket): die Außenrichtung je Wand in der Übersicht. Sie ginge mit derselben Prüfung, kostet aber je Wand eine Ableitung aller Wände des Geschosses.

## KI

Einzelheiten im [KI-Änderungsablauf](../software-architektur/ki-aenderungsablauf.md#prüfen-im-modell).

- **Befehle** von `propose_change`, je mit der Eingabe und dem Titel der UI: `createWindow` (*Fenster anlegen*), `createDoor` (*Tür anlegen*), `moveOpenings`, `multiplyOpening`, `rehostOpening`, `fitOpenings`, `flipOpenings`, `resetToType`, `takeIntoType`, `saveAsType` und `changeOpeningTypes` (*Attribute ändern*, nur Fenster- und Türtypen). Ein Fenster in einer vorgeschlagenen Wand hängt von deren Eintrag ab; die Vorschau zeigt im Grundriss den Umriss des Lochs, in 3D den Körper.
- **Anlegen:** Fenster mit `createWindow`, Tür mit `createDoor`, mit den Schlüsseln der [Feldtabelle](#feldtabelle) in `parameters`; die [Voreinstellung](#voreinstellung) des Nutzers nutzt die KI nicht. Die KI setzt alle Formen über *Fenster anlegen* (`createWindow`: `shape`, `archRise`; `corner` mit `corner.end` und `corner.legWidth`) und *Tür anlegen* (`createDoor`: `doorKind` `sliding` mit `slidingKind`, die Seite `hingeSide` des Werkzeugs als `slideTo`; `leaf.kind` `panelled`). Die Übersicht nennt dazu die Kennwerte `shape`, `cornerPartner`, `cornerLegWidth`, `slidingKind`, `slideTo` (statt `hingeSide` und `handing`) und `leafKind`; `read_component` liefert alle Felder der Formen. `describe_type window`/`door` nennen Felder, Grenzen und Regeln der Formen, die Begriffe stehen im Glossar; die Agent-Doku hat die Version 6.
- **Bearbeiten:** Werte mit `changeObjectParameters` (auch `typeRef`), Lage mit `moveOpenings`, `multiplyOpening`, `rehostOpening`, `fitOpenings`, `flipOpenings`, Typen mit `resetToType`, `takeIntoType`, `saveAsType`, `changeOpeningTypes`; Löschen mit `deleteObjects`. Mit ihrer Wand gehen Öffnungen beim Verschieben und Transformieren mit.
- **Erkennung:** Übersicht (`keyValues`): `width`, `height`, `center`, `centerDistanceFromWallStart`, `sillHeight` (Fenster), `type`, `overrides`, `shape`, `exteriorDirection` (Außenseite der Wand; seit #449 auch bei der Tür), bei der Tür `thresholdHeight`, `doorKind`, `swingSide`, `swingDirection` (zur Aufschlagseite, seit #449), `hingeSide`, `handing`, `leafKind`, bei den Formen `cornerPartner`, `cornerLegWidth`, `slidingKind`, `slideTo`, dazu `protrudes`; je Bauteil die Meldungen als `findings`. `read_component` nennt bei Fenster und Tür mit Typ `fromType` und `overridden`.
- **Kriterien:** `typeRef` (*Fenster-/Türtyp*) und `host` (*Host*, die Wand) in *Suchen & Auswählen*, in Kriterien-Sets und in `select_by_criteria`; das Geschoss einer Öffnung ist das ihrer Wand. Dazu `type`, `layer`, `storey`, `block` (*Block*, der oberste Block, [#640](https://github.com/ghostcrawler24/Formwerk/issues/640)), `name`, `id`, `renovationStatus` und beim Fenster `windowType`, bei der Tür `doorType`.
- **Verständnis:** `describe_type window` bzw. `door` und der Agent Guide nennen Felder, Standardwerte und Regeln beider Werkzeuge; je Befehl ein Beispiel in `fixtures/ai-examples/`. Testauftrag `decke-fenster-tuer` in `fixtures/ai-tasks/tasks.json`.
- **Gibt es nicht:** Befehle für Pipette, Spritze und die Werkzeug-Voreinstellung; andere CAD-Attribute als Fenster- und Türtypen ändert die KI nicht; eigene Testaufträge zu den Formen (Bogen, Eckfenster, Schiebetür).

## Feldtabelle

Die Parameterliste je Werkzeug (`parameter_list("window")` bzw. `parameter_list("door")`), in ihrer Reihenfolge; Längen in m. `centerDistanceAlongHost` ist die Lage, kein Parameter. Die Werkzeug-Voreinstellungen haben dieselben Felder ohne die berechneten und `description`.

### Feldtabelle Fenster

| Schlüssel | Beschriftung | Gruppe | Art | Grenzen, Bedingung | Standard (neu) |
| --- | --- | --- | --- | --- | --- |
| `width` | Breite | Maße | Länge | > 0 | 1,00 |
| `height` | Höhe | Maße | Länge | > 0 | 1,25 |
| `installationGap` | Einbaufuge | Maße | Länge | ≥ 0 | 0,01 |
| `frameWidth`, `frameHeight` | Rahmenmaß Breite, Höhe | Maße | Länge | berechnet, nur lesbar; nicht in den Werkzeug-Voreinstellungen | – |
| `shape` | Form | Form | Auswahl `rectangle` (Rechteck), `segmentalArch` (Stichbogen), `roundArch` (Rundbogen), `round` (Rund) |  | `rectangle` |
| `archRise` | Stichhöhe | Form | Länge | > 0; nur bei `shape` = `segmentalArch` | 0,20 |
| `heightReference` | Bezug der Höhe | Höhe | Auswahl `wallBase` (Wandunterkante), `storey` (Geschoss), `projectZero` (Projektnull), `slabTop` (Oberkante der Decke) |  | `wallBase` |
| `heightAnchor` | Anker der Höhe | Höhe | Auswahl `bottom` (Unterkante fest), `top` (Oberkante fest) |  | `bottom` |
| `sillHeight` | Brüstungshöhe | Höhe | Länge | nur bei `heightAnchor` = `bottom` | 0,90 |
| `headHeight` | Sturzhöhe | Höhe | Länge | nur bei `heightAnchor` = `top` | – (ergibt sich aus Unterkante und Höhe) |
| `exteriorSide` | Außenseite | Lage | Auswahl `left` (Links), `right` (Rechts) |  | `left` |
| `insetReference` | Einbauposition | Lage | Auswahl `exterior` (Außen), `interior` (Innen), `center` (Mitte), `core` (Kernschicht) |  | `center` |
| `insetOffset` | Abstand zur Einbauposition | Lage | Länge |  | 0 |
| `windowKind` | Art | Rahmen | Auswahl `standard` (Fenster), `empty` (Leeres Fenster) |  | `standard` |
| `frame.sides` | Ansichtsbreiten | Rahmen | Auswahl `coupled` (Gekoppelt), `perSide` (Je Seite) | nur bei `windowKind` = `standard`; kein Feld der Datei | `coupled` |
| `frame.width` | Ansichtsbreite | Rahmen | Länge | > 0; nur bei `windowKind` = `standard` und `frame.sides` = `coupled` | 0,07 |
| `frame.widths.top`, `.bottom`, `.left`, `.right` | Ansichtsbreite oben, unten, links, rechts | Rahmen | Länge | > 0; nur bei `windowKind` = `standard` und `frame.sides` = `perSide` | 0,07 |
| `frame.depth` | Rahmentiefe | Rahmen | Länge | > 0; nur bei `windowKind` = `standard` | 0,07 |
| `frame.materialRef` | Baustoff Rahmen | Rahmen | Verweis auf einen Baustoff, darf leer sein | nur bei `windowKind` = `standard` | – |
| `division` | Teilung | Teilung | Schalter | nur bei `windowKind` = `standard` | aus |
| `division.mullions` | Pfosten | Teilung | Tabelle: *Lage von links*, *Breite* | nur bei `division` an; Breite > 0 | – |
| `division.transoms` | Kämpfer | Teilung | Tabelle: *Lage von unten*, *Breite* | nur bei `division` an; Breite > 0 | – |
| `division.fields` | Felder | Teilung | Tabelle: *Öffnungsart* `fixed` (Fest), `turn` (Dreh), `tiltTurn` (Drehkipp), `tilt` (Kipp); *Anschlag* `left`, `right`, darf leer sein | nur bei `division` an | – |
| `glazing.thickness` | Glasdicke | Verglasung | Länge | > 0; nur bei `windowKind` = `standard` | 0,024 |
| `glazing.materialRef` | Baustoff Glas | Verglasung | Verweis auf einen Baustoff, darf leer sein | nur bei `windowKind` = `standard` | – |
| `glazing.panes` | Scheiben | Verglasung | ganze Zahl | 1 bis 3; nur bei `windowKind` = `standard` | 2 |
| `sillInterior` | Fensterbank innen | Fensterbank | Schalter |  | aus |
| `sillInterior.projection` | Ausladung innen | Fensterbank | Länge | ≥ 0; nur bei `sillInterior` an | 0,03 |
| `sillInterior.thickness` | Dicke innen | Fensterbank | Länge | > 0; nur bei `sillInterior` an | 0,025 |
| `sillInterior.sideOverhang` | Seitlicher Überstand innen | Fensterbank | Länge | ≥ 0; nur bei `sillInterior` an | 0,02 |
| `sillInterior.materialRef` | Baustoff innen | Fensterbank | Verweis auf einen Baustoff, darf leer sein | nur bei `sillInterior` an | – |
| `sillExterior` | Fensterbank außen | Fensterbank | Schalter |  | aus |
| `sillExterior.projection` | Ausladung außen | Fensterbank | Länge | ≥ 0; nur bei `sillExterior` an | 0,05 |
| `sillExterior.thickness` | Dicke außen | Fensterbank | Länge | > 0; nur bei `sillExterior` an | 0,03 |
| `sillExterior.sideOverhang` | Seitlicher Überstand außen | Fensterbank | Länge | ≥ 0; nur bei `sillExterior` an | 0,02 |
| `sillExterior.materialRef` | Baustoff außen | Fensterbank | Verweis auf einen Baustoff, darf leer sein | nur bei `sillExterior` an | – |
| `interiorAngle` | Winkel innen | Laibung | Winkel in Grad | 0 bis 60 | 0 |
| `exteriorAngle` | Winkel außen | Laibung | Winkel in Grad | 0 bis 60 | 0 |
| `headAngle` | Winkel Sturz | Laibung | Winkel in Grad | 0 bis 60 | 0 |
| `sillAngle` | Winkel Brüstung | Laibung | Winkel in Grad | 0 bis 60 | 0 |
| `rebateDepth` | Anschlag | Laibung | Länge | ≥ 0 | 0 |
| `wrapLayer` | Umgeschlagene Schicht | Laibung | ganze Zahl, ab 1 von der linken Wandfläche; darf leer sein | ≥ 1 | – |
| `corner` | Eckfenster | Eckfenster | Schalter |  | aus |
| `corner.end` | Ecke am Wandende | Eckfenster | Auswahl `start` (Anfang), `end` (Ende) | nur bei `corner` an | `end` |
| `corner.legWidth` | Breite Schenkel Partnerwand | Eckfenster | Länge | > 0; nur bei `corner` an | 1,00 |
| `corner.post` | Eckpfosten | Eckfenster | Schalter | nur bei `corner` an | an |
| `corner.post.width` | Breite Eckpfosten | Eckfenster | Länge | > 0; nur bei `corner.post` an | 0,10 |
| `corner.division` | Teilung zweiter Schenkel | Eckfenster | Schalter | nur bei `corner` an | aus |
| `corner.division.mullions` | Pfosten zweiter Schenkel | Eckfenster | Tabelle wie `division.mullions` | nur bei `corner.division` an | – |
| `corner.division.transoms` | Kämpfer zweiter Schenkel | Eckfenster | Tabelle wie `division.transoms` | nur bei `corner.division` an | – |
| `layerRef` | Layer | Darstellung | Verweis auf einen Layer |  | Layer „Wand“, sonst der erste |
| `typeRef` | Typ | Aufbau | Verweis auf einen Fenstertyp, darf leer sein |  | – |
| `renovationStatus` | Umbau-Status | Allgemein | Auswahl `existing`, `demolish`, `new` |  | `new` |
| `description` | Beschreibung | Allgemein | Text, darf leer sein | höchstens 500 Zeichen; nicht in den Werkzeug-Voreinstellungen | – |

Das alte Format (nur `opening` und `sillHeight`) bleibt gültig; `exteriorSide` liest es als Standard `left`. Die Regeln der Felder stehen unter [Gebaut in M5](#gebaut-in-m5) und [Gebaut in M5.1](#gebaut-in-m51), der Typ unter [Typen](#typen).

### Feldtabelle Tür

| Schlüssel | Beschriftung | Gruppe | Art | Grenzen, Bedingung | Standard (neu) |
| --- | --- | --- | --- | --- | --- |
| `width` | Breite | Maße | Länge | > 0 | 1,00 |
| `height` | Höhe | Maße | Länge | > 0 | 2,10 |
| `installationGap` | Einbaufuge | Maße | Länge | ≥ 0 | 0,01 |
| `clearWidth`, `clearHeight` | Lichte Breite, Höhe | Maße | Länge | berechnet, nur lesbar; nicht in den Werkzeug-Voreinstellungen | – |
| `heightReference` | Bezug der Höhe | Höhe | Auswahl `wallBase` (Wandunterkante), `storey` (Geschoss), `projectZero` (Projektnull), `slabTop` (Oberkante der Decke) |  | `slabTop` (Record ohne Feld: `wallBase`) |
| `heightAnchor` | Anker der Höhe | Höhe | Auswahl `bottom` (Unterkante fest), `top` (Oberkante fest) |  | `bottom` |
| `thresholdHeight` | Schwellenhöhe | Höhe | Länge | nur bei `heightAnchor` = `bottom` | 0 |
| `headHeight` | Sturzhöhe | Höhe | Länge | nur bei `heightAnchor` = `top` | – (ergibt sich aus Unterkante und Höhe) |
| `doorKind` | Art der Tür | Türblatt | Auswahl `single` (Einflügelig), `double` (Zweiflügelig), `sliding` (Schiebetür) |  | `single` |
| `slidingKind` | Laufart | Türblatt | Auswahl `surface` (Vor der Wand), `pocket` (In die Wand) | nur bei `doorKind` = `sliding` | `surface` |
| `slideTo` | Schieberichtung | Aufschlag | Auswahl `left` (Zum Anfang), `right` (Zum Ende) | nur bei `doorKind` = `sliding` | `left` |
| `overlap` | Überdeckung | Türblatt | Länge | ≥ 0; nur bei `doorKind` = `sliding` | 0,05 |
| `hingeSide` | Bandseite | Aufschlag | Auswahl `left` (Links), `right` (Rechts) | nicht bei `doorKind` = `sliding` | `left` |
| `swingSide` | Aufschlagseite | Aufschlag | Auswahl `left` (Links), `right` (Rechts) | nicht bei `slidingKind` = `pocket` | `left` |
| `handing` | Drehrichtung | Aufschlag | Auswahl `dinLeft` (DIN links), `dinRight` (DIN rechts) | berechnet, nur lesbar; nicht bei `doorKind` = `sliding`; nicht in den Werkzeug-Voreinstellungen | – |
| `insetReference` | Einbauposition | Lage | Auswahl `exterior` (Außen), `interior` (Innen), `center` (Mitte), `core` (Kernschicht) |  | `center` |
| `insetOffset` | Abstand zur Einbauposition | Lage | Länge |  | 0 |
| `activeLeafShare` | Anteil Gangflügel | Türblatt | Zahl | > 0 und < 1; nur bei `doorKind` = `double` | 0,5 |
| `leaf.kind` | Blattart | Türblatt | Auswahl `plain` (Glatt), `glazedCutout` (Mit Glasausschnitt), `allGlass` (Ganzglas), `panelled` (Kassetten) |  | `plain` |
| `leaf.thickness` | Blattdicke | Türblatt | Länge | > 0 | 0,04 |
| `leaf.materialRef` | Baustoff Türblatt | Türblatt | Verweis auf einen Baustoff, darf leer sein |  | – |
| `leaf.cutout.x` | Ausschnitt ab Bandkante | Türblatt | Länge | nur bei `leaf.kind` = `glazedCutout` | 0,20 |
| `leaf.cutout.y` | Ausschnitt ab Blattunterkante | Türblatt | Länge | nur bei `leaf.kind` = `glazedCutout` | 1,00 |
| `leaf.cutout.width` | Breite Ausschnitt | Türblatt | Länge | > 0; nur bei `leaf.kind` = `glazedCutout` | 0,40 |
| `leaf.cutout.height` | Höhe Ausschnitt | Türblatt | Länge | > 0; nur bei `leaf.kind` = `glazedCutout` | 0,80 |
| `leaf.cutout.glazing` | Verglasung Ausschnitt | Türblatt | Verweis auf einen Baustoff, darf leer sein | nur bei `leaf.kind` = `glazedCutout` | – |
| `leaf.panels.rows` | Kassettenzeilen | Türblatt | ganze Zahl | ≥ 1; nur bei `leaf.kind` = `panelled` | 2 |
| `leaf.panels.columns` | Kassettenspalten | Türblatt | ganze Zahl | ≥ 1; nur bei `leaf.kind` = `panelled` | 1 |
| `leaf.panels.stileWidth` | Friesbreite | Türblatt | Länge | > 0; nur bei `leaf.kind` = `panelled` | 0,12 |
| `leaf.panels.depth` | Kassettentiefe | Türblatt | Länge | > 0; nur bei `leaf.kind` = `panelled` | 0,01 |
| `undercut` | Bodenluft | Türblatt | Länge | ≥ 0 | 0,01 (Record ohne Feld: 0) |
| `handle` | Griff | Türblatt | Schalter |  | an (Record ohne Feld: aus) |
| `doorFrame.kind` | Zargenart | Zarge | Auswahl `block` (Blockzarge), `wraparound` (Umfassungszarge) |  | `block` |
| `doorFrame.width` | Ansichtsbreite | Zarge | Länge | > 0 | 0,05 |
| `doorFrame.depth` | Zargentiefe | Zarge | Länge | > 0; nur bei `doorFrame.kind` = `block` | 0,10 |
| `doorFrame.materialRef` | Baustoff Zarge | Zarge | Verweis auf einen Baustoff, darf leer sein |  | – |
| `swingSymbol.angle` | Öffnungswinkel | Aufschlag | Winkel in Grad | > 0 und ≤ 180; nicht bei `doorKind` = `sliding` | 90 |
| `swingSymbol.arc` | Aufschlagbogen | Aufschlag | Auswahl `solid` (Voll), `dashed` (Gestrichelt), `none` (Aus) | nicht bei `doorKind` = `sliding` | `solid` |
| `swingSymbol.pen` | Stift des Symbols | Aufschlag | Stift, darf leer sein (= Konturstift der Wand) | nicht bei `doorKind` = `sliding` | – |
| `interiorAngle` | Winkel innen | Laibung | Winkel in Grad | 0 bis 60 | 0 |
| `exteriorAngle` | Winkel außen | Laibung | Winkel in Grad | 0 bis 60 | 0 |
| `headAngle` | Winkel Sturz | Laibung | Winkel in Grad | 0 bis 60 | 0 |
| `sillAngle` | Winkel Brüstung | Laibung | Winkel in Grad | 0 bis 60 | 0 |
| `rebateDepth` | Anschlag | Laibung | Länge | ≥ 0 | 0 |
| `wrapLayer` | Umgeschlagene Schicht | Laibung | ganze Zahl, ab 1 von der linken Wandfläche; darf leer sein | ≥ 1 | – |
| `layerRef` | Layer | Darstellung | Verweis auf einen Layer |  | Layer „Wand“, sonst der erste |
| `typeRef` | Typ | Aufbau | Verweis auf einen Türtyp, darf leer sein |  | – |
| `renovationStatus` | Umbau-Status | Allgemein | Auswahl `existing`, `demolish`, `new` |  | `new` |
| `description` | Beschreibung | Allgemein | Text, darf leer sein | höchstens 500 Zeichen; nicht in den Werkzeug-Voreinstellungen | – |

Anmerkungen:

- **Alle Arten:** `layerRef` (*Layer*, *Darstellung*) und der Typ `typeRef` (siehe [Typen](#typen)). Am Ende der Liste stehen wie bei jeder Art `renovationStatus` (*Umbau-Status*, *Allgemein*: `existing`, `demolish`, `new`; fehlt = `new`) und `description` (*Beschreibung*, *Allgemein*: Text bis 500 Zeichen, darf leer sein, nicht in den Werkzeug-Voreinstellungen).
- `width`, `height` in `parameters.opening` (*Maße*, Standard 1,00 × 2,10 m), `installationGap`, `insetReference`, `insetOffset` (gemeinsam mit dem Fenster), `thresholdHeight` (Schwellenhöhe, *Höhe*, neu 0).
- **Aufschlag** (*Aufschlag*): `hingeSide` (Bandseite: `left` = Kante zum Wandanfang, wie die linke Kante des Ankerpunkts; `right` = zum Wandende), `swingSide` (Aufschlagseite: Wandseite `left`/`right`, gesehen vom Wandanfang zum Ende); beide Standard `left`. Wechselt eine Tür in eine Wand in Gegenrichtung (#338), tauschen beide.
- **Drehrichtung nach DIN** `handing` (`dinLeft` „DIN links“, `dinRight` „DIN rechts“, gesehen von der Aufschlagseite): **berechnet, nie gespeichert**, nur lesbar; DIN links, wo Bandseite und Aufschlagseite verschieden sind (von der linken Wandfläche aus liegt der Wandanfang rechts).
- **Türblatt** (*Türblatt*): `leaf.thickness` (> 0, Standard 4 cm), `leaf.materialRef` (optional). **Zarge** (*Zarge*, Blockzarge): `doorFrame.width` (Ansichtsbreite, > 0, Standard 5 cm), `doorFrame.depth` (> 0, Standard 10 cm), `doorFrame.materialRef` (optional). Art der Tür, des Blatts und der Zarge (`doorKind`, `leaf.kind`, `doorFrame.kind`) kommen mit #336.
- **Lichtes Maß** `clearWidth`, `clearHeight` (*Maße*, nur lesbar): Breite = Rohbaumaß − 2 × (Einbaufuge + Ansichtsbreite), Höhe = Rohbaumaß − (Einbaufuge + Ansichtsbreite) oben (die Tür hat unten keine Zarge).
- Das **alte Format** (nur `opening` und `thresholdHeight`) bleibt gültig und liest die Standardwerte (Bandseite und Aufschlag links, DIN rechts).

## Flächennamen

Fenster und Tür haben je einen eigenen Körper; alle Flächen eines Teils tragen seinen Namen. Die Oberfläche kommt vom Baustoff des Teils, ein Teil ohne Baustoff hat keine. `sideSurfaces` und `surface` gibt es bei beiden nicht. Die Namen aller Bauteilarten stehen in [ADR 0007](../../docs/adr/0007-flaechen-tragen-namen.md#nachtrag-m53-29122026-flächennamen-je-art).

**Fenster:**

| Name | Teil | Baustoff aus |
| --- | --- | --- |
| `frame` | Rahmen, auch der Eckpfosten | `frame.materialRef` |
| `mullion`, `transom`, `sash` | Pfosten, Kämpfer, Flügelrahmen | `frame.materialRef` |
| `glass` | Verglasung | `glazing.materialRef` |
| `sill-interior`, `sill-exterior` | Fensterbank innen, außen | `sillInterior.materialRef` bzw. `sillExterior.materialRef` |

**Tür:**

| Name | Teil | Baustoff aus |
| --- | --- | --- |
| `door-frame` | Zarge | `doorFrame.materialRef` |
| `leaf` | Türblatt | `leaf.materialRef` |
| `leaf-glass` | Glas des Ausschnitts bzw. Ganzglasblatt | `leaf.cutout.glazing` bzw. `leaf.materialRef` |
| `handle` | Griff | – |

**In der Wand** (beide, Flächen der [Wand](wand.md#flächennamen)): `reveal-left`, `reveal-right` (von außen gesehen), `reveal-top`, `reveal-bottom`, `wrap` beim Umschlag und `pocket` bei der Taschenschiebetür.

## Voreinstellung

- **Gespeichert** in `tool-presets.json` im nutzerlokalen Ordner (nie in Git), ein Objekt je Werkzeug, hier `window` (Fenster) bzw. `door` (Tür), mit den Schlüsseln der [Feldtabelle](#feldtabelle) und `null` für keine Angabe. Nicht darin: `description` und die berechneten Felder. Speichern ändert das Projekt nicht und ist kein Undo-Schritt (siehe [UI: Einstellungen](../ui/ui-README.md#einstellungen)).
- **Anfangswerte** ohne gespeicherte Werte: die Spalte *Standard* in [Feldtabelle Fenster](#feldtabelle-fenster) und [Feldtabelle Tür](#feldtabelle-tür). Eine neue Tür misst ab `slabTop`, hat 1 cm Bodenluft und einen Griff.
- **Lesen:** Ein Wert, den die Datei nicht hat oder den die Liste nicht erlaubt, ist der Standardwert; eine unlesbare Datei gilt als leer. Ein Verweis, den das Projekt nicht hat, steht wie gespeichert da und fällt erst beim Verwenden zurück.
- **Rückfälle** beim Anlegen, je mit Hinweis: Ein fehlender Layer wird der erste; ein fehlender Typ entfällt, das Fenster bzw. die Tür trägt seine Werte dann selbst. Andere Verweise ersetzt der Orchestrator nicht.
- **Was das Werkzeug überschreibt:** beim Fenster die Außenseite (zweiter Klick) und die Felder des Eckfensters (Methode), bei der Tür Bandseite und Aufschlagseite bzw. bei der Schiebetür die Schieberichtung (Quadrant des zweiten Klicks).
- **Mit einem Typ** in der Voreinstellung nimmt das Anlegen die Werte des Typs (siehe [ADR 0015](../../docs/adr/0015-typen-mit-ueberschreibung.md)). Ein Typ hat keine Lage, Maße, Höhe und Darstellung: Breite, Höhe und Brüstung bzw. Schwelle kommen auch dann aus der Voreinstellung.
- **Nicht darin** (gilt für die Sitzung): Ankerpunkt, Methode (beim Fenster *Fenster* oder *Eckfenster*, bei der Tür nur *Tür*) sowie *Breite Schenkel Partnerwand*, *Eckpfosten* und *Teilung zweiter Schenkel* der Infobox.
- **Bedienung:** Doppelklick auf das Werkzeug *Fenster* bzw. *Tür*, *Einstellungen › Werkzeug-Voreinstellungen: Fenster* bzw. *: Tür* oder Strg+T ohne Auswahl öffnen den Dialog. Pipette (Alt+Klick) liest, Spritze (Strg+Alt+Klick) überträgt sie, ohne die Lage in der Wand; auch das Speichern im Dialog schaltet die Spritze frei.
- **Infobox** (seit [#556](https://github.com/ghostcrawler24/Formwerk/issues/556), `workspace/OpeningTool.ts`): Mit *Fenster* bzw. *Tür* aktiv stehen nach Methode und Ankerpunkt die Felder des nächsten Fensters bzw. der nächsten Tür, dieselben wie bei einem ausgewählten. Es fehlen die Felder, die die Klicks setzen (*Außenseite*, *Bandseite*, Aufschlagseite, *Schieberichtung*), und die Gruppe *Eckfenster*. Ändern speichert die Voreinstellung. Werte aus dem Typ sind nur lesbar, mit dem Hinweis „Wert aus dem Typ …“; der Typ selbst und die Maße bleiben änderbar. Ein anderer *Anker der Höhe* speichert die nun feste Kante mit, die Öffnung bleibt also auf ihrer Höhe. Beim Eckfenster ist *Breite* die des Schenkels in der eigenen Wand.
- **Vorschau, Überschneidung, Hinweistext und Abstand** rechnen mit denselben Werten wie das Anlegen, auch mit denen des Typs (z. B. *Überdeckung* und Zarge der Tür). Überschneidung und Fang kennen auch den *Bezug der Höhe* (`workspace/OpeningHeight.ts`): die Oberkante der Decke unter der Mitte der Öffnung (mit Gefälle), das Geschoss und Projektnull, gerechnet ab der Unterkante der Wand. Die Unterkante der Wand liest das Werkzeug aus ihrem Mesh; beschneidet eine Decke die Wand unten oder oben, steht sie dort nicht, das Werkzeug lässt den Klick zu und der Kern entscheidet beim Anlegen. Decken auf ausgeblendeten Layern stehen nicht in der Szene: Das Werkzeug kennt sie nicht, der Kern schon.

## Offen

- Nichts offen: Die Feldnamen für `typeRef` mit den überschriebenen Werten sind mit dem Bauen festgelegt (siehe [Gebaut in M5](#gebaut-in-m5)).

Quellen: ADR [0004](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0004-block-and-subblock-are-rule-defined-roles.md), [0020](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0020-subblock-placement-is-relative-to-host-block.md), [0022](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0022-host-edits-that-invalidate-subblocks-are-blocked.md), [0069](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0069-wall-hosted-openings-use-axis-distance-and-vertical-offset.md), [0070](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0070-wall-hosted-openings-use-center-distance.md), [0071](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0071-windows-and-doors-share-opening-core-parameters.md) · Beispiel: [`fixtures/valid-wall-hosted-opening`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-wall-hosted-opening/objects/wall-001/)
