# Die Decke ist ein Umriss mit Bulges

Eine Decke (`slab`) speichert ihre Form als **Umriss**: `placement.outline` ist ein geschlossener Ring von Punkten im Bezugssystem des Projekts, `[{ "point": [x, y], "bulge": b }, …]`. Der letzte Punkt schließt an den ersten an. Jeder Punkt trägt den **Bulge** des Abschnitts zum nächsten Punkt, den Tangens eines Viertels seines Zentriwinkels (0 = gerade), wie die Polylinie (siehe [2D-Annotationen](../../Documentation/zeichenwerkzeuge/2d-annotationen.md#werkzeuge)). Ein Kreis ist später ein Ring aus zwei Punkten mit Bulge 1. Optional kommt pro Punkt der Kantenwinkel des Abschnitts dazu (`edgeAngle`, #313). Die Höhe ist kein Teil des Umrisses: Die Oberkante liegt auf der Höhe des Base Storey plus `parameters.baseOffset` (bis die Bezugsseite kommt, #305), darunter die Schichten von oben nach unten.

Gespeichert wird nur der Umriss, nie der Körper. Den Körper rechnet `geometry` aus den typisierten Deckenparametern des Kernels (`derive_slab_parameters`, wie [ADR 0004](0004-typisierte-wandparameter-vom-kernel.md)): je Schicht ein Extrude des Umrisses ([ADR 0006](0006-geometry-engine-mit-allgemeinen-operationen.md)). Die Flächen tragen Namen ([ADR 0007](0007-flaechen-tragen-namen.md)): `top`, `bottom`, `edge-<n>` für den Abschnitt vom Punkt *n* zum nächsten (ab 1 gezählt, „Kante *n*“), `boundary-<n>` zwischen Schicht *n* und der nächsten. Die Methode des Werkzeugs (Polygon, Rechteck, gedrehtes Rechteck) wird nicht gespeichert.

**Prüfung** (Validation Error, im Modul *Decke* des Kernels, [ADR 0010](0010-modul-pro-bauteilart.md)): ein Umriss, der keine Liste von Punkten mit `point` und `bulge` ist; weniger als drei Punkte; keine Fläche (alle Punkte auf einer Linie); ein Umriss, der sich selbst schneidet oder berührt (auch ein Punkt doppelt hintereinander). Die 2D-Rechnung dafür liegt in neutralem Code (`crates/project-kernel/src/polygon.rs`), die UI rechnet für Mock und Vorschau nach denselben Regeln (`app/src/plan/Polygon.ts`); die Paritäts-Seam hält beide gleich. Ein solcher Umriss wird nicht angelegt, die Meldung nennt den Grund.

**Altes Format:** Das Rechteck aus `parameters.size` [Breite, Tiefe] des Prototyps gilt beim Lesen weiter als Umriss ab dem Ursprung, ohne `size` 1 × 1 m. Eine Decke mit `size` und Umriss ist ein Validation Error. Anlegen schreibt nur den Umriss. Gebaut im Ticket [#303](https://github.com/ghostcrawler24/Formwerk/issues/303) aus der Spec [#301](https://github.com/ghostcrawler24/Formwerk/issues/301); ersetzt die ADRs [0073](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0073-mvp-slabs-store-profile-and-thickness-not-explicit-solids.md), [0074](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0074-mvp-slabs-use-one-outer-profile-without-holes.md) und [0080](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0080-mvp-slabs-use-explicit-vertical-reference-side.md) des alten Repos.

## Considered Options

- **Rechteck aus `size` behalten** und Polygone als eigene Bauteilart: Jede Decke eines echten Grundrisses wäre ein Sonderfall, und Aussparungen hätten keine gemeinsame Form.
- **Bögen als eigene Abschnitte** (`{ "arc": { "through": … } }`) statt Bulge: genauer lesbar, aber zwei Arten von Einträgen im Ring, und jede Rechnung müsste beide kennen. Der Bulge hält den Ring einheitlich, ein gerader Abschnitt ist einfach 0.
- **Den Körper speichern** (Mesh oder BREP): verletzt den Grundsatz, dass nur Eingaben gespeichert werden, und macht jeden Diff unlesbar.

## Consequences

- Bögen im Umriss (#304) brauchen keine neue Datei-Form, nur Bulges ungleich 0; bis dahin ist ein Bulge ungleich 0 ein Validation Error („arcs in the outline come later“).
- Aussparungen (#307) stehen im selben Format in `placement.cutouts` und ergänzen diese ADR um ihren Teil; Kantenwinkel und Gefälle (#313, #314) ebenso.
- Jeder Befehl, der den Umriss ändert (Verschieben, Drehen, Spiegeln mit umgedrehten Bulges, Punkt einfügen …), schreibt nur die Datei der Decke.
- Die Szene eines Storeys zeigt Decken neben den Wänden (`StoreyScene.slabs`, die Meshes in `meshes`, die Kontur in `outlines` und `lines`); der Adapter liegt neben dem der Wand (`scene/slab.rs`).
