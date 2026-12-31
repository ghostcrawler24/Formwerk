# Flächen tragen Namen durch die Geometry Engine

Die allgemeine Operation *Extrusion* bekommt einen **Namen je Kante des Profils und je Deckel**, *Union* und *Difference* behalten die Namen der Flächen, aus denen ihr Ergebnis besteht, und das `DisplayMesh` **gruppiert seine Dreiecke nach diesen Namen**. Die Namen sind neutrale Texte; die Engine kennt keine Wand. `geometry` vergibt sie für die Schichten einer Wand nach ihren Seiten (Element Sides, [GLOSSARY.md](../../GLOSSARY.md)). Gewählt, weil die Leitplanke „Flächen werden über ihre Bedeutung angesprochen, nie über ein Mesh“ ([Archicad-Kernfunktionen](../../Documentation/archicad-funktionen.md#text-basiertes-speichern)) Oberfläche pro Seite, Oberflächen-Maler und Push/Pull an benannte Seiten bindet und nur der Code, der einen Körper baut, weiß, welche Fläche welche Seite ist: Im fertigen Mesh sind es nur noch Dreiecke. `GeometryEngine` bleibt bei allgemeinen Operationen ([ADR 0006](0006-geometry-engine-mit-allgemeinen-operationen.md)). Bestätigt am 22.10.2026 in der Spec von M3.4 ([#167](https://github.com/ghostcrawler24/Formwerk/issues/167)), gebaut im Ticket [#169](https://github.com/ghostcrawler24/Formwerk/issues/169) als Grundlage für *Oberfläche pro Seite* ([#187](https://github.com/ghostcrawler24/Formwerk/issues/187)) und später Oberflächen-Maler und Push/Pull (M18).

## Vertrag

- **Extrusion:** `Solid::Extrude { profile, vector, names }` mit `FaceNames { edges, bottom, top }`: ein Name je Segment des Profils in dessen Reihenfolge, auch wenn das Profil im Uhrzeigersinn läuft; `bottom` für das Profil selbst, `top` für das um den Vektor verschobene Profil.
- **Union und Difference:** Jede Fläche des Ergebnisses trägt den Namen der Fläche eines Operanden, auf der sie liegt. Wo der zweite Körper einer Differenz in den ersten schneidet (z. B. die Laibung einer Öffnung), tragen die Flächen die Namen des zweiten.
- **Schnitt mit einer Ebene** (`Solid::Trim { solid, plane, name }`, seit [#312](https://github.com/ghostcrawler24/Formwerk/issues/312), [ADR 0006](0006-geometry-engine-mit-allgemeinen-operationen.md#trait)): Die Schnittfläche heißt `name`, die übrigen Flächen behalten ihre Namen. In `Solid::face_names` steht `name` nach den Namen des geschnittenen Körpers. Ein Name darf der einer Fläche des Körpers sein (z. B. `edge-<n>` für die schräge Kante einer Decke); dann ist es eine Gruppe.
- **Gruppen:** `DisplayMesh.groups` ist eine Liste von `FaceGroup { name, start, count }`, wie die Gruppen einer three.js-`BufferGeometry` ein Bereich von `indices` je Name. Die Bereiche folgen lückenlos aufeinander und halten jedes Dreieck genau einmal, in der Reihenfolge von `Solid::face_names` (jede Extrusion in der Reihenfolge des Baums mit ihren Kanten, `bottom`, `top`; jeder Name einmal). Gleiche Namen mehrerer Extrusionen ergeben eine Gruppe; ein Name, dessen Flächen eine Differenz ganz wegschneidet, hat keine.
- **Vertragstests** in `geometry::contract`: Jeder Körper des Vertrags ergibt genau seine Gruppen in dieser Reihenfolge, jede mit der Fläche und dem Schwerpunkt der Flächen ihres Namens. Die Vereinigung zweier Quader mit gemeinsamen Namen für Boden und Deckel ergibt je eine Gruppe, die Differenz mit Hohlraum die Gruppen des abgezogenen Quaders. Die Test-Engine in `geometry` (`tests/support`) und `OpenCascadeEngine` (Seam G) bestehen sie; Engines mit fehlenden, zusammengelegten oder vertauschten Gruppen fallen durch.
- **Prüfung vor OpenCascade:** `SolidDefect::Unnamed`, wenn eine Extrusion nicht genau einen Namen je Segment hat; als letzte Prüfung nach denen aus ADR 0006.

## Namen der Wand

`WallBody::layer_solids` benennt die Flächen jeder Schicht nach den Seiten der Wand:

| Name | Fläche |
| --- | --- |
| `left` | linke Fläche der ersten Schicht |
| `right` | rechte Fläche der letzten Schicht |
| `boundary-<n>` | Grenze zwischen Schicht `n` und `n + 1`, gezählt ab 1 von der linken Fläche wie `referenceLayerBoundary`; in beiden Schichten derselbe Name |
| `start`, `end` | Anfang und Ende der Wand, auch dort, wo sie an einer L-Ecke oder einem T verschnitten sind |
| `notch` | die Seiten einer Aussparung, wo eine stoßende Wand am T eine Schicht durchdringt |
| `bottom`, `top` | unten und oben, an jeder Schicht |

Die Stücke einer ausgesparten Schicht tragen dieselben Namen; das Mesh der Schicht hat also eine Gruppe `left` über alle Stücke. `left`, `right`, `start`, `end`, `top` und `bottom` sind die Seiten, die `sideSurfaces` überschreibt (#187); `boundary-<n>` und `notch` liegen innen und behalten die Oberfläche des Baustoffs.

## Namen der Decke

`SlabBody::layer_solids` benennt die Flächen jeder Schicht einer Decke nach ihrem Umriss ([ADR 0013](0013-decke-als-umriss-mit-bulges.md)):

| Name | Fläche |
| --- | --- |
| `top`, `bottom` | Oberseite der obersten, Unterseite der untersten Schicht, auch geneigt im Gefälle |
| `edge-<n>` | Kante *n* des Umrisses, vom Punkt *n* zum nächsten, ab 1 gezählt; auch geneigt mit Kantenwinkel und auf jedem Teil einer Gefällefläche |
| `cutout-<k>-edge-<n>` | Kante *n* der Aussparung *k*, beide ab 1 gezählt |
| `boundary-<n>` | Grenze zwischen Schicht `n` und `n + 1`, gezählt ab 1 von oben; in beiden Schichten derselbe Name |
| `slope-divider` | die Seiten eines Teils an einer Teilungslinie (#315); sie liegen im Inneren der Vereinigung der Teile |
| `notch` | die Schnittflächen, wo eine Wand die Decke trifft und eine Schicht kürzt (#316), in Wand wie Decke |

`top`, `bottom`, `edge-<n>` und `cutout-<k>-edge-<n>` liegen außen; `boundary-<n>`, `slope-divider` und `notch` liegen innen bzw. am Verschnitt und behalten die Oberfläche des Baustoffs.

## Zuordnung in `OpenCascadeEngine`

opencascade-rs liefert für Extrusion und Boolesche Operationen keine History der Flächen, und sein Mesh ist eine flache Liste von Dreiecken. Jede Fläche des gebauten Körpers liegt aber auf einer Fläche einer seiner Extrusionen (eine Boolesche Operation zerschneidet Flächen, erzeugt aber keine eigenen), und die Triangulierung legt die Ecken jedes Dreiecks auf die Fläche, die es bedeckt. Die Engine gibt deshalb jedem Dreieck den Namen der Extrusionsfläche, auf der seine drei Ecken liegen (`geometry-occt/src/names.rs`): unter den Flächen, deren Normale entlang der Normale des Dreiecks läuft (bis 60°), die mit dem kleinsten Abstand der am weitesten entfernten Ecke, gemessen in der Ebene des Profils vom Segment bzw. von der Fläche des Profils und entlang des Vektors von den Enden der Fläche. Die Normale trennt Boden und Deckel von der Seite eines Bogens, die ihre Ecken ebenfalls berühren. Die Ebene eines Schnitts zählt als Fläche ohne Grenzen mit der Normale der Ebene. Fallen Flächen zusammen, gewinnt die erste: die Flächen der Extrusionen in der Reihenfolge des Baums, danach die Ebenen der Schnitte. Die Zuordnung ist eine Sache der Engine; der Vertrag hängt nicht an ihr.

## Considered Options

- **Zuordnung nach dem Meshen außerhalb der Engine:** Die Engine bleibt ohne Namen, und `geometry` (oder die *3D*-View) ordnet die Dreiecke des fertigen Meshes nach Lage und Normale den Seiten der Wand zu. Das spart die Erweiterung des Vertrags. Aber jedes Bauteil braucht dann eine zweite Beschreibung seiner Form; schon Bogen, Neigung, Gehrung und Aussparung machen eine Regel wie „Normale zeigt nach links“ falsch, Öffnungen (M5) und Push/Pull (M18) erst recht. Und für eine zweite Engine wäre nichts über die Seiten geprüft. Mit Namen im Vertrag benennt der Code, der den Körper baut, seine Flächen, und jede Engine belegt in den Vertragstests, dass sie die Namen durchreicht.
- **History von OpenCascade über neue FFI** (`BRepPrimAPI_MakePrism::Generated`, `FirstShape`, `LastShape`, `BRepAlgoAPI_Fuse/Cut::Modified`, `IsDeleted`, `TopoDS_Shape::IsSame` und die Triangulierung je Fläche): Die Abstammung jeder Fläche wäre exakt, ohne Abstände. Dafür braucht es rund zehn neue Funktionen in der cxx-Bridge von `opencascade-sys` und einen Umbau von Bauen und Meshen auf rohe FFI, weil die Typen von opencascade-rs ihre `TopoDS_Shape` nicht herausgeben: ein deutlich größerer Patch an den vendorten Crates, den jedes Update von opencascade-rs mitziehen muss ([third_party/README.md](../../third_party/README.md)), dazu neue Aufrufe, deren C++-Ausnahmen den Prozess beenden ([ADR 0002](0002-opencascade-binding-und-build.md)). Die geometrische Zuordnung ist reines Rust, lässt `third_party` unverändert und ist über denselben Vertrag geprüft. Wird sie zu ungenau oder zu teuer, kann die History sie ersetzen, ohne dass sich der Vertrag ändert.
- **Ein Name je Dreieck statt Gruppen:** einfacher zu füllen. Die *3D*-View braucht für Materialien je Seite aber zusammenhängende Bereiche (`BufferGeometry.groups`) und müsste umsortieren.
- **Namen an `Segment` oder im `Profile`:** `Segment` wäre nicht mehr `Copy`, und das Profil dient auch dem Grundriss-Schnitt, der keine Flächen hat. Die Namen gehören zur Operation, die die Flächen erzeugt.

## Consequences

- **Neue Engine:** besteht zusätzlich die Vertragstests der Gruppen. Ein Körper ohne Namen lässt sich nicht mehr beschreiben (`Solid::Extrude` verlangt `names`).
- **Neues Bauteil** (Decke, Dach): sein neutraler Code vergibt die Namen seiner Seiten (`top`, `bottom`, Kante *n* des Umrisses).
- **Szene und *3D*-View** nutzen die Gruppen noch nicht; `SceneMesh` und `FakeEngine` des Orchestrators bleiben ohne Gruppen, bis #187 die Oberfläche je Gruppe festlegt (`sideSurfaces` der Seite, sonst die des Baustoffs) und die *3D*-View sie als `BufferGeometry.groups` übernimmt. Seit [#187](https://github.com/ghostcrawler24/Formwerk/issues/187) so gebaut: `SceneMesh.groups` (`SceneFaceGroup { name, start, count, surfaceId }`), die *3D*-View mit einem Material je Gruppe, und `FakeEngine` gibt jedem Namen ein Dreieck. Seit [#623](https://github.com/ghostcrawler24/Formwerk/issues/623) stehen die Gruppen bei der Geometrie (`MeshGeometry.groups`), nicht mehr am `SceneMesh`.
- **Cache-Key** und typisierte Wandparameter ([ADR 0004](0004-typisierte-wandparameter-vom-kernel.md)) bleiben, wie sie sind: Die Namen folgen aus der Form der Wand.
- **Kosten:** Die Zuordnung vergleicht jedes Dreieck mit jeder Fläche der Extrusionen; sie zählt im Messbefehl (`examples/measure.rs`) zum Schritt *conversion*.

## Nachtrag M5.3 (29.12.2026): Flächennamen je Art

Alle Namen, die `geometry` heute vergibt. Ein neues Bauteil trägt seine hier ein ([Rezept](../agents/neues-werkzeug.md)).

| Art | Namen | Vergeben in |
| --- | --- | --- |
| Wand | `left`, `right`, `start`, `end`, `bottom`, `top`, `boundary-<n>`, `notch` | `wall_body.rs`, `slab_joint.rs` |
| Wand, an einer Öffnung | `reveal-left`, `reveal-right` (von außen gesehen), `reveal-top`, `reveal-bottom`; `wrap` für den Streifen einer umgeschlagenen Schicht; `pocket` für die Wandtasche einer Schiebetür | `wall_opening.rs`, `wall_pocket.rs` |
| Decke | `top`, `bottom`, `edge-<n>`, `cutout-<k>-edge-<n>`, `boundary-<n>`, `slope-divider`, `notch` | `slab_body.rs`, `slab_joint.rs` |
| Fenster | `frame` (Rahmen, auch der Eckpfosten), `mullion`, `transom`, `sash`, `glass`, `sill-interior`, `sill-exterior` | `window_body.rs` |
| Tür | `door-frame` (Zarge), `leaf` (Türblatt), `leaf-glass`, `handle` | `door_body.rs`, `door_body/sliding.rs` |
| Treppe | `tread`, `riser`, `landing-top`, `landing-bottom`, `landing-edge`, `soffit` (Unterseite der Laufplatte), `waist` (ihre Seiten und Enden), `stringer-left`, `stringer-right` (die Wangen, aufwärts gesehen), `handrail`, `column` (die Säule der Spindeltreppe) | `stair_body.rs`, `stair_handrail.rs` |
| Freiform, Objekt | keine, sie haben noch keinen Körper | – |
| Gefördertes Detail (`part`) | keine eigenen: die Gruppen seines Details im Mesh von Fenster oder Tür, z. B. `frame`, `mullion`, `transom`, `sash` beim Rahmen ([Seite](../../Documentation/zeichenwerkzeuge/detail.md#flächennamen)) | wie Fenster und Tür |

- **Zwei Arten von Namen:** Wand und Decke benennen jede Seite für sich, weil eine Seite eine eigene Oberfläche haben kann. Fenster und Tür benennen das **Teil**; alle seine Flächen heißen gleich, weil es genau einen Baustoff hat ([Fenster und Tür](../../Documentation/zeichenwerkzeuge/fenster-tuer.md#flächennamen)). Die Treppe benennt ihre Teile und trennt, was man einzeln anspricht: Steigung, Ober- und Unterseite ([Treppe](../../Documentation/zeichenwerkzeuge/treppe.md#flächennamen)).
- **Schnittmenge `Intersection` (geplant, M11):** Für sie gilt die Regel von Union und Difference: Jede Fläche des Ergebnisses behält den Namen der Fläche eines Operanden, auf der sie liegt. Fallen Flächen beider Körper zusammen, gewinnt die erste in der Reihenfolge des Baums.
