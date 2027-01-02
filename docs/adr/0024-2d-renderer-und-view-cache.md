# 2D-Renderer und View-Cache für Grundriss, Schnitt, Ansicht und Layout

Alle 2D-Ansichten zeichnet **ein Renderer mit einem WebGL-Kontext**. Er hält je Geschoss einen Puffer pro Rolle und rechnet Linienbreite, Striche und Schraffuren im Shader. **Geometrie und Darstellung sind getrennt**, im Schlüssel, im Cache und auf der Grafikkarte: Ein anderes Stiftset, ein anderer Filter, Maßstab oder Zoom baut keine Geometrie. Schnitt und Ansicht zeigen sofort eine Vorschau über den Tiefenpuffer; die exakte Verdeckung kommt aus dem Hintergrund. Ein Layout zeigt dieselben Puffer und rechnet nichts. Die Grundlinie ist am 26.11.2026 beschlossen ([Performance › 11, 2D-Block](../../Documentation/software-architektur/performance.md#2d-block)), Titel und Umfang im Spec von M29 ([#575](https://github.com/ghostcrawler24/Formwerk/issues/575)); die Einzelheiten legt dieser ADR fest ([#659](https://github.com/ghostcrawler24/Formwerk/issues/659), 30.12.2026).

## Kontext

Der Grundriss zeichnet heute je Fläche, Schraffur und Linie ein eigenes Mesh. Seit M27 baut er nur Bauteile mit neuem [Plan Key](0004-typisierte-wandparameter-vom-kernel.md#plan-key-und-gemerkter-grundriss) neu, aber der Plan Key mischt Form und Aussehen, und jeder Viewport hat einen eigenen `WebGLRenderer`. Ein Geschosswechsel baut deshalb Renderer und Zeichnung neu. Puffer lassen sich zwischen WebGL-Kontexten nicht teilen: Ein Puffer eines anderen Kontexts ist ein Fehler ([WebGL 1.0, `bindBuffer`](https://registry.khronos.org/webgl/specs/latest/1.0/)). Schnitt, Ansicht (M25) und Layout (M14) würden all das erben.

Stellen, die gegen die Spezifikation oder den Quelltext von three.js 0.186.1 geprüft sind, tragen **[belegt]**. Was offen ist, steht unter [Annahmen](#annahmen-die-die-tickets-prüfen).

## Ein Kontext für alle 2D-Ansichten

- **Ein Renderer auf einem unsichtbaren Canvas.** Jede Ansicht hat nur ein gewöhnliches Canvas mit 2D-Kontext. Im Frame zeichnet der Renderer jede geänderte, sichtbare Ansicht nacheinander in eine Ecke seines Canvas (Viewport und Scissor) und kopiert sie sofort mit `drawImage` in das Canvas der Ansicht. Zeichnen und Kopieren stehen im selben `requestAnimationFrame`, denn nach der Anzeige ist der Zeichenpuffer leer (`preserveDrawingBuffer` bleibt aus) **[belegt]**. Das gemeinsame Canvas ist so groß wie die größte sichtbare Ansicht und wächst nur.
- **React und Tabs.** Der Renderer gehört keiner Komponente, sondern einem Modul in `app/src/viewport`; er entsteht mit der ersten 2D-Ansicht und endet mit der letzten offenen View. Eine Ansicht meldet sich mit Canvas, Kamera und Darstellung an und ab. Die Puffer gehören der **offenen View**, nicht der gemounteten Komponente: Ein Tab-Wechsel hängt die Komponente aus und behält die Puffer, das Schließen der View gibt frei, was keine andere braucht. Geteilte Ansichten sind einfach mehrere angemeldete.
- **Ohne Renderer** (`renderer: "none"`, jsdom) bauen Puffer und Reihenfolge wie sonst, nur das Zeichnen entfällt.
- **Kontextverlust.** three.js ruft im Ereignis `preventDefault` auf, sonst käme der Kontext nie zurück, und legt danach seinen GL-Zustand neu an; die Puffer lädt es beim nächsten Zeichnen aus den Arrays im Speicher **[belegt]**. Darum bleiben diese Arrays nach dem Hochladen erhalten. Die Ansichten behalten ihr letztes Bild und zeichnen nach der Rückkehr alle neu. Bedienung und Treffer laufen ohne GPU weiter. Kommt der Kontext nicht zurück, sagt die Ansicht das und bietet an, den Renderer neu anzulegen.
- **Die 3D-View behält ihren eigenen Kontext.** Zwei Kontexte liegen weit unter jeder Grenze der Browser. Chromium verwirft den ältesten, wenn es zu viele werden **[belegt]**.

## Puffer

**Rollen, von unten nach oben:** *Hintergrund* (Fläche im Hintergrundstift), *Vordergrund* (Vollfläche oder Schraffur), *Pick* (Umrissfläche), *Linie*. Sie folgen den heutigen Stufen 0, 0,25, 0,5 und 0,75. Vollfläche und Schraffur teilen sich einen Puffer, weil sie heute in einer Stufe nach ihrem Platz gemischt liegen. Je Rolle und Geschoss gibt es einen Puffer und einen Draw Call. *Pick* wird nicht mehr unsichtbar gezeichnet, nur noch im Overlay.

**Zwei Teile, getrennt gehalten:**

| Teil | Inhalt | Gehört zu |
|---|---|---|
| Geometrie | Position (x, y und Tiefe, im Grundriss 0), Richtung und Seite, Lauflänge, Koordinaten der Schraffur | Geschoss; geteilt von allen Ansichten ab M14 |
| Darstellung | je Vertex Farbe, Deckkraft, Stiftbreite, Zeile von Linientyp oder Muster; dazu der **Index** | Geschoss × Darstellung (Stiftset, Filter, Overrides, Vergleich) |

Zwei Ansichten mit gleicher Darstellung teilen beide Teile, aber erst mit den Layouts (M14): In M29 hat jede offene View eines Geschosses noch eigene Puffer. Zoom, Maßstab und *Dünne Linien* sind Uniforms je Ansicht, die Tabellen der Muster und Linientypen kleine Texturen.

- **Bereiche.** Jedes Bauteil hat je Rolle einen zusammenhängenden Vertex-Bereich unter seinem Geometrie-Schlüssel. Eine Änderung schreibt nur ihn (`updateRanges` lädt genau diese Abschnitte **[belegt]**). Sind zwei Fassungen eines Bauteils in Gebrauch, z. B. eine Wand mit und ohne geschlossenes Loch, hat jede ihren Bereich.
- **Reihenfolge.** Innerhalb einer Rolle gilt die Reihenfolge der Szene. Sie steht **nur im Index**: Er nennt die Dreiecke in Szenen-Reihenfolge, wo immer ihre Vertices liegen. Eine gewachsene Wand rückt also nicht nach vorn. Ein ausgeblendetes Bauteil fehlt im Index, seine Vertices bleiben; Zurückschalten schreibt nur den Index.
- **Lücken und Wachstum.** Passt ein Bauteil nicht mehr in seinen Bereich, kommt es in die erste passende Lücke, sonst ans Ende. Lücken zeichnet niemand, weil kein Index auf sie zeigt. Reicht der Platz nicht, entsteht ein Puffer mit der anderthalbfachen Größe; three.js kann einen Puffer nicht vergrößern und wirft sonst einen Fehler **[belegt]**. Ist mehr als ein Drittel Lücke, wird beim nächsten Neuanlegen oder im Leerlauf verdichtet. Beide Zahlen sind Startwerte.
- **Freigeben.** `dispose()` einer `BufferGeometry` löscht alle ihre Puffer, auch geteilte, und eine andere Geometrie zeichnet danach mit ihrem alten Vertex Array weiter **[belegt]**. Wer eine Darstellung freigibt, nimmt darum zuerst die geteilten Attribute heraus. Wächst die Geometrie, werden alle Darstellungen darauf neu verbunden.
- **Overlay.** Auswahl und Hover sind ein eigener Index auf dieselben Vertices von *Pick* und *Linie*, mit der Farbe als Uniform, gezeichnet über allen Rollen. Der Index der Zeichnung ändert sich dabei nicht.
- **Draw Calls.** Die Grenze von rund zehn je Geschoss zählt die Rollen und das Overlay. Raster, Vorschau und Marken zählen nicht mit; Unterlage und jede Überlagerung haben je eine feste Zahl.

## Shader

Ein eigenes `RawShaderMaterial`, eine Instanz je Ansicht (roh, weil `#extension` vor allen Zeilen stehen muss, die three.js sonst davorsetzt); gleiche Quelltexte teilen das Programm. Alles bleibt transparent, ohne Tiefentest im Grundriss. Farben gehen als sRGB mit 8 Bit hinein und unverändert hinaus.

**Linie.** Ein Stück sind vier Vertices. Der Vertex-Shader schiebt sie um die halbe Breite nach außen: Stift-mm × Maßstab, mindestens 1 px (CSS-Pixel wie heute), bei *Dünne Linien* genau 1 px. Was neben der Szene liegt (Unterlage, Vergleich, Marken …), ist einen Gerätepixel breit, wie die Linien von WebGL vorher. Beide Enden werden wie in `strokeOf` um die halbe Breite verlängert. Es gibt also **keine Gehrung**: Ecken schließen sich durch die überstehenden Enden, wie heute. Die Kanten glättet weiter MSAA. Linien sind deckend, Überlagerungen darum unsichtbar.

**Striche.** Jedes Stück trägt die Lauflänge seiner beiden Enden über die ganze Polylinie, gerechnet in f64. Der Fragment-Shader sucht den Strich im Muster. Heute ist auch jeder Strich an beiden Enden um die halbe Breite länger. Der Shader bildet das nach: Er schneidet die Striche erst auf das Stück zu und verlängert sie dann. Sonst ragte ein Strich, der erst hinter der Ecke beginnt, in das Stück davor.

**Schraffur.** Gezeichnet wird die Fläche, jeder Vertex trägt seine Koordinate im Muster (auch bei schiefen Achsen linear). Je Linienschar rechnet der Fragment-Shader den Abstand zur nächsten Linie, geteilt durch die Ableitung, also in Pixeln.

- **Immer echt (#182).** Kein Ausblenden, keine Ersatzfläche, keine Schwelle. Auch unter einem Pixel Abstand rechnet dieselbe Formel, wie viel des Pixels die Linien wirklich bedecken.
- **Kantenglättung.** MSAA glättet die Kanten von Dreiecken. Ein Muster rechnet der Fragment-Shader im Normalfall einmal je Pixel, es bliebe hart. Darum bestimmt er die Deckung selbst: das Integral der Streifen über die Breite des Pixels, nicht nur ein weicher Rand an der nächsten Linie.
- **Deckkraft und Selbstüberlagerung.** Heute mischt sich eine Schraffur mit Deckkraft α an jeder Kreuzung doppelt, und Linien, die breiter sind als ihr Abstand, liegen mehrfach übereinander. Das bleibt so. Bei Breite *b* und Abstand *a* liegen überall *n* = ⌊*b*/*a*⌋ Linien, dazu ein Streifen der Restbreite *b* − *n·a* mit einer weiteren (bei geradem *n* auf der Linie, bei ungeradem dazwischen). Mit seiner Deckung *d* gilt je Schar 1 − (1 − α)ⁿ · (1 − α·*d*), mehrere Scharen multiplizieren ihre Durchlässigkeit.
- **Rand.** Die Schraffur endet an der Fläche. Heute ragt sie um die halbe Stiftbreite darüber hinaus, meist unter der Umrisslinie. Das ist die einzige gewollte Abweichung.

**Maß für „gleich“** ist der Bildvergleich des Specs: je Bild höchstens 0,5 % der Pixel mit mehr als 8/255 Unterschied. Hält die Schraffur ihn nicht ein, sind zwei Auswege vorgesehen, in dieser Reihenfolge: die Deckung an den Abtastpunkten von MSAA rechnen (`OES_sample_variables`, falls vorhanden), oder die Segmente aus [#625](https://github.com/ghostcrawler24/Formwerk/issues/625) als Stücke durch den Linien-Shader zeichnen. Auch dann kostet der Zoom keine Geometrie. Die Grenze wird nicht gelockert. **Gebaut ist der erste Ausweg** (#661): Der Shader setzt `gl_SampleMask` und zeichnet so nur die gedeckten Abtastpunkte, bei Strichen ebenso. Ohne die Erweiterung oder ohne MSAA mit vier Punkten wird der Anteil zur Deckkraft. Er hält die Grenze im Fenster ein ([Zahlen](../../Documentation/software-architektur/performance.md#74-schraffuren)).

## Genauigkeit

Die Grafikkarte rechnet in float32. Bei 250 m Abstand vom Nullpunkt liegen zwei Zahlen 0,015 mm auseinander, bei 1 km 0,06 mm, bei Landeskoordinaten um 5 000 km 0,5 m. Der größte Zoom zeigt 20 000 px je Meter.

- **Ursprung je Geschoss.** Alle Puffer eines Geschosses haben einen gemeinsamen Ursprung in f64: die Mitte der Zeichnung, auf ganze Meter gerundet. Im Puffer steht der Abstand dazu. Den Ursprung trägt die Matrix des Objekts; three.js verrechnet sie mit der Kamera in f64 und lädt erst das Ergebnis als float32 **[belegt]**. Der Shader nutzt darum nur `modelViewMatrix`, nie `modelMatrix` und `viewMatrix` einzeln. Liegt die Mitte einer neuen Szene über 250 m vom Ursprung entfernt, rückt er mit diesem Wechsel nach, und alle Puffer werden neu geschrieben, auch die neben der Szene. Verdichten allein ändert ihn nicht.
- **Vom Backend.** Dreiecke in float32 sind nur relativ zu einem Anker des Bauteils genau genug (sein erster Umrisspunkt, f64 im Kopf des Binärformats). Das Frontend rechnet Anker minus Ursprung in f64.
- **Schraffur.** *Am Element* zählt die Musterkoordinate ab dem Ursprung des Elements, sie bleibt klein. *Global* zählt sie ab dem Ursprung des Geschosses; der Rest zum Projektursprung steht als Phase je Schar in der Tabelle der Muster, in f64 gerechnet und je Maßstab neu.

## Schlüssel und Caches

Das Backend merkt sich drei Dinge getrennt:

1. **Plan-Geometrie-Schlüssel** je Bauteil: Hash aus ID, Ringen der Schnittflächen und Umrisse, Linien mit ihrer Art und Ausrichtung der Schraffur. Er ist wie der Plan Key ein Hash des Inhalts. Unter ihm liegen die Dreiecke, im Binärformat von M27 mit der Schicht-Art „Plan“, und die Bereiche im Puffer. Stiftnummer, Muster, Linientyp, Farbe und Sichtbarkeit stehen nicht darin.
2. **Darstellung:** Tabellen (Stifte, Muster, Linientypen) und je Stück der Verweis darauf, dazu Farben und Sichtbarkeit. Nur sie reist bei einem Wechsel ([So gebaut](#der-wechsel-der-darstellung-so-gebaut)).
3. **Ob neu gerechnet wird,** entscheiden wie bisher Cache Key, Schnittebene und gestellte Fragen, neu auch die Optionen, die Stücke ändern (nur Kern, vereinfacht, geschlossene Öffnungen). So verdrängen sich zwei Darstellungen eines Geschosses nicht.

### Der Wechsel der Darstellung, so gebaut

Seit [#666](https://github.com/ghostcrawler24/Formwerk/issues/666) antworten `change_saved_view`, `reset_saved_view` und `choose_renovation_filter` nicht mit dem ganzen Zustand, sondern mit einem `DisplayChange`: je anders gezeichneter Szene die Tabellen, die Farben und was sie zeigt, dazu 3D, wenn es sich ändert.

- **Drei Schlüssel je Bauteil in `planKeys`:** `geometryKey` nennt die Form (Dreiecke, Bereiche im Puffer), `piecesKey` die Stücke mit ihren Verweisen auf die Tabellen, `planKey` die ganze Zeichnung. Dieser Absatz hatte vorgesehen, dass der Plan Key mit #666 entfällt. Er bleibt, denn Vergleich und Tests fragen weiter „sieht es gleich aus?“, und das beantworten die beiden anderen nicht.
- **Daten nur, wo sie fehlen.** Der Orchestrator zählt mit, was die Oberfläche seit dem letzten ganzen Zustand hat (`KnownComponents`), und schickt Stücke und Angaben eines Bauteils nur beim ersten Mal. Ein Filter hin und zurück schickt also beim zweiten Mal keine Stücke mehr, nur Schlüssel; eine Wand mit geschlossenem Loch ist ein anderer Körper ([#655](https://github.com/ghostcrawler24/Formwerk/issues/655)), für sie reisen die Mesh Keys mit.
- **Zusammengesetzt an einer Stelle.** Der `BackendGuard` setzt die Antwort in den letzten Zustand ein; Komponenten sehen weiter einen ganzen `ProjectState`. Passt sie nicht zu seinem Stand, verwirft er sie und liest den Zustand neu.
- **`sceneRevision` sagt, was zusammenpasst.** Sie steigt mit jeder Änderung und jeder anderen Darstellung, bleibt beim bloßen Lesen gleich und geht in einer Sitzung nie zurück, auch nicht mit einem anderen Projekt. `ProjectState` und jede Teilantwort tragen sie. Ein `DisplayChange` nennt dazu den Stand, auf dem er aufbaut (`basedOn`), und den letzten ganzen Zustand (`knownSince`), seit dem beide Seiten die Daten der Bauteile mitzählen. So zeigt die Oberfläche nie still etwas Altes, auch wenn ein Pull daneben antwortet. [Nachgelieferte Geschosse](#das-gezeigte-geschoss-zuerst) nutzen dieselbe Nummer.
- **Ausgeblendetes bleibt gemerkt,** im Backend Körper (auch die mit geschlossenem Loch, solange die Wand so im Projekt steht) und Stücke, im Viewport die Bereiche im Puffer (dort höchstens 5000 Formen).

### Das gezeigte Geschoss zuerst

Seit [#667](https://github.com/ghostcrawler24/Formwerk/issues/667) wartet die App beim Öffnen und nach einer Änderung nur auf die Grundrisse, die sie gerade zeigt, samt dem, was durchscheint (`pending_scenes.rs`).

- **Was fehlt, steht dabei.** `ProjectState.pending` nennt die Grundrisse ohne Stücke und ob Körper fehlen. Ein solcher Grundriss steht trotzdem im Zustand, mit `parts` (jedes gezeigte Bauteil mit Sperre und AI Access), Wänden, Decken, Öffnungen und Treppen, damit ihn niemand für leer hält. Ebenso nennt die Szene von 3D in `parts` sofort jedes dort gezeigte Bauteil, auch solange Körper fehlen. Diagnosen, Mengen und Bauteil-Liste hängen nicht an den Szenen und sind immer vollständig. Was noch im Speicher liegt, ist sofort da und nie `pending`.
- **Der Rest kommt als `DisplayChange`.** `draw_pending` rechnet ein Stück: einen gezeigten Grundriss, dann die Körper, falls 3D sichtbar ist, dann den Grundriss, der dem gezeigten am nächsten liegt, zuletzt die Körper. Was gezeigt wird, sagt die App mit `show_plans`; bis dahin gilt das Geschoss auf Höhe 0, sonst das unterste. Körper entstehen in Schritten von rund 50 ms, ihre Szenen kommen mit dem letzten; bis dahin sinkt nur `pending.bodies`. Ein Schritt macht dort weiter, wo der letzte aufhörte, ohne den Zustand neu zusammenzusetzen. So kommt ein Befehl des Nutzers immer dazwischen, und `basedOn` entlarvt ein Stück für einen älteren Stand.
- **Der Grundriss wartet nicht auf den Körper.** Seine Stücke kommen aus den Parametern. Lehnt die Geometry Engine ein Bauteil erst danach ab, verschwindet es mit den Körpern aus den Grundrissen, und sein Hinweis kommt dazu. Am Ende steht genau der Zustand, den der Orchestrator in einem Zug rechnet.
- **Nur in der App.** `set_later_drawing` schaltet das Nachliefern ein, ohne es ist jede Antwort vollständig (Tests, Aufträge der KI). Was alles auf einmal braucht, rechnet es selbst fertig: die Vorschau der KI und der Vergleich in 3D. Die Körper daraus gelten auch fürs Projekt, und die Vorschau übernimmt dessen Körper und Grundrisse.
- **Branch, Merge und Vergleich** rechnen für einen Grundriss nur dessen Geschoss. Der Mesh-Store behält dabei, was von demselben Stand schon gezeigt wurde.

**View-Cache** (Schnitt und Ansicht): je Bauteil einer View ein Ergebnis. Sein Schlüssel ist ein Hash aus Ebene, Blickrichtung, Tiefe, Version des Verfahrens, dem Cache Key des Bauteils und den Cache Keys der Bauteile, **die es verdecken können** (Hüllquader überlappt in Blickrichtung und liegt davor). Eine geänderte Wand entwertet damit genau sich und was hinter ihr liegt. Die ID der View steht nicht im Schlüssel; sie sagt nur, welche Ergebnisse gebraucht werden. Eine View auf einem anderen Branch nutzt so dieselben. Im Speicher bleibt, was offene Views brauchen.

**Disk-Cache:** Dreiecke und exakte Verdeckung liegen später im selben Ordner, im selben Format und unter derselben Grenze wie die Meshes ([Performance › 5.3](../../Documentation/software-architektur/performance.md#53-mesh-cache-auf-der-platte), M28), nie im Projekt. M29 legt nur Format und Schlüssel so an, dass M28 nichts umstellen muss.

## Schnitt und Ansicht: erst Vorschau, dann exakt

1. **Sofort:** Schnittflächen je Bauteil im selben Weg wie im Grundriss. Dahinter zeichnen die Körper nur in den Tiefenpuffer und dann ihre Modellkanten mit Tiefentest durch den Linien-Shader. Darum hat die Position von Anfang an eine Tiefe.
2. **Im Hintergrund:** exakte Verdeckung mit OpenCascade (`HLRBRep`), hinter `GeometryEngine` als allgemeine Operation ([ADR 0006](0006-geometry-engine-mit-allgemeinen-operationen.md)). Fertige Bauteile ersetzen ihre Vorschau einzeln, zuerst die sichtbaren. Eine Änderung verwirft veraltete Aufträge; die Bedienung wartet nie darauf.
3. **Export** nimmt nur das exakte Ergebnis und echte Segmente aus dem Backend, nie das Bild.

**Räumlicher Index** im Application Orchestrator über die Hüllquader des Kernels, für alle Geschosse, nach einer Änderung nur für betroffene Bauteile nachgeführt. Er beantwortet zwei Fragen: Was liegt im Sichtbereich einer View, und was kann ein Bauteil verdecken? Er wird berechnet, nie gespeichert. Das Raster für Fang und Treffer im Frontend ([Performance › 6.3](../../Documentation/software-architektur/performance.md#63-räumlicher-index-für-fang-hover-und-auswahl)) ist davon unabhängig.

## Was M25 und M14 übernehmen

| | Übernimmt | Entscheidet selbst |
|---|---|---|
| **M25** Schnitt und Ansicht | Renderer, Rollen, Shader, Ursprung, Trennung von Geometrie und Darstellung, Schlüssel des View-Cache, Vorschau vor exakt | Puffer je View statt je Geschoss; Bauform des Index (Raster oder BVH, nach Messung); ob die Körper der Vorschau ein zweites Mal im 2D-Kontext liegen oder die 3D-View in ihn umzieht; Aufteilung und Thread von HLR; Linienarten hinter der Schnittebene |
| **M14** Layouts | dieselben Puffer mit eigener Matrix, eigenem Maßstab und eigener Darstellung je Saved View; keine Kopie, keine Rechnung | Ausschnitt (Scissor genügt für gerade Rechtecke, sonst Clipping-Ebenen); Blatt und Plankopf; was beim Öffnen eines Blatts mit vielen Views zuerst kommt |

Ein Layout zeichnet seine Views nacheinander in dasselbe Bild. Die Mindestbreite von 1 px gilt dort am Bildschirm, nicht auf dem Papier.

## Considered Options

- **Ein Kontext je Viewport (heute):** einfach, aber jede Ansicht hält eigene Puffer und Programme, und viele offene Ansichten stoßen an die Grenze der Browser. Layouts mit denselben Puffern wären unmöglich.
- **Ein großes Canvas hinter der ganzen Oberfläche, mit Scissor je Ansicht:** spart die Kopie. Aber Panels müssten durchsichtig sein, das Bild hinkt beim Scrollen und Ziehen der Trennlinien nach, und jede Änderung zeichnete alle Ansichten neu, weil der Zeichenpuffer nach der Anzeige leer ist.
- **`OffscreenCanvas` mit `transferToImageBitmap`:** gibt immer das ganze Canvas weiter; bei verschieden großen Ansichten müsste es in jedem Frame die Größe wechseln. Bleibt der Ausweg, falls `drawImage` zu langsam ist.
- **Viewports beim Tab-Wechsel nur verstecken:** ein Geschosswechsel wäre schnell, aber jeder Tab hielte Kontext und Puffer, und zwei Ansichten eines Geschosses teilten nichts.
- **`BatchedMesh`** (für 3D in M30 beschlossen): führt Bauteile einzeln, hält aber einen Satz Attribute für alle; zwei Darstellungen derselben Geometrie bräuchten zwei Kopien. Eine **Instanz je Linienstück** spart Speicher, aber die Reihenfolge steckte dann in der Lage im Puffer statt im Index.
- **`LineMaterial` von three.js:** Breite und Strichmuster gelten dort je Material, nicht je Linie.
- **Stiftfarbe über eine Tabelle im Shader statt je Vertex:** Ein Stiftset wäre eine winzige Textur. Aber Umbau, Vergleich und Overrides färben je Bauteil; es bräuchte beides. Vier Bytes je Vertex neu zu schreiben ist billig genug.
- **Verdeckung nur exakt:** richtig, aber bei großen Modellen Sekunden ohne Bild. **Nur Tiefenpuffer:** schnell, aber nichts für Export und Maß.
- **View-Cache unter der ID der View, als Ganzes:** Eine Änderung irgendwo rechnete die ganze Ansicht neu, und Branches teilten nichts.

## Consequences

- Der Renderer hängt an WebGL2: `ShaderMaterial` und `RawShaderMaterial` laufen nur mit `WebGLRenderer` **[belegt]**. Ein Wechsel auf WebGPU heißt, die Shader neu zu schreiben; Puffer, Schlüssel und Caches bleiben.
- Vitest führt keinen Shader aus. Puffer, Bereiche, Index und Zähler prüft die Seam am Viewport, das Bild nur der Bildvergleich im echten Fenster.
- Die Arrays der Puffer liegen doppelt vor, im Speicher und auf der Grafikkarte.
- Wer etwas einführt, das die Form im Plan ändert, nimmt es in den Plan-Geometrie-Schlüssel auf; was nur das Aussehen ändert, in die Darstellung. Im Zweifel hilft die Frage, ob sich ein Vertex bewegt.
- 2D-Elemente (M13) sind weitere Bauteile in denselben Rollen; Text braucht eine eigene Entscheidung dort.

### Annahmen, die die Tickets prüfen

| Annahme | Prüft |
|---|---|
| Linien und Striche aus dem Shader halten den Bildvergleich ein, auch an spitzen Ecken und bei Lücken kürzer als die Breite | [#660](https://github.com/ghostcrawler24/Formwerk/issues/660) |
| Mit dem Ursprung je Geschoss bleibt der Fehler bis 250 m vom Ursprung unter einem halben Pixel beim größten Zoom, darüber ohne sichtbares Zittern | [#660](https://github.com/ghostcrawler24/Formwerk/issues/660) |
| Der fehlende Überstand der Schraffur am Rand und die gerechnete statt abgetastete Deckung bleiben zusammen unter 0,5 % | [#661](https://github.com/ghostcrawler24/Formwerk/issues/661) |
| Die Ableitungen im Shader sind auch beim größten Zoom genau genug; sonst kommt die Pixelgröße aus Uniform und Achsen | [#661](https://github.com/ghostcrawler24/Formwerk/issues/661) |
| WebView2 bietet `OES_sample_variables` an (nur für den ersten Ausweg nötig) | [#661](https://github.com/ghostcrawler24/Formwerk/issues/661), bei Bedarf |
| Den Index eines Geschosses ganz neu zu schreiben kostet auch bei 5000 Bauteilen keinen spürbaren Frame | [#663](https://github.com/ghostcrawler24/Formwerk/issues/663) |
| `drawImage` vom WebGL-Canvas kostet auf hochauflösenden Bildschirmen höchstens rund 2 ms und macht das Bild nicht unschärfer | [#665](https://github.com/ghostcrawler24/Formwerk/issues/665) |
| Verdeckung lässt sich je Bauteil mit seinen Verdeckern rechnen, und HLR verträgt einen Hintergrund-Thread; die Anbindung an OpenCascade fehlt noch | M25 |
