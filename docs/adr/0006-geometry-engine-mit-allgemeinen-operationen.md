# `GeometryEngine` mit allgemeinen Operationen

`trait GeometryEngine` hat keine Methode pro Bauteil mehr, sondern allgemeine Operationen: Die Engine bekommt einen Körper als neutralen Baum (`Solid`) aus Extrusion, Vereinigung und Differenz und macht daraus ein `DisplayMesh`. Wie aus einer Wand (später auch aus Decke, Fenster, Tür, Dach) ein solcher Baum wird, steht in neutralem Code im Crate `geometry`. Gewählt, weil sonst jede Engine jedes Bauteil nachbauen müsste, auch wie aus Achse und Dicke ein Grundriss wird, und weil mit M3 Mehrschicht-, Bogen- und geneigte Wand dazukommen: Mit allgemeinen Operationen muss eine neue Engine (etwa für das Web) nur diese Operationen können, und die Bauteil-Logik wird einmal geschrieben und ohne OpenCascade getestet. Entscheidet die offene Frage aus [ADR 0003](0003-trait-und-umsetzung-in-getrennten-crates.md#consequences). Beschlossen am 20.10.2026 in der Spec von M3 ([#61](https://github.com/ghostcrawler24/Formwerk/issues/61)), gebaut im Ticket [#62](https://github.com/ghostcrawler24/Formwerk/issues/62).

## Trait

```rust
pub trait GeometryEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError>;
    fn geometry_version(&self) -> u32;
}
```

`geometry_version` kam mit den Modellkanten dazu ([#617](https://github.com/ghostcrawler24/Formwerk/issues/617)): eine Konstante der Engine (`OpenCascadeEngine::GEOMETRY_VERSION`), die mit jeder Änderung an Triangulierung oder Kanten steigt.

`wall_mesh(&WallBody)` entfällt. Der Baum `Solid` hat fünf Operationen:

- **`Extrude { profile, vector }`:** ein geschlossenes 2D-Profil (`Profile`) in einer waagerechten Ebene auf Höhe `z`, entlang eines Vektors extrudiert: senkrecht für normale Wände, schräg für geneigte. Das Profil beginnt bei `start`, jedes Segment (`Segment::Line { end }` oder `Segment::Arc { through, end }`) läuft vom Ende des vorigen zu seinem `end`, und das letzte endet wieder bei `start`. Es darf im oder gegen den Uhrzeigersinn laufen.
- **`Union` und `Difference`** zweier Körper: in M3 nur über die Vertragstests belegt, gebraucht ab M5 für Öffnungen.
- **`Trim { solid, plane, name }`, Schnitt mit einer Ebene:** behält den Teil des Körpers hinter der Ebene `Plane { point, normal }`, also auf der Seite, von der die Normale wegzeigt. Die Normale darf jede Länge außer 0 haben. Wo die Ebene den Körper schneidet, entsteht eine neue Fläche, die Schnittfläche; sie heißt `name` ([ADR 0007](0007-flaechen-tragen-namen.md)) und ihre Normale ist die der Ebene. Die übrigen Flächen behalten ihre Namen; eine Ebene, die den Körper verfehlt, behält ihn ganz (die Schnittfläche hat dann keine Gruppe). Grundlage für Kantenwinkel und Gefälle der Decke (Spec [#301](https://github.com/ghostcrawler24/Formwerk/issues/301)), schrägen Sturz und schräge Brüstung von Fenster und Tür (Spec [#302](https://github.com/ghostcrawler24/Formwerk/issues/302)), später Dach und 3D-Schnitt. `Plane::signed_distance` gibt den Abstand eines Punkts von der Ebene, positiv davor. Nachgetragen im Ticket [#312](https://github.com/ghostcrawler24/Formwerk/issues/312).
- **`Placed { solid, placement }`, ein Körper in eigenen Koordinaten:** `solid` wird in den Koordinaten von `Placement { origin, x_axis, y_axis }` gebaut und mit ihnen in das Projekt gesetzt: was dort bei x, y, z liegt, liegt bei `origin` plus x mal x-Achse, y mal y-Achse und z mal z-Achse (das Kreuzprodukt der beiden, also rechtshändig wie das Projekt). So wird ein Profil, das senkrecht in einer Wand steht, etwa der Bogen eines Fensters, zum waagerechten Profil einer Extrusion. Die Flächen behalten ihre Namen. Nachgetragen im Ticket [#439](https://github.com/ghostcrawler24/Formwerk/issues/439).

Exakte Geometrie für IFC und STEP kann später als zweite Methode auf demselben Baum dazukommen; sie ist damit nicht mehr an Typen von OpenCascade gebunden.

## Bögen bleiben exakt

Ein Bogen ist ein Segment aus drei Punkten (Anfang, ein Punkt auf dem Bogen, Ende), kein Vieleck. `OpenCascadeEngine` baut daraus einen echten Kreisbogen (`GC_MakeArcOfCircle`); die Feinheit legt erst die Triangulierung fest (1 mm Sehnenabstand, `LINEAR_DEFLECTION`). Für die Anzeige im Grundriss zerlegt `Profile::polyline` ein Profil mit derselben Regel in Sehnen, ohne Engine.

## Modellkanten am Anzeige-Mesh

Nachgetragen im Ticket [#617](https://github.com/ghostcrawler24/Formwerk/issues/617): `DisplayMesh.edges` hält die echten Kanten des Körpers als Liniensegmente in Projektkoordinaten, sechs Zahlen (x, y, z beider Enden) je Segment. Ausgenommen sind Kanten, an denen sich die beiden Flächen überall in weniger als 1° treffen (`contract::CREASE_ANGLE`): die Naht einer Vereinigung in einer Ebene, ein Bogen, der tangential in eine Gerade übergeht. `OpenCascadeEngine` liest sie aus der Topologie des Körpers, und zwar als die Punkte, in die die Triangulierung die Kante teilt; darum liegt jedes Ende auf dem Mesh, und ein Bogen hat dieselbe Sehnenabweichung (1 mm) wie die Dreiecke.

## Prüfungen vor OpenCascade

Wie in [ADR 0002](0002-opencascade-binding-und-build.md) bricht eine Ausnahme von OpenCascade den Prozess ab. Deshalb prüft `OpenCascadeEngine` jede Operation, bevor OpenCascade sie sieht; eine Vereinigung oder Differenz ist so gültig wie ihre beiden Körper. Eine Extrusion scheitert am ersten Mangel in dieser Reihenfolge, als `GeometryError::InvalidSolid` mit der ID des 3D Object und dem Mangel (`SolidDefect`):

| Mangel | Regel |
| --- | --- |
| `OutOfRange` | jede Koordinate des Profils, seine Höhe und jede Komponente des Vektors endlich und höchstens `MAX_EXTENT` = 1e6 m |
| `NotUpward` | z-Komponente des Vektors mindestens `MIN_DIMENSION` = 1e-6 m |
| `Degenerate` | mindestens ein Segment; jedes Segment mindestens `MIN_DIMENSION` lang; beim Bogen liegt der mittlere Punkt mindestens `MIN_DIMENSION` neben der Sehne und der Radius höchstens bei `MAX_EXTENT` |
| `NotClosed` | das letzte Segment endet genau bei `start` |
| `SelfIntersecting` | Segmente, die keine Ecke teilen, liegen mindestens `MIN_DIMENSION` auseinander; Segmente mit gemeinsamer Ecke treffen sich sonst nirgends und laufen an der Ecke nicht zurück (Winkel unter 1e-9 rad) |

Die Abstände rechnet die Prüfung für Linien und Bögen exakt (Schnittpunkte und kritische Punkte), ohne die Bögen zu zerlegen.

Ein Schnitt mit einer Ebene (`Trim`) scheitert zuerst an seinem Körper, dann an seiner Ebene in dieser Reihenfolge:

| Mangel | Regel |
| --- | --- |
| `OutOfRange` | jede Koordinate von `point` und jede Komponente von `normal` endlich und höchstens `MAX_EXTENT` |
| `ZeroNormal` | die Normale hat eine Länge (lässt sich normieren) |
| `TrimmedAway` | der Körper reicht mindestens `MIN_DIMENSION` hinter die Ebene, es bleibt also etwas von ihm |

Wie weit der Körper reicht, rechnet die Prüfung für Extrusionen exakt, mit dem äußersten Punkt jedes Bogens; eine Differenz zählt wie ihr erster Körper und ein geschachtelter Schnitt wie der Körper, den er schneidet. Dort ist die Prüfung großzügig: Bleibt doch nichts, meldet die Engine `GeometryError::Engine` („the solid is empty“), ohne dass OpenCascade abbricht. `OpenCascadeEngine` zieht vom Körper einen Quader ab, der mit einer Fläche auf der Ebene liegt und den Hüllquader des Körpers vor der Ebene ganz bedeckt; reicht der Körper weniger als `MIN_DIMENSION` vor die Ebene, baut sie ihn ohne Schnitt. Seam G (`geometry-occt/tests/display_mesh.rs`) belegt jede Prüfung mit ungültiger Eingabe.

Ein gesetzter Körper (`Placed`) scheitert zuerst an seiner Lage, dann an seinem Körper: `OutOfRange`, wenn eine Koordinate von `origin` oder eine Komponente der Achsen nicht endlich oder größer als `MAX_EXTENT` ist, `Skewed`, wenn die Achsen keine Einheitsvektoren sind oder nicht rechtwinklig zueinander stehen (auf 1e-9 genau).

Eine geneigte Achse (Endpunkte unterschiedlich hoch) hat bis zur geneigten Wand in M3 keinen Körper: `WallBody::solid` meldet `GeometryError::InclinedWallAxis`, wie der Kernel einen Validation Error. `GeometryError::InvalidWall` mit `WallDimension` entfällt; eine Wand ohne Dicke oder Länge ergibt jetzt `Degenerate`, eine ohne Höhe `NotUpward`.

## Neutraler Code in `geometry`

`WallBody::solid` macht aus einer geraden Wand ihren Grundriss auf Achshöhe (vier Ecken gegen den Uhrzeigersinn, Breite nach der Bezugsseite) und extrudiert ihn senkrecht um die Höhe; `WallBody::display_mesh(engine)` gibt ihn der Engine. Das ist das Verhalten von M2, nur an anderer Stelle. Mit M3 wächst dieser Code: Er baut aus den typisierten Wandparametern aller Wände eines Storeys zuerst die verschnittenen 2D-Schichtflächen (L und T nach Priorität) und daraus einen `Solid` je Schicht und den Grundriss-Schnitt (Spec [#61](https://github.com/ghostcrawler24/Formwerk/issues/61)).

## Considered Options

- **Eine Methode pro Bauteil** (`wall_mesh`, später `slab_mesh`, `window_mesh` …): bisher so. Jede Engine baut jedes Bauteil nach, und die Bauteil-Logik lässt sich nur mit einer Engine testen.
- **Profil als Vieleck:** einfacher für Engine und Prüfung. Dann wäre die Feinheit eines Bogens schon vor der Engine festgelegt, und exakte Geometrie für IFC und STEP bekäme nur Vielecke.
- **Bogen über Mittelpunkt und Winkel:** kann sich selbst widersprechen (Anfang und Ende nicht auf dem Kreis). Drei Punkte bestimmen den Bogen eindeutig, und OpenCascade nimmt sie direkt.
- **Prüfungen in `geometry`** für jede Engine: Die Grenzen `MIN_DIMENSION` und `MAX_EXTENT` sind die von OpenCascade; eine andere Engine kann andere haben. Die Prüfungen bleiben bei der Engine.

## Consequences

- **Neue Engine:** setzt `tessellate` für die fünf Operationen um und besteht die Vertragstests in `geometry::contract`: Extrusion senkrecht, schräg, mit Bögen und mit Profil im Uhrzeigersinn, eine Vereinigung, eine Differenz und zwei Schnitte mit einer Ebene (ein Quader unter einem Gefälle, das den Deckel schneidet, und einer mit abgeschnittener Ecke) und eine gesetzte Extrusion (ein Bogenprofil senkrecht in einer Wand), je mit Hüllquader, Volumen, Normalen, Indizes, ID und Modellkanten (jedes Ende auf einem Dreieck, Gesamtlänge wie am Körper); bei den Schnitten tragen die Eckpunkte der Schnittfläche die Normale der Ebene. Bei Bögen darf das Mesh Hüllquader und Volumen um `contract::CHORD_TOLERANCE` (1 mm Sehnenabstand) verfehlen. `geometry` erfüllt den Vertrag mit einer Test-Engine ohne OpenCascade (`tests/contract.rs`), die Booleans nur für die Fälle des Vertrags kann und Schnitte nur für Ebenen, die durch keine Ecke gehen und jede Fläche in einem Stück und ohne Loch lassen.
- **Neues Bauteil:** neuer neutraler Code in `geometry`, der einen `Solid` baut, in eigener Datei neben dem Körper der Wand (`wall_body.rs`, seit M3.6); keine Engine ändert sich, solange die Operationen reichen. Schnitte von Linien und Kreisen im Grundriss rechnet er mit der gemeinsamen 2D-Mathematik des Kernels (`project_kernel::plane`, eine Toleranz `plane::TOLERANCE`), wie der Kernel selbst.
- **Tests des Orchestrators:** `FakeEngine` bekommt einen `Solid` statt einer Wand und prüft, wo der Grundriss liegt (`last_built_footprint`).
- **Normalen:** `OpenCascadeEngine` gibt jedem Eckpunkt den flächengewichteten Mittelwert der Normalen seiner Dreiecke: exakt auf ebenen Flächen, glatt auf gekrümmten.

## Nachtrag M5.3 (29.12.2026): heutige Operationen, Schnittmenge, Objekt-Mesh

- **Heutige Operationen:** `Solid` hat weiter genau fünf: `Extrude`, `Union`, `Difference`, `Trim` und `Placed`. Die Bauteile nutzen alle: `Difference` schneidet Öffnungen, Wandtaschen, Aussparungen und Verschneidungen heraus, `Union` fügt die Stücke einer Schicht und die Teile von Fenster und Tür zusammen, `Trim` schneidet Gefälle, Kantenwinkel, schräge Laibungen und die Gehrung am Eckfenster, `Placed` stellt Profile senkrecht in die Wand. „In M3 nur über die Vertragstests belegt“ gilt für `Union` und `Difference` nicht mehr.
- **Schnittmenge `Intersection` (geplant, M11):** `Solid` kennt sie noch nicht. M11 baut sie für den Node *Boolean* ([ADR 0020](0020-grundsaetze-des-node-graphen.md)) als sechste allgemeine Operation nach denselben Regeln: ein Eintrag in `Solid`, die Prüfung vor OpenCascade, Namen der Flächen ([ADR 0007](0007-flaechen-tragen-namen.md#nachtrag-m53-29122026-flächennamen-je-art)) und ein Fall in `geometry::contract`.
- **Ausnahme Objekt-Mesh:** Ein Objekt (`genericObject`) ist ein importiertes Mesh. Es ist kein Körper aus Operationen, bekommt also keinen `Solid` und geht nicht durch die `GeometryEngine`. Heute zeigt die Szene es noch nicht; der Kernel leitet nur Hüllquader und Mengen aus seiner Skalierung ab. Jede andere Bauteilart baut ihren Körper aus `Solid`.
