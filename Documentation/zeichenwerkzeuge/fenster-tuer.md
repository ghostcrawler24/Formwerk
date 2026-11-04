# Fenster (`window`) und Tür (`door`)

**Rolle:** Subblock (in einer [Wand](wand.md)) · **Priorität:** 1 · **Stand:** Prototyp (Öffnung); Teile beschlossen am 13.10.2026, für M5 ergänzt am 02.11.2026 (siehe [Beschlossen für M5](#beschlossen-für-m5)); Fenster setzen mit Loch in der Wand gebaut mit [#331](https://github.com/ghostcrawler24/Formwerk/issues/331), Fenster auswählen und einstellen mit [#332](https://github.com/ghostcrawler24/Formwerk/issues/332), Öffnung entlang der Wand verschieben mit [#337](https://github.com/ghostcrawler24/Formwerk/issues/337), Öffnung in eine andere Wand verschieben mit [#338](https://github.com/ghostcrawler24/Formwerk/issues/338), Öffnung entlang der Wand multiplizieren mit [#339](https://github.com/ghostcrawler24/Formwerk/issues/339), Fang auf Wandmitte und Nachbaröffnungen mit [#340](https://github.com/ghostcrawler24/Formwerk/issues/340), Rahmen, Glas, Fensterbank und Einbau mit [#333](https://github.com/ghostcrawler24/Formwerk/issues/333), Laibung und Umschlag einer Wandschicht mit [#343](https://github.com/ghostcrawler24/Formwerk/issues/343), Teilung des Fensters und Fensterband mit [#341](https://github.com/ghostcrawler24/Formwerk/issues/341), Höhe mit Bezug und Anker mit [#334](https://github.com/ghostcrawler24/Formwerk/issues/334) und Tür setzen mit [#335](https://github.com/ghostcrawler24/Formwerk/issues/335), Tür im Detail mit [#336](https://github.com/ghostcrawler24/Formwerk/issues/336) (siehe [Gebaut in M5](#gebaut-in-m5)), das Übrige nicht gebaut

- **Gehören immer zu einer Wand.** Die Datei liegt im Ordner der Wand, und `hostRef` nennt die Wand.
- **Gemeinsamer Teil `opening`:** `centerDistanceAlongHost` (Abstand der Öffnungsmitte vom Wandanfang), `width` und `height`. Mittig zu messen macht Verschieben und symmetrisches Vergrößern einfach.
- **Einbauposition in der Wandtiefe** (beschlossen am 13.10.2026): Bezug außen, innen, Mitte oder Kernschicht, plus Abstand. Gilt für Fenster und Tür.
- **Teile mit Baustoff:** Rahmen, Glas, Türblatt und Zarge haben jeweils einen [Baustoff](cad-attribute.md#baustoff), der Schnittschraffur und Oberfläche mitbringt.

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

## Prüfung und Wandänderungen

- **Nodes:** Die Parameter bilden den Haupt-Node. Dazu gehören die Pflicht-Teile als werkzeugspezifische Nodes: Rahmen, Verglasung und Flügel beim Fenster, Türblatt, Zarge und Aufschlag-Symbol bei der Tür. Optionale Teile wie Laibung oder Oberlicht hängen als Ergänzungs-Nodes außen (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#fenster)).
- **Der Kernel prüft:**
  - Der Host ist eine Wand.
  - Breite und Höhe sind größer als 0.
  - Zwei Öffnungen derselben Wand überschneiden sich nicht (**Validation Error**, Code `openingsOverlap`, gebaut mit [#330](https://github.com/ghostcrawler24/Formwerk/issues/330)): Die Meldung nennt beide Öffnungen („window opening window-002 overlaps door opening door-001“) und steht an der mit der größeren ID. Gemeint ist die Fläche in der Wand, Länge entlang der Achse (bei der Bogenwand entlang des Bogens) und Höhe über der Wandunterkante; Öffnungen, die sich nur berühren oder übereinander liegen, sind gültig. Eine Änderung, die eine Überschneidung erzeugt, ist blockiert.
  - Die Öffnung liegt innerhalb der Wandlänge und Wandhöhe. Das ist eine **Validation Warning** (Code `openingDoesNotFit`, Wortlaut „window opening window-001 extends beyond host wall length 4“ bzw. „… height 2.8“), kein Fehler: auch in der Bogenwand, wo die Länge die des Bogens ist.
- **Hinweis statt Sperre (neu, 12.10.2026):** Eine Wandänderung, nach der ein Fenster oder eine Tür nicht mehr in die Wand passt, ist **erlaubt, gibt aber eine Warnung mit Hinweis** (siehe [Fehler und Warnungen](../software-architektur/software-architektur-README.md#fehler-und-warnungen)). Der Nutzer kann ihn einmal bestätigen oder Hinweise in den Einstellungen ganz ausschalten. ADR [0014](../../docs/adr/0014-warnung-statt-sperre.md) „Warnung statt Sperre“ ersetzt ADR [0022](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0022-host-edits-that-invalidate-subblocks-are-blocked.md) des alten Repos (solche Änderungen blockieren). **Gebaut mit [#330](https://github.com/ghostcrawler24/Formwerk/issues/330):** Ecke verschieben, Wand teilen, Stutzen, Anpassen, Versetzen, Schnittpunkt, Kante krümmen und Einstellungen ändern lassen die Öffnung stehen und geben die Warnung; was blockiert, ist der Host (keine Wand), Breite oder Höhe nicht größer als 0, ein Wert außerhalb seiner Grenzen und die Überschneidung.
- **Danach** (beschlossen am 12.10.2026):
  - Das Fenster **bleibt genau so, wie es ist**, und wird **mit einer Warnung markiert**, wie eine veraltete Bemaßung. Formwerk verschiebt oder verkleinert es nicht von selbst.
  - Es erscheint in der **Liste der Warnungen**. Der Nutzer behebt es später selbst.
  - Ein **Model Commit ist trotzdem möglich**. Die Warnungen werden in der Zusammenfassung des Commits festgehalten (siehe [Git-Struktur](../git-struktur/git-struktur-README.md#formwerk-begriffe-und-git)).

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

**Stand:** Beschlossen am 02.11.2026 (Fragerunde vor dem Spec von M5), nicht gebaut. Was mit M5.1 kommt, ist markiert.

### Gemeinsam für Fenster und Tür

#### Platzieren und bewegen

- **Setzen wie in Archicad:** Der erste Klick auf die Wand setzt den **Ankerpunkt**, in der Infobox wählbar: linke Kante, Mitte oder rechte Kante. Der zweite Klick legt die Seite fest: beim Fenster die Außenseite, bei der Tür Bandseite und Aufschlagseite zugleich (einer der vier Quadranten um die Tür). Gespeichert wird immer die **Mitte** (`centerDistanceAlongHost`), der Ankerpunkt nicht.
- **Entlang der Wand verschieben:** Ziehen oder Verschieben mit Abstand ändert nur `centerDistanceAlongHost` (siehe [Wand](wand.md), *Verschieben*: einzeln verschieben kommt mit M5). Gebaut mit [#337](https://github.com/ghostcrawler24/Formwerk/issues/337), siehe [Gebaut in M5](#gebaut-in-m5).
- **In eine andere Wand ziehen:** Die Datei wandert in den Ordner der neuen Wand, `hostRef` nennt sie; ein Undo-Schritt. Gebaut mit [#338](https://github.com/ghostcrawler24/Formwerk/issues/338), siehe [Gebaut in M5](#gebaut-in-m5).
- **Multiplizieren entlang der Wand:** *n* Kopien mit Abstand in derselben Wand, je mit neuer ID. Gebaut mit [#339](https://github.com/ghostcrawler24/Formwerk/issues/339), siehe [Gebaut in M5](#gebaut-in-m5).
- **Fang** beim Setzen und Verschieben auf die Mitte der Wand und auf Abstände zu den Nachbaröffnungen. Gebaut mit [#340](https://github.com/ghostcrawler24/Formwerk/issues/340), siehe [Gebaut in M5](#gebaut-in-m5).

#### Höhe

- **Bezug wählbar:** Wandunterkante (Standard beim Fenster), Geschoss oder Projektnull. Gebaut mit [#334](https://github.com/ghostcrawler24/Formwerk/issues/334), siehe [Gebaut in M5](#gebaut-in-m5).
- **Anker wählbar:** Brüstung bzw. Schwelle fest (Standard) oder **Sturz fest**. Mit Anker Sturz wächst die Öffnung bei mehr Höhe nach unten.
- **Tür ab Oberkante Decke** (Standard der Tür): Steht die Wand auf einer Decke, misst die Schwelle ab deren Oberkante (Fertigboden) und folgt ihr, wenn sich der Aufbau ändert; ohne Decke ab Wandunterkante. Die Decke wird **berechnet**, nicht gespeichert: der Kernel sucht die Decke unter der Öffnung (gleiches Geschoss, Oberkante am nächsten zur Wandunterkante). Gespeichert ist nur der Bezug „Decke“.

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
- **Als Typ speichern** macht aus einem ausgewählten Fenster einen neuen Typ. Überschriebene Werte sind in Infobox und Einstellungsdialog markiert, mit *In Typ übernehmen* und *Auf Typ zurücksetzen*.
- Archicad kennt dafür nur Favoriten, die kopiert werden. Formwerk verweist, wie bei Aufbauten.

#### Prüfung und Hilfe

- **Validation Error:** Zwei Öffnungen in derselben Wand überschneiden sich.
- **Warnung** (wie beschlossen, siehe [Prüfung und Wandänderungen](#prüfung-und-wandänderungen)): Nach einer Wandänderung passt die Öffnung nicht mehr in die Wand.
- **In Wand einpassen:** ein Befehl in der Liste der Warnungen und im Rechtsklick-Menü. Er schiebt bzw. verkleinert die Öffnung, bis sie passt (ein Undo-Schritt). Formwerk tut das nie von selbst.
- **Hinweis bei schmaler Tür:** Liegt das lichte Maß unter einem Grenzwert (z. B. 0,80 m nach SIA 500), gibt es einen abschaltbaren Hinweis, keinen Error. Der Grenzwert ist Daten.
- **Liste der Warnungen:** das bestehende Panel *Prüfung* (entschieden am 03.11.2026 im Spec [#302](https://github.com/ghostcrawler24/Formwerk/issues/302), statt eines eigenen Panels *Warnungen*): Ein Klick auf eine Zeile wählt das Bauteil aus, dazu ein Warnsymbol am Bauteil im Grundriss und der Zähler in der Statusleiste.

#### Darstellung

- **Grundriss** in M5 voll wie 1:50: Rahmen, Glaslinien, Fensterbank, Laibungslinien und Anschlag im Schnitt, bei der Tür Zarge, Blatt und Aufschlag-Symbol. Einfachere Stufen (1:100, 1:200) kommen mit den Modellansichtsoptionen in M14.
- **3D:** Flügel und Türblätter geschlossen. Öffnungslinien (Dreieck für Dreh, Kipp) in Ansicht und Schnitt kommen mit M14.

#### Mengen

Berechnet, nie gespeichert: Rohbau- und Rahmenmaß, Rohbaufläche, **Glasfläche** und **Rahmenanteil**, **lichtes Maß** der Tür, **Laibungsflächen** innen und außen.

### Fenster

- **Teilung mit Pfosten und Kämpfern:** senkrechte Pfosten und waagrechte Kämpfer mit eigener Breite. Die Felder dazwischen sind frei bemessen (z. B. 1/3 – 2/3), und jedes Feld hat seine Öffnungsart (fest, Dreh, Drehkipp, Kipp) und seinen Anschlag. Das ersetzt die „Anzahl Flügel“ und deckt auch ein Oberlicht im Fenster ab.
- **Fensterband:** viele Felder in einer langen Öffnung mit Pfosten, in M5.
- **Leeres Fenster:** ein Fenster ohne Rahmen und Glas (Durchgang, Nische mit Tiefe), in M5, wie die „Leere Öffnung“ in Archicad. Es ist ein Fenster, keine [Öffnung](oeffnung.md): Die allgemeine Öffnung beliebiger Form, auch über mehrere Bauteile, bleibt in M20.
- **Mit M5.1:** **Eckfenster** über eine verknüpfte Wandecke (mit Eckpfosten oder Ganzglasecke) und **Rund- und Bogenfenster** (oberer Abschluss als Bogen oder ganz rund).

### Tür

- **Türarten:** einflügelige und **zweiflügelige** Drehflügeltür (gleich oder ungleich breit, Stand- und Gangflügel) in M5; **Schiebetür** (vor der Wand laufend und in die Wand laufend) mit M5.1. Falt- und Pendeltür bleiben später.
- **Türblatt:** glatt, mit **Glasausschnitt** (Lage, Größe, Verglasung wie beim Fenster) oder **Ganzglas** in M5; **Füllung/Kassetten** mit M5.1.
- **Bodenluft** (Unterschnitt, z. B. 7 mm) und ein **einfacher Griff** in 3D (Seite aus der Bandseite, später durch einen Node *Objekt* ersetzbar).
- **Aufschlag-Symbol wählbar:** Bogen voll, gestrichelt oder aus, dazu das geöffnete Blatt als Linie im Öffnungswinkel; Stift wählbar.
- **Drehrichtung nach DIN:** Infobox und Türliste zeigen „DIN links“ oder „DIN rechts“ (gesehen von der Aufschlagseite), berechnet aus Bandseite und Aufschlag. Gespeichert bleiben Bandseite und Wandseite.
- **Oberlicht und Seitenteil** bleiben Ergänzungs-Nodes mit M11.

### Nodes

M5 speichert alles als Parameter des Haupt-Nodes und seiner werkzeugspezifischen Teile (Rahmen, Teilung, Verglasung, Fensterbank, Laibung, Türblatt, Zarge, Aufschlag-Symbol), so dass M11 sie ohne Umbau als Nodes zeigt. Die Ergänzungs-Nodes (Laibungsbekleidung, Storen, Sturz, Oberlicht, Seitenteil) kommen mit M11 (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#fenster)).

## Gebaut in M5

**Fenster setzen: Loch in der Wand** ([#331](https://github.com/ghostcrawler24/Formwerk/issues/331), Tracer Bullet von Fenster und Tür):

- **Werkzeug *Fenster*** (Symbol `window`, Taste N) in der Werkzeugleiste nach *Decke*. Über einer Wand zeigt die Vorschau das Fenster in der Wand (Rohbaumaß der Voreinstellung über die Wanddicke), die Live-Anzeige und der Tracker den **Abstand** des Ankerpunkts vom Wandanfang; der Abstand lässt sich tippen (Enter setzt die Lage). Der **Ankerpunkt** steht in der Infobox als Symbol-Knöpfe *Linke Kante*, *Mitte*, *Rechte Kante* (`anchor-left`, `anchor-center`, `anchor-right`, Standard Mitte, für die Sitzung); die linke Kante ist die zum Wandanfang. Der erste Klick setzt die Lage, der zweite auf eine Seite der Wand die Außenseite. Über keiner Wand setzt das Werkzeug nichts („Fenster nur in eine Wand setzen“), über einer anderen Öffnung der Wand auch nicht und nennt sie.
- **„Fenster anlegen“** (Befehl `createWindow`, ein Undo-Schritt): Wand, Abstand des Ankerpunkts, Ankerpunkt, Außenseite und die **Werkzeug-Voreinstellung *Fenster*** (nutzerlokal, `tool-presets.json` → `window`). Der Kernel rechnet die Mitte aus dem Ankerpunkt (± halbe Breite) und schreibt genau eine Datei `objects/<wand>/<window-NNN>.json` (`role: subblock`, `placement.coordinateFrame: host`, `references.hostRef`, `layerRef`, Name „Fenster“). Fehlt eine Voreinstellung, gilt der Standard der Feldtabelle; einen Layer, den das Projekt nicht hat, ersetzt der erste Layer mit Hinweis. Überschneidet das Fenster eine andere Öffnung, ist es blockiert; ragt es aus der Wand, gilt es mit Warnung.
- **Feldtabelle** (Parameterliste des Fensters): `width` und `height` in `parameters.opening` (Rohbaumaß, > 0; Gruppe *Maße*, Standard 1,00 × 1,25 m), `sillHeight` (Brüstungshöhe, Gruppe *Höhe*, neu 0,90 m), `exteriorSide` (`left`/`right`, die Wandseite außen, gesehen vom Wandanfang zum Ende; Gruppe *Lage*, Standard `left`), `layerRef`. `centerDistanceAlongHost` ist die Lage, kein Parameter. Das alte Format (nur `opening` und `sillHeight`) bleibt gültig; `exteriorSide` liest es als Standard `left`.
- **Typisierte Öffnungsparameter** (`OpeningParameters`, ADR 0004): ID, Wand, Art, Mitte, Breite, Unter- und Oberkante über der Wandunterkante, Außenseite, die **beiden Enden im Grundriss** (in der Bogenwand auf dem Bogen, so weit auseinander wie die Breite: das Fenster bleibt eben und sitzt als Sehne), ob es eine Warnung trägt, Cache-Key (Record und Wand). Die typisierten Wandparameter tragen die Öffnungen ihrer Wand; der Cache-Key der Wand enthält ihre Öffnungen und keine anderen.
- **Loch in der Wand:** je Wandschicht ein Quader des Rohbaumaßes durch die ganze Wand per Difference (gerade Laibung); die Flächen im Loch heißen `reveal-left`, `reveal-right` (gesehen von außen), `reveal-bottom`, `reveal-top`. Im Grundriss schneidet das Loch jede Schicht, wenn die Schnittebene (1,10 m) zwischen Unter- und Oberkante liegt, mit Kontur an den Laibungen; darüber oder darunter bleibt die Wand ganz. Der Grundriss entsteht dabei analytisch aus dem Wandstreifen (Kerben wie an einem T-Anschluss), nicht aus dem Schnitt der Meshes.
- **Szene:** `StoreyScene.openings` mit den Fenstern und Türen des Geschosses ihrer Wand (`SceneOpening`: ID, Wand, Art, Mitte, Breite, Unter-/Oberkante, Enden, Außenseite, Warnung ja/nein, Sperre, AI Access). Ein eigener Körper des Fensters (Rahmen, Glas) kommt mit #333; bis dahin ist das Fenster als Loch zu sehen.

**Fenster auswählen und einstellen** ([#332](https://github.com/ghostcrawler24/Formwerk/issues/332)):

- **Im Grundriss** ist eine Öffnung die Fläche ihres Lochs über die ganze Wand (`SceneOutline` mit der ID der Öffnung, Art `cut`, Stift der Wandkontur; `WallOpening::plan_outline`): zwischen den Linien durch ihre Enden quer zur Sehne, von der rechten bis zur linken Wandfläche. Sie hat keine eigenen Linien; sie ist die Fläche, die ein Klick trifft und die Hervorhebung färbt. Geht die Schnittebene durch das Fenster, trifft ein Klick ins Loch nur das Fenster; liegt es darüber oder darunter, trifft der Klick die Wand und **Tab** schaltet zum Fenster weiter. In *3D* wählt ein Klick das Fenster an seinem Körper (seit #333).
- **Auswahl:** Klick, Shift+Klick, Rechteck, Tab und *Suchen & Auswählen* nehmen Fenster wie andere Bauteile; die Auswahl kennt sie aus `StoreyScene.openings` (`SelectableScene.openings`), auch ohne Mesh. Strg+A und der Markierungsbereich gehen über die Meshes und nehmen Fenster mit ihrem Körper mit (seit #333; ein leeres Fenster ohne Fensterbank hat keinen). Ein Fenster auf einem **gesperrten** Layer ist zu sehen, aber weder auswählbar noch änderbar (der Kernel blockiert jede Änderung mit „Das Fenster window-001 liegt auf dem gesperrten Layer …“); eines auf einem **ausgeblendeten** Layer fehlt in Szene und Grundriss, sein Loch in der Wand bleibt (es gilt der eigene `layerRef` des Fensters, nicht der der Wand).
- **Einstellungsdialog** (Doppelklick, Strg+T) und **Infobox** aus der Parameterliste des Fensters, gruppiert in *Lage* (`exteriorSide`), *Maße* (`width`, `height`), *Höhe* (`sillHeight`), *Darstellung* (`layerRef`) und *Allgemein* (`renovationStatus`, `description`); seit #333 auch *Rahmen*, *Verglasung* und *Fensterbank*; die übrigen Gruppen kommen mit ihren Tickets. Die Infobox des ausgewählten Fensters zeigt Breite, Höhe, Brüstungshöhe, Außenseite, Layer und Umbau-Status, jede Änderung ist „Einstellungen ändern“. Mehrere Fenster ändert man gemeinsam (verschiedene Werte „verschieden“). Überschneidet ein geändertes Fenster eine andere Öffnung, ist die Änderung blockiert; ragt es aus der Wand, gilt sie mit Warnung.
- **Umbau-Status** (`renovationStatus`, Teil A) wie an Wand und Decke, im Rahmen des Records nach dem Namen.
- **Löschen** eines Fensters ändert nur seine Datei; die Wand rechnet ihr Loch über den Cache-Key neu. Mit ihrer Wand werden Fenster weiter verschoben, gedreht, gespiegelt, kopiert und gelöscht.
- **Pipette und Spritze:** Alt+Klick auf ein Fenster übernimmt seine Werte in die Werkzeug-Voreinstellung *Fenster* und schaltet das Werkzeug ein; Strg+Alt+Klick überträgt sie auf ein Fenster (Undo-Schritt „Spritze“), ohne seine Lage in der Wand.

**Öffnung entlang der Wand verschieben** ([#337](https://github.com/ghostcrawler24/Formwerk/issues/337)):

- **Befehl „Öffnung verschieben“** (`moveOpenings`, Kernel `ProjectChange::MoveOpenings(Vec<OpeningMove>)`, `OpeningMove { entityId, centerDistance }`): setzt die neue Mitte von einer oder mehreren Öffnungen (Fenster und Türen, auch in verschiedenen Wänden) in **einem** Undo-Schritt. Geschrieben wird nur `parameters.opening.centerDistanceAlongHost` der jeweiligen Datei (auf 1e-9 m gerundet); Seite, Höhen und Wand bleiben. Dieselbe Mitte ist kein Schritt. Eine Öffnung, die danach aus der Wand ragt, trägt die Warnung `openingDoesNotFit` ([ADR 0014](../../docs/adr/0014-warnung-statt-sperre.md)); eine Überschneidung mit einer anderen Öffnung blockiert (`openingsOverlap`), ebenso ein gesperrter Layer. Keine Öffnung, eine ID, die kein Fenster und keine Tür ist, und eine Mitte, die keine Zahl ist, sind ein Fehler des Kernels.
- **Pet Palette:** Auf einer ausgewählten Öffnung (Hotspot `body`) bietet die Pet Palette nur *Entlang der Wand verschieben* (Symbol `move-along`, `MOVE_ALONG_ACTION`); die Wandaktionen gehören den Wänden, bei einer Auswahl aus Wänden und Öffnungen sind sie ausgegraut. Der Klick auf den Körper startet es (Bezugspunkt), der nächste Klick ist der Zielpunkt („Zielpunkt klicken, Escape bricht ab.“). Jede Öffnung rückt um den Teil des Wegs, der entlang **ihrer** Wand verläuft (Richtung der Sehne zwischen ihren Enden), auf den Millimeter gerundet; der Weg quer zur Wand zählt nicht. Die Vorschau zeigt die Umrisse der Öffnungen an ihrem neuen Ort, die Live-Anzeige den Weg der ersten. Den **Abstand tippen** geht wie beim Verschieben im Tracker (Eingabefeld am Zeiger, Enter).
- **Mock:** `mock/changes/MoveOpenings.ts` rechnet wie der Kern (Warnung, Überschneidung, Sperre); Parität `oeffnung-verschieben.json`.

**Öffnung entlang der Wand multiplizieren** ([#339](https://github.com/ghostcrawler24/Formwerk/issues/339)):

- **Befehl „Öffnung multiplizieren“** (`multiplyOpening`, Kernel `ProjectChange::MultiplyOpening(MultiplyOpening)`, `MultiplyOpening { entityId, count, distance }`): macht `count` Kopien eines Fensters oder einer Tür entlang **derselben** Wand; Kopie *i* liegt *i* · `distance` von der Mitte des Originals entfernt (negativ: zum Wandanfang). Jede Kopie ist eine Datei im Ordner der Wand (`objects/<wand>/<id>.json`) mit neuer ID (`window-NNN`, `door-NNN`, in `ChangeOutcome::new_entity_ids`) und dem Zähler in `id-counters.json`; nur `id` und `parameters.opening.centerDistanceAlongHost` weichen vom Original ab. **Ein** Undo-Schritt „Öffnung multiplizieren“. Eine Kopie, die aus der Wand ragt, trägt die Warnung `openingDoesNotFit`; eine Kopie, die eine andere Öffnung (auch eine andere Kopie) überschneidet, lehnt die **ganze** Änderung ab (`openingsOverlap`, Meldung nennt beide), ebenso ein gesperrter Layer. Keine Öffnung, keine Kopie (`count` 0) und ein `distance`, das keine Zahl ist, sind ein Fehler des Kernels.
- **Pet Palette:** Auf einer ausgewählten Öffnung steht hinter *Entlang der Wand verschieben* der Eintrag *Öffnung multiplizieren* (Symbol `multiply`, `MULTIPLY_OPENING_ACTION`, `forOpenings`): ein Dialog mit *Anzahl* (ganze Zahl ab 1) und *Abstand je Kopie* (Längeneinheit des Projekts, nicht 0), OK schickt die Änderung. Nur eine Öffnung auf einmal; der Dialog *Multiplizieren* der Wände bleibt unverändert.
- **Mock:** `mock/changes/MultiplyOpening.ts` rechnet wie der Kern (Warnung, Überschneidung, Sperre); Parität `oeffnung-multiplizieren.json`.

**Fang auf Wandmitte und Nachbaröffnungen** ([#340](https://github.com/ghostcrawler24/Formwerk/issues/340)):

- **Fangarten** (Modul `app/src/workspace/OpeningSnap.ts`, reine Funktionen entlang der Wand; Toleranz 0,10 m): die **Mitte der Öffnung** fängt auf die Mitte der Wand (`openingCentre`, „Wandmitte“), auf einen **gleichen Abstand** wie ihn die Öffnungen der Wand sonst lassen, also vom Wandanfang zur ersten, zwischen zwei Öffnungen und von der letzten zum Wandende (`openingGap`, „Gleicher Abstand 0.50 m“), auf die **Kante** einer Nachbaröffnung, der Abstand 0 (`openingEdge`, „An Kante von window-001“), und auf die **Flucht** einer Kante einer Nachbaröffnung in anderer Höhe (`openingFlush`, „Flucht mit window-003“; in gleicher Höhe wäre es eine Überschneidung). Vorrang bei gleichem Abstand: Wandmitte, Abstand und Kante, Flucht. Die Marke ist die Vorschauform `snapMarker` auf der Wandachse; die Fangarten haben Symbol und Namen in `SNAP_LOOKS`, die Zeichenhilfe sucht sie nicht (`find` liefert `null`), sie hängen nicht am Schalter *Fang*.
- **Setzen** (Werkzeug *Fenster*): fängt der Zeiger auf einen Nachbarn, zeigt der Tracker (Feld *Länge*) und die Live-Anzeige den **Abstand zum Nachbarn** (Kante zu Kante), sonst den Abstand des Ankerpunkts vom Wandanfang. **Ein getippter Abstand bezieht sich auf das, was der Tracker zeigt:** im Beispiel „0,8“ setzt die Öffnung 0,8 m neben den Nachbarn, auf der Seite, auf der der Zeiger stand. Die Tür (#335) benutzt `snapOpening` und `centreForDistance` ebenso.
- **Verschieben** (*Entlang der Wand verschieben*): die neue Mitte der ersten ausgewählten Öffnung fängt auf Wandmitte, Abstände, Kanten und Fluchten der **übrigen** Öffnungen der Wand; die anderen ausgewählten Öffnungen behalten ihren Weg relativ dazu. Der Tracker bleibt der des Verschiebens (Weg vom Bezugspunkt, getippt gilt er ungefangen); der Abstand zum Nachbarn steht im Text der Marke.
- Test: `app/tests/opening-snap.test.tsx`.

**Öffnung in eine andere Wand verschieben** ([#338](https://github.com/ghostcrawler24/Formwerk/issues/338)):

- **Befehl „Öffnung in andere Wand verschieben“** (`rehostOpening`, Kernel `ProjectChange::RehostOpening(OpeningRehost)`, `OpeningRehost { entityId, hostRef, centerDistance }`; Fehlertext „Die Öffnung wurde nicht in die andere Wand verschoben“): Das Fenster oder die Tür behält ID und alle Werte; `references.hostRef` nennt die neue Wand, `parameters.opening.centerDistanceAlongHost` die neue Mitte (auf 1e-9 m gerundet), und die **Datei wandert** von `objects/<alte-wand>/<id>.json` nach `objects/<neue-wand>/<id>.json` (alter Pfad gelöscht). Git zeigt das im Status als **Umbenennung**; Undo und Redo stellen den alten Pfad wieder her. Ein Undo-Schritt.
- **Gegenrichtung:** Laufen die Achsen der alten und der neuen Wand gegeneinander (Skalarprodukt der Richtungen kleiner null), tauschen `left` und `right` bei `exteriorSide` (und, wo vorhanden, `hingeSide`, `swingSide`), damit die **Seite im Raum** bleibt: außen bleibt außen, nicht die Wandseite. Bei gleicher Richtung bleiben die Werte.
- Überschneidung mit einer Öffnung der neuen Wand blockiert (`openingsOverlap`), Herausragen warnt (`openingDoesNotFit`), ein gesperrter Layer blockiert; eine ID, die kein Fenster und keine Tür ist, eine Wand, die keine Wand ist, und eine Mitte, die keine Zahl ist, sind ein Fehler des Kernels.
- **Pet Palette:** Auf einer ausgewählten Öffnung steht *In andere Wand verschieben* (Symbol `rehost`, `REHOST_ACTION` in `RehostAction.ts`, Hotspot `body`, `forOpenings`) hinter *Öffnung multiplizieren*; nur für genau eine Öffnung. Nach der Wahl klickt man in die andere Wand („In die andere Wand klicken, Escape bricht ab.“): Die Mitte liegt dort, wo der Klick auf die Achse der Zielwand fällt, auf den Millimeter gerundet. Ein Klick in die eigene Wand oder neben jede Wand tut nichts.
- **Mock:** `mock/changes/RehostOpening.ts` rechnet wie der Kern (Seitentausch, Warnung, Überschneidung, Sperre); Parität `oeffnung-andere-wand.json`.

**Rahmen, Glas, Fensterbank und Einbau** ([#333](https://github.com/ghostcrawler24/Formwerk/issues/333)):

- **Feldnamen** (in `parameters`, Gruppe in Klammern):
  - **Einbau** (gemeinsam mit der Tür, `opening/fields.rs`): `installationGap` (Einbaufuge ab 0, *Maße*, Standard 1 cm), `insetReference` (`exterior`, `interior`, `center`, `core` = Außenseite der ersten Kernschicht von außen; *Lage*, Standard `center`), `insetOffset` (Abstand von dort in die Wand hinein, bei `center` nach innen; *Lage*, Standard 0).
  - **Rahmenmaß** `frameWidth`, `frameHeight` (*Maße*): Rohbaumaß minus zweimal Einbaufuge, **berechnet, nie gespeichert**; die Parameterliste führt sie als nur lesbar (`ParameterDefinition.readOnly`), Setzen ist eine ungültige Änderung, in den Werkzeug-Voreinstellungen fehlen sie.
  - **Art** `windowKind` (`standard`, `empty` = leeres Fenster ohne Rahmen und Glas; *Rahmen*, Standard `standard`).
  - **Rahmen** (*Rahmen*, nur bei `standard`): `frame.sides` (`coupled`/`perSide`, kein Feld der Datei: `perSide`, solange `frame.widths` steht), `frame.width` (gekoppelt, > 0, Standard 7 cm) oder `frame.widths.{top, bottom, left, right}` (je Seite, links/rechts **von außen gesehen**; eine fehlende Seite liest die gekoppelte Breite), `frame.depth` (> 0, Standard 7 cm), `frame.materialRef` (Baustoff, optional). Je Seite → gekoppelt nimmt die Breite oben.
  - **Verglasung** (*Verglasung*, nur bei `standard`): `glazing.thickness` (> 0, Standard 2,4 cm), `glazing.materialRef` (optional), `glazing.panes` (1–3, Standard 2, nur Info).
  - **Fensterbank** (*Fensterbank*): `sillInterior`, `sillExterior` je als Schalter (an, solange das Objekt in der Datei steht); ihre Felder `projection` (Ausladung über die Wandfläche, ab 0), `thickness` (> 0), `sideOverhang` (seitlicher Überstand über das Rohbaumaß, ab 0) und `materialRef` gelten nur, wenn sie an ist. Standard innen 3 / 2,5 / 2 cm, außen 5 / 3 / 2 cm. Ein neues Fenster hat keine Fensterbank.
- **Prüfung:** Ein Wert außerhalb seiner Grenzen ist ein **Validation Error** („window opening window-001 frame.width must be greater than zero“, „… glazing.panes must be from 1 to 3“). Jede Ansichtsbreite muss kleiner sein als das halbe Rahmenmaß quer zu ihr (links/rechts gegen die Rahmenbreite, oben/unten gegen die Rahmenhöhe): „… frame.width must be less than half the frame width 1.18“.
- **Neues Fenster:** schreibt Einbaufuge, Einbauposition, Art, `frame.width`, `frame.depth` und `glazing.thickness`/`panes` mit; das alte Format ohne sie bleibt gültig und liest die Standardwerte.
- **Typisierte Öffnungsparameter** ergänzt um `floor` (z der Wandachse), `installation_gap`, `frame_size`, `wall_faces` und `inset_faces` (Außen- und Innenfläche von Wand und Rahmen quer zur Achse, nach links positiv; beim leeren Fenster eine Ebene) und `window()` mit den Teilen `WindowParts { frame: WindowFrame { widths [oben, unten, links, rechts], depth, material, surface }, glazing: WindowGlazing { thickness, panes, material, surface }, sill_interior / sill_exterior: WindowSill { projection, thickness, side_overhang, material, surface } }`. Der Cache-Key des Fensters enthält zusätzlich die Baustoffe seiner Teile und deren Oberflächen.
- **Körper** (`geometry::WindowBody`, aus den typisierten Öffnungsparametern): Rahmen aus vier Quadern (Seitenteile über die ganze Höhe, oben und unten dazwischen), Glas in der Mitte der Rahmentiefe, Fensterbänke auf der Unterkante des Rohbaumaßes vom Rahmen bis über die Wandfläche; alles Extrusionen im Bezugssystem der Wand, in der Bogenwand auf der Sehne, vereinigt zu **einem Mesh je Fenster** mit seiner ID. Flächennamen `frame`, `glass`, `sill-interior`, `sill-exterior`. Ein leeres Fenster ohne Fensterbank hat keinen Körper.
- **3D:** Jede Gruppe zeigt die Oberfläche ihres Baustoffs; **Glas ist durchsichtig**, wenn die Oberfläche seines Baustoffs eine Transparenz hat (`SceneSurface.transparency`). Der Standardsatz neuer Projekte hat noch keinen Glas-Baustoff.
- **Einstellungsdialog:** Gruppen *Rahmen* (Art, Ansichtsbreiten gekoppelt/je Seite, Rahmentiefe, Baustoff), *Verglasung* und *Fensterbank*; die Felder einer Fensterbank erscheinen erst, wenn sie eingeschaltet ist, die Breiten je Seite erst bei *Je Seite*, beim leeren Fenster fehlen Rahmen und Verglasung (eine Bedingung gilt nur, solange das Feld, an dem sie hängt, selbst gilt). Das Rahmenmaß steht in *Maße* und ist nur lesbar; die Infobox lässt es weg.
- **Grundriss** (Grundriss-Stücke der Szene, `SceneLine` mit der ID des Fensters im Stift der Wandkontur): was die Schnittebene schneidet (Seitenteile des Rahmens, Glas), als Kontur (`contour`), was darunter liegt (unterer Rahmen, Fensterbänke), als Ansichtslinie (`view`), was darüber liegt, nicht. Die Fläche der Öffnung aus #332 bleibt als Trefferfläche.
- **Höhe mit Bezug und Anker** (#334, gemeinsam für Fenster und Tür in `component/opening/height.rs`): Felder der Gruppe *Höhe* `parameters.heightReference` (`wallBase`, `storey`, `projectZero`; `slabTop` steht in der Wahlliste, der Kernel lehnt ihn bis #348 mit einem Validation Error ab; Standard `wallBase`), `parameters.heightAnchor` (`bottom`, `top`; Standard `bottom`), `parameters.sillHeight` (beim Fenster, bei der Tür `thresholdHeight`; nur bei Anker unten) und `parameters.headHeight` (Sturzhöhe, nur bei Anker oben, in der Parameterliste als Bedingung `heightAnchor` = `top`). **Gespeichert wird der Wert an der festen Kante**; er misst von der Wandunterkante (z der Wandachse), von der Höhe (`elevation`) des Base Storey der Wand oder von Projektnull. Die typisierten Öffnungsparameter rechnen daraus `bottom` und `top` über der Wandunterkante (`OpeningParameters::bottom/top` bleiben wie bisher; `floor()` ist das z der Achse). Mit festem Sturz verschiebt eine neue Höhe die Unterkante. Ohne `headHeight` liest der Kernel bei Anker oben die Oberkante aus Brüstung plus Höhe; setzt eine Änderung den Anker auf oben, ohne `headHeight` zu nennen, schreibt der Kernel die jetzige Oberkante als `headHeight` mit, damit die Öffnung stehen bleibt; setzt sie ihn zurück auf unten, ohne `sillHeight` (Tür `thresholdHeight`) zu nennen, schreibt er entsprechend die jetzige Unterkante. Ein Record ohne Bezug und Anker (altes Format) ist `wallBase` und `bottom`. Hebt man das Geschoss oder die Wand, folgt die Öffnung ihrem Bezug (bei `projectZero` bleibt sie stehen); passt sie danach nicht mehr in die Wand, trägt sie die Warnung `openingDoesNotFit`. Die Fenster-Voreinstellungen (Werkzeug) führen Bezug, Anker und Sturzhöhe ohne Wert. Der Mock rechnet den Bezug nicht (er kennt keine Geschosshöhen der Wand): er misst immer ab Wandunterkante.


**Laibung und Umschlag einer Wandschicht** ([#343](https://github.com/ghostcrawler24/Formwerk/issues/343)):

- **Feldtabelle** (gemeinsamer Teil `opening`, Gruppe *Laibung*): `parameters.reveal.interiorAngle` (*Winkel innen*), `exteriorAngle` (*Winkel außen*), `headAngle` (*Winkel Sturz*), `sillAngle` (*Winkel Brüstung*), je in Grad von 0 bis 60, Standard 0 (gerade); `rebateDepth` (*Anschlag*, m, ab 0, Standard 0); `wrapLayer` (*Umgeschlagene Schicht*, ganze Zahl ab 1, von der linken Wandfläche gezählt wie `referenceLayerBoundary`, leer = keine). Ein neues Fenster lässt `reveal` weg und hat eine gerade Laibung; ein Fenster ohne `reveal` liest alles als Standard.
- **Prüfung** (Validation Error am Fenster): ein Winkel oder Anschlag außerhalb der Grenzen („window opening window-001 parameters.reveal.interiorAngle must be a number from 0 to 60“), ein Anschlag nicht kleiner als die äußere Schicht der Wand, die auf der Außenseite („… rebateDepth must be less than 0.115, the thickness of the outer layer of its wall“), eine umgeschlagene Schicht, die der Aufbau der Wand nicht hat („… wrapLayer must be a whole number from 1 to 3, a layer of its wall“). „Einstellungen ändern“ ist dann blockiert.
- **Laibungsknick:** Die Laibung knickt in der **Mitte des Rahmens**, an der Einbauposition (`insetReference`, `insetOffset`, #333; `OpeningParameters::inset_faces`); beim Standard *Mitte* ist das die Mitte der Wanddicke. Dort ist das Loch so breit und hoch wie das Rohbaumaß. Schräg gibt jede Seite zur Wandfläche hin um den Tangens ihres Winkels je Meter Tiefe nach: außen mit `exteriorAngle`, innen mit `interiorAngle` (im Grundriss je ein Trapez). Sturz und Brüstung schräg steigen bzw. fallen vom Knick zur Innenfläche (`headAngle`, `sillAngle`), als Keil über bzw. unter dem Loch, geschnitten mit „Schnitt mit einer Ebene“ (`Solid::Trim`); außen bleiben sie waagrecht.
- **Anschlag:** Die äußere Schicht (bei `exteriorSide` `left` die erste, bei `right` die letzte; bei der Tür die erste) steht um `rebateDepth` an beiden Seiten und oben ins Loch vor; an der Brüstung nicht. In einer Wand mit einer Schicht ist das die ganze Wand.
- **Umschlag:** Die umgeschlagene Schicht reicht als Streifen ihrer Dicke von ihrer vom Rahmen abgewandten Fläche bis an die ihr zugewandte Fläche des Rahmens in die Laibung, an beiden Seiten und oben (`Union` mit der Schicht), bündig mit ihrer eigenen, dadurch schmaleren Laibung. Liegt der Rahmen in ihr, hat sie keinen Streifen. Ohne Umschlag enden alle Schichten gerade am Loch.
- **Flächennamen:** Die Laibungsflächen der Wand heißen weiter `reveal-left`, `reveal-right` (von außen gesehen), `reveal-top`, `reveal-bottom`, auch wo sie schräg sind; die Flächen des Streifens auf der Laibung der anderen Schichten `wrap`.
- **Grundriss:** Die Schnittflächen der Schichten enden an den schrägen Laibungen (mit Knick in der Mitte des Rahmens) und am Anschlag; Laibung und Stufe des Anschlags sind Kontur. Den Streifen des Umschlags in der Laibung der anderen Schichten zeigt der Grundriss noch nicht.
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

**Tür setzen** ([#335](https://github.com/ghostcrawler24/Formwerk/issues/335), Tracer Bullet der Tür: einflügelige Drehflügeltür mit glattem Blatt und Blockzarge):

- **Werkzeug *Tür*** (Symbol `door`, Taste D) in der Werkzeugleiste nach *Fenster*, gesetzt wie das Fenster: Ankerpunkt in der Infobox (dieselben Symbol-Knöpfe, eigene Sitzungseinstellung), Vorschau in der Wand, Abstand im Tracker, Fang auf Wandmitte und Nachbarn wie das Fenster (`snapOpening`, #340), erster Klick die Lage. Danach gibt der **Quadrant** unter dem Zeiger (links oder rechts der Türmitte × Wandseite) Bandseite und Aufschlagseite zugleich: die Vorschau zeigt das geöffnete Blatt mit Aufschlagbogen in diesem Quadranten, der Hinweis die Drehrichtung („Tür 1,00 × 2,10 m, DIN rechts: in den Quadranten des Aufschlags klicken.“); der zweite Klick setzt die Tür. Die Taste D ist auch die der Segmentart *Bogen: drei Punkte*; solange die Palette *Segment* offen ist, geht sie vor.
- **„Tür anlegen“** (Befehl `createDoor`, `ProjectChange::CreateDoor(NewDoor { host_ref, distance, anchor, hinge_side, swing_side, parameters })`, ein Undo-Schritt, Fehlertext „Die Tür wurde nicht angelegt“): Wand, Abstand des Ankerpunkts, Ankerpunkt, Quadrant und die **Werkzeug-Voreinstellung *Tür*** (`tool-presets.json` → `door`). Eine Datei `objects/<wand>/<door-NNN>.json` (Name „Tür“); Überschneidung blockiert, Herausragen warnt (wie beim Fenster).
- **Feldnamen** (in `parameters`, Gruppe in Klammern; Feldtabelle `component/door/fields.rs`):
  - `width`, `height` in `parameters.opening` (*Maße*, Standard 1,00 × 2,10 m), `installationGap`, `insetReference`, `insetOffset` (gemeinsam mit dem Fenster), `thresholdHeight` (Schwellenhöhe, *Höhe*, neu 0).
  - **Aufschlag** (*Aufschlag*): `hingeSide` (Bandseite: `left` = Kante zum Wandanfang, wie die linke Kante des Ankerpunkts; `right` = zum Wandende), `swingSide` (Aufschlagseite: Wandseite `left`/`right`, gesehen vom Wandanfang zum Ende); beide Standard `left`. Wechselt eine Tür in eine Wand in Gegenrichtung (#338), tauschen beide.
  - **Drehrichtung nach DIN** `handing` (`dinLeft` „DIN links“, `dinRight` „DIN rechts“, gesehen von der Aufschlagseite): **berechnet, nie gespeichert**, nur lesbar; DIN links, wo Bandseite und Aufschlagseite verschieden sind (von der linken Wandfläche aus liegt der Wandanfang rechts).
  - **Türblatt** (*Türblatt*): `leaf.thickness` (> 0, Standard 4 cm), `leaf.materialRef` (optional). **Zarge** (*Zarge*, Blockzarge): `doorFrame.width` (Ansichtsbreite, > 0, Standard 5 cm), `doorFrame.depth` (> 0, Standard 10 cm), `doorFrame.materialRef` (optional). Art der Tür, des Blatts und der Zarge (`doorKind`, `leaf.kind`, `doorFrame.kind`) kommen mit #336.
  - **Lichtes Maß** `clearWidth`, `clearHeight` (*Maße*, nur lesbar): Breite = Rohbaumaß − 2 × (Einbaufuge + Ansichtsbreite), Höhe = Rohbaumaß − (Einbaufuge + Ansichtsbreite) oben (die Tür hat unten keine Zarge).
  - Das **alte Format** (nur `opening` und `thresholdHeight`) bleibt gültig und liest die Standardwerte (Bandseite und Aufschlag links, DIN rechts).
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

## Offen

- **Beim Bauen festzulegen:** Feldnamen für `typeRef` mit den überschriebenen Werten (Aufschlag, Türblatt und Blockzarge seit #335, Öffnungswinkel und Bodenluft seit #336).

Quellen: ADR [0004](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0004-block-and-subblock-are-rule-defined-roles.md), [0020](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0020-subblock-placement-is-relative-to-host-block.md), [0022](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0022-host-edits-that-invalidate-subblocks-are-blocked.md), [0069](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0069-wall-hosted-openings-use-axis-distance-and-vertical-offset.md), [0070](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0070-wall-hosted-openings-use-center-distance.md), [0071](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0071-windows-and-doors-share-opening-core-parameters.md) · Beispiel: [`fixtures/valid-wall-hosted-opening`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-wall-hosted-opening/objects/wall-001/)
