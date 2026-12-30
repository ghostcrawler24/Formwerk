# Node-Flow (Nodes)

## Grundidee

Der Begriff **Node** gilt in Formwerk **nur für Geometrie und Parametrik**. Jedes Zeichenwerkzeug, ob 2D oder 3D, beschreibt sein Bauteil über Parameter und lässt sich deshalb als **Graph aus Nodes** darstellen. Nodes sind die Möglichkeit, ein Element tiefer zu bearbeiten und zu parametrisieren, als es die Werkzeug-Einstellungen erlauben.

Es gibt zwei Zugänge, die dieselbe Leinwand und dasselbe Textformat nutzen:

| Zugang | Ausgangspunkt | Wofür |
| --- | --- | --- |
| **Node-Ansicht eines Bauteils** (*Node View*, Edit-Node-Workflow) | ein vorhandenes Bauteil, z. B. eine Wand | Den Graphen hinter einem Werkzeug sehen und gezielt ergänzen. Nur hier gibt es werkzeugspezifische Nodes. |
| **Freier Node-Workflow** | eine neue [Freiform](../zeichenwerkzeuge/freiform.md) | Freie Formfindung wie in Grasshopper: Kurve → Loft → Extrude, Fassadenraster, Lamellen |

Welche Nodes zu welchem Werkzeug gehören und was die einfachen Nodes tun: [Nodes der Werkzeuge](werkzeug-nodes.md).

> **Keine Nodes:** Organisation, Dokumentation und Berechnungen (Bemaßen, Beschriften, Plandarstellung, Mengen) sind [Routinen](../routinen/routinen-README.md), keine Nodes. Der Export ist eine eigene Funktion (siehe [Rendering und Export](../software-architektur/rendering-export.md#drei-ebenen-für-den-export)).
>
> Nicht zu verwechseln mit dem **Flow Mode** der [UI](../ui/ui-README.md#flow-mode): Das ist ein vereinfachtes Chat-Dashboard, kein Node-Editor.

## Aufbau eines Node-Trees

**Stand:** Beschlossen am 12.10.2026 für das MVP, Grundsätze des Graphen am 23.11.2026 ([ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)), nicht gebaut. Node-Ansicht, Freiform, Element-Verweis und Boolean-Schnittmenge kommen mit M11; die übrigen einfachen Nodes, die Vorschau, Node-Gruppen und Node-Vorlagen mit M11.1; die Ergänzungs-Nodes von Fenster, Tür und Decke, Profile und Symbollinie mit M11.2.

### Zwei Wege, wie ein Node-Tree entsteht

1. **Freier Node-Workflow (von Anfang an):** Man startet ohne Werkzeug mit einer **[Freiform](../zeichenwerkzeuge/freiform.md)**. Ihr Haupt-Node enthält nur Position, Geschoss, Drehung und einen Standard-Baustoff (3D) bzw. die View (2D). Die ganze Form entsteht aus einfachen Nodes, die man daran anhängt.
2. **Edit-Node-Workflow (an einem gezeichneten Element):** Man zeichnet ein Element mit einem Werkzeug (Wand, Decke …) oder nimmt ein vorhandenes. Sein Haupt-Node enthält die Werkzeug-Einstellungen, die Geometrie und Parametrik beschreiben ([ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)); die Form ist damit schon definiert. In der [Node-Ansicht](#node-ansicht-eines-bauteils) hängt man Ergänzungs-Nodes an, z. B. eine organische Holzlattung für die Fassadenschicht einer mehrschichtigen Wand.

In beiden Fällen beginnt der Tree mit genau einem **Haupt-Node**; die beiden Wege unterscheiden sich nur darin, was er enthält und woher er kommt.

### Node-Arten

| Node-Art | Aufgabe |
| --- | --- |
| **Haupt-Node** | Ausgangspunkt jedes Elements; jeder Flow hat genau einen, der durch weitere Nodes immer weiter definiert wird. Er enthält **nur Geometrie und Parametrik** (beschlossen am 23.11.2026, [ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md), für alle Werkzeuge): die Lage (`placement`), die `parameters`, die geometrischen Verweise (Host, Anschlüsse) und den aufgelösten Typ bzw. Aufbau. Layer, Umbau-Status und Beschreibung sind Felder des Elements; die Parameterliste zeigt sie zusätzlich, im Graphen stehen sie nicht. Bei einer Freiform enthält er nur Position, Geschoss, Drehung und Standard-Baustoff (3D) oder die View (2D). In der Node-Ansicht ist er standardmäßig eine **Node-Gruppe** (siehe [Regeln](#regeln)). |
| **Einfache Node** | Werkzeugunabhängig. Definiert Formen, Zeichnungen und Strukturen parametrisch und wird von Werkzeugen und freien Formen gleich genutzt (Extrude, Raster, Boolean …). |
| **Werkzeugspezifische Node** | Gibt es nur für ein Werkzeug, z. B. *Schichten* bei der Wand oder *Verglasung* beim Fenster. Schnittschraffur und Oberfläche sind keine Nodes, sondern kommen über den Parameter *Baustoff* (siehe [Baustoff](../zeichenwerkzeuge/cad-attribute.md#baustoff)). Kommt deshalb nur in der Node-Ansicht eines Bauteils (Edit-Node-Workflow) vor, nie im freien Node-Workflow. Was das Element grundlegend definiert (*Schichten*, *Rahmen*, *Verglasung* …), gehört zum Haupt-Node; worauf es verzichten kann (*Sockel*, *Laibungsbekleidung* …), hängt als Ergänzungs-Node außen (beschlossen am 12.10.2026). |

**Ergänzungs-Node** ist keine eigene Art, sondern eine Rolle: jeder Node, der **nicht zum Haupt-Node gehört** und damit nicht unverzichtbar für das Element ist. Meist sind das einfache Nodes, seltener optionale werkzeugspezifische Nodes.

### Regeln

- **Haupt-Node zuerst:** Alle weiteren Nodes spezifizieren den Haupt-Node oder ergänzen ihn mit eigenen Lösungen.
- **Je detaillierter, desto weiter weg:** Je feiner ein Node ein Element ausarbeitet, desto weiter liegt er vom Haupt-Node entfernt. Was das Element grundlegend definiert (bei der Wand z. B. die einzelnen Schichten), steht im Haupt-Node; Parametrisierungen einzelner Teile hängen außen daran.
- **Node-Gruppen** (beschlossen am 12.10.2026, kommen mit M11.1): Nodes lassen sich in der Node-Ansicht zu einer Node-Gruppe zusammenfassen und zu **einem großen Node zuklappen**. Der Haupt-Node ist standardmäßig eine solche Node-Gruppe. Sie ist nicht die Gruppe von Bauteilen (siehe [Gruppen und Module](../text-basiertes-speichern/text-basiertes-speichern-README.md#gruppen-und-module)). So sieht man sofort, was zur Definition des Elements grundlegend und nicht entbehrlich ist.
- **Verbindungen zwischen Bauteilen** laufen über die Haupt-Nodes. Bilden zwei Wände eine saubere Ecke, werden ihre Haupt-Nodes verbunden. Wann eine Verbindung entsteht und sich löst, ist für alle Werkzeuge gleich (siehe [Verknüpfung](../zeichenwerkzeuge/zeichenwerkzeuge-README.md#verknüpfung)).
- **Einfache Nodes bei allen Werkzeugen** (beschlossen am 13.10.2026): Jeder einfache Node lässt sich an jedes Werkzeug hängen.
- **Gespeichert wird die Zusammensetzung**, nicht das Ergebnis: Die Teile, die ein Raster-Node erzeugt, werden berechnet und nicht gespeichert (siehe [Nodes der Werkzeuge](werkzeug-nodes.md#gespeichert-wird-die-zusammensetzung)).
- **Archicad-Funktionen bleiben im Graphen** (beschlossen am 21.10.2026): Verschneidung, Durchbruch, Push/Pull, Oberfläche pro Seite, Profile, Symbollinien und die mitgelieferten Freiform-Vorlagen der Bibliothek sind Nodes oder Parameter von Nodes; keine dieser Funktionen erzeugt Geometrie außerhalb des Graphen (siehe [Leitplanken](../archicad-funktionen.md#node-flow)). Eine Verschneidung ist **nur** als Nodes gespeichert: *Boolean* mit einem *Element-Verweis* auf den Operator im Graphen des Ziels (beschlossen am 23.11.2026, [ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)).
- **2D und 3D sind getrennte Flows**, weil sie ganz andere Dinge darstellen. 3D-Flows haben immer Standard-Nodes wie Geschoss und Position. 2D-Flows hängen an genau einer View (siehe [2D-Annotationen](../zeichenwerkzeuge/2d-annotationen.md)).

### Überblick: die zwei Wege

Im Überblick besteht jedes Element nur aus **einem Haupt-Node** (blau) und **Ergänzungs-Nodes** (orange), also allen Nodes außerhalb des Haupt-Nodes. Werkzeugspezifische Nodes wie *Schichten* stecken im zugeklappten Haupt-Node; wie es darin aussieht, zeigt das [Element-Beispiel](#element-beispiel-außenwand-wall-001).

**Freier Node-Workflow:** Der Haupt-Node legt nur fest, *wo* das Element liegt. Die Form bauen die Ergänzungs-Nodes Schritt für Schritt auf. Die Kette fließt deshalb **vom Haupt-Node weg** zum fertigen Element.

```mermaid
flowchart LR
    haupt["Haupt-Node Freiform<br/>nur Position, Geschoss,<br/>Drehung, Baustoff"]
    subgraph erg["Ergänzungs-Nodes (einfache Nodes)"]
        k["Linie/Kurve"] --> l["Loft"] --> e["Extrude"]
    end
    haupt --> k
    e --> el["Element<br/>Freiform freeform-001"]

    classDef custom fill:#fff3e0,stroke:#ef6c00,color:#000
    classDef element fill:#ffffff,stroke:#455a64,color:#000
    class k,l,e custom
    class el element
    style erg fill:#fffaf3,stroke:#ef6c00
```

*Als Datei: [SVG](diagramme/svg/freier-node-workflow.svg) · [PNG](diagramme/png/freier-node-workflow.png)*

**Edit-Node-Workflow:** Das Werkzeug erzeugt beim Zeichnen den Haupt-Node, die Form steht damit schon. Die Ergänzungs-Nodes fließen **in den Haupt-Node** und verfeinern einzelne Teile, hier die Fassade mit Holzlamellen. Das Element bleibt eine Wand und lässt sich weiter im Wand-Werkzeug bearbeiten.

```mermaid
flowchart LR
    tool(["Wand-Werkzeug<br/>gezeichnet"]) -.->|erzeugt| haupt
    subgraph erg["Ergänzungs-Nodes (einfache Nodes)"]
        m["Material<br/>Holz"] --> r["Raster/Array<br/>Lamellen"] --> o["Offset<br/>Unterkante"]
    end
    haupt["Haupt-Node Wand<br/>Werkzeug-Einstellungen:<br/>Achse, Höhe, Aufbau …"]
    o --> haupt
    haupt --> el["Element<br/>Wand wall-001"]

    classDef custom fill:#fff3e0,stroke:#ef6c00,color:#000
    classDef element fill:#ffffff,stroke:#455a64,color:#000
    class m,r,o custom
    class el element
    style erg fill:#fffaf3,stroke:#ef6c00
```

*Als Datei: [SVG](diagramme/svg/edit-node-workflow.svg) · [PNG](diagramme/png/edit-node-workflow.png)*

### Neuberechnung

**Stand:** Beschlossen am 12.10.2026

| Graph | Neuberechnung | Warum |
| --- | --- | --- |
| **Edit-Node-Workflow** (Node-Ansicht eines Bauteils) | **Live:** sofort bei jeder Parameteränderung, wie die Wand selbst | Gespeichert ist nur die Zusammensetzung, das Ergebnis wird berechnet, nie gespeichert (siehe [Gespeichert wird die Zusammensetzung](werkzeug-nodes.md#gespeichert-wird-die-zusammensetzung)). Ändert man die Wand, passen sich z. B. die Fassaden-Paneele sofort an. |
| **Freier Node-Workflow** | **Live:** genauso, sofort bei jeder Änderung am Graphen oder an einem Parameter | Beide Wege verhalten sich gleich: Gespeichert ist nur die Zusammensetzung der Freiform, das Ergebnis wird berechnet, nie gespeichert (siehe [Speichern](#speichern)). |

Damit gilt ADR 0035 („nicht automatisch“) nicht mehr, auch nicht für freie Node-Workflows.

### Umfang im MVP

- **Werkzeug-Einstellungen haben Vorrang.** Zuerst wird jedes Werkzeug so umgesetzt, wie es bei ArchiCAD parametrisch einstellbar ist. Das ist der Haupt-Node.
- **Die Node-Ansicht (UI) wird parallel entwickelt.** Weitere Nodes und Möglichkeiten, den Graphen zu verändern, kommen nach und nach dazu.
- **Importe** werden, wo möglich, ebenfalls über Nodes parametrisiert (siehe [Text-basiertes Speichern](../text-basiertes-speichern/text-basiertes-speichern-README.md#import)).

## Node-Ansicht eines Bauteils

- **Werkzeug für den Normalgebrauch:** Die Werkzeug-Einstellungen bleiben übersichtlich und decken die üblichen Fälle ab.
- **Node-Ansicht für die Tiefe:** Wer mehr will, wechselt bei einem bestimmten Bauteil in die Node-Ansicht. Dort sieht man, welche Nodes wie zusammenhängen, und kann sie ergänzen und bearbeiten.
- **Beispiel Wand:** Eine mehrschichtige Wand stellt man ganz normal im Wand-Werkzeug über einen Aufbau ein. Soll eine einzelne Schicht, etwa die Fassade, geometrisch und optisch ganz anders aussehen, wäre das in den Werkzeug-Einstellungen sehr aufwendig. In der Node-Ansicht dieser Wand hängt man stattdessen an die Fassadenschicht eigene Nodes an.
- **Parameter im KI-Chat** (beschlossen am 13.10.2026): Ein ausgewählter Parameter lässt sich direkt im KI-Chat referenzieren, z. B. `#wall-001.height` (siehe [Kontext: Referenzen und Anhänge](../software-architektur/ki-aenderungsablauf.md#kontext-referenzen-und-anhänge)).

### Vorschau

**Stand:** Beschlossen am 16.10.2026, nicht gebaut; kommt mit M11.1

In der Node-Ansicht gibt es ein **Vorschau-Fenster**, das nicht das ganze Modell zeigt, sondern **nur das Element**, an dem man arbeitet.

- **Platz:** Wie ein festes Popup-Fenster. Es lässt sich ein- und ausklappen, in **eine der 4 Ecken** der Node-Ansicht snappen und frei vergrößern.
- **2D oder 3D:** Bei 3D-Elementen ist es zwischen **3D** (eigene Kamera, drehen und zoomen) und **2D** (Grundriss oder Schnitt des Elements) **umschaltbar**. 2D-Elemente zeigen nur 2D.
- **Darstellung:** immer **einfach schattiert**, damit das Live-Neuberechnen schnell bleibt (siehe [Darstellungsarten](../software-architektur/rendering-export.md#darstellungsarten-der-3d-view)).
- **Technik:** dieselbe [Viewport-Komponente](../software-architektur/rendering-export.md#viewport-als-abgeschlossene-komponente) wie die Views, als eigene Instanz mit eigenem Inhalt.

**Was angezeigt wird: Fokus und Ebenen.** Die Ebenen sind die [Verschachtelung](../text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung) der Blöcke und Subblöcke, z. B. Wand › Fenster › Rahmen › Griff › Schraube.

- **Fokus:** das Teil, an dem man gerade arbeitet.
- **Ebenen darüber:** 0 = nur der Fokus, 1 = mit dem direkten Host, … bis „alle“ = bis zum obersten Block. Ein Pfad über der Vorschau zeigt die Kette; ein Klick darauf setzt die Ebene.
- **Standard: fest, bis man es ändert.** Was eingestellt ist, bleibt angezeigt, auch wenn man im Graphen woanders arbeitet.
- **Umschaltbar auf „folgt automatisch“:** Der Fokus wechselt dann mit dem ausgewählten Node, und die Ebenen gelten relativ dazu. Beispiel mit 1 Ebene: Am Rahmen sieht man das Fenster, an der Schraube nur noch den Griff.
- **Alles andere wird ausgeblendet**, auch der Rest des Modells.

**Ausgewählter Node** (im MVP): Wählt man im Graphen einen Node aus, wird die Geometrie, die er erzeugt, in der Vorschau **hervorgehoben**, z. B. nur die Lamellen der Fassade. Das Zwischenergebnis eines Nodes allein anzuzeigen, kommt später.

### Element-Beispiel: Außenwand wall-001

Dieses Diagramm zeigt **ein einzelnes Element im Edit-Node-Workflow**, so wie es in der Node-Ansicht erscheint, wenn man den Haupt-Node **aufklappt**: eine Außenwand mit fünf Schichten, bei der zwei Schichten Ergänzungs-Nodes haben. Zugeklappt ist es dasselbe Bild wie im [Überblick](#überblick-die-zwei-wege).

Der Graph ist wie ein **Baum** aufgebaut und wird von unten gelesen: ganz unten das Element, darüber der Haupt-Node (blauer Rahmen), darüber die Ergänzungs-Nodes als Äste. Alle Pfeile fließen zur Wand.

- **Haupt-Node (blauer Rahmen), aus dem Wand-Werkzeug:** alles, was die Wand grundlegend definiert. Die Schichten von außen (links) nach innen (rechts) gehen in den werkzeugspezifischen Node *Schichten*, diese bilden den *Aufbau*, und der Aufbau ergibt mit Achse und Höhe den *Wandkörper*. Zugeklappt ist der Rahmen ein einziger Node.
- **Ergänzungs-Nodes (orange), in der Node-Ansicht angehängt:** einfache Nodes, die jeweils eine Schicht parametrisieren. Sie hängen an der Schicht, die sie verändern, und stehen umso weiter oben, je detaillierter sie sind.
  - **Fassade (Schicht 1):** Material Holz → Raster/Array erzeugt Lamellen → Offset setzt deren Unterkante **12,5 cm über den Boden** (Spritzwasserschutz).
  - **Dämmung (Schicht 3):** Unterteilen bei **30 cm Höhe**: darunter **XPS** (nässebeständig), darüber **Steinwolle**. Boolean vereinigt das mit einer **Lattung**, an der Hinterlüftung und Fassade befestigt sind.

```mermaid
flowchart TB
    holz["Material<br/>Holz"] --> lam["Raster/Array<br/>Lamellen"]
    lam --> off["Offset<br/>Unterkante 12,5 cm<br/>über Boden –<br/>Spritzwasserschutz"]

    xps["Material<br/>XPS"] -->|"0–30 cm"| split["Unterteilen<br/>bei 30 cm Höhe"]
    sw["Material<br/>Steinwolle"] -->|"ab 30 cm"| split
    split --> bool["Boolean<br/>vereinigen"]
    latt["Raster/Array<br/>Lattung – Befestigung<br/>für Hinterlüftung<br/>und Fassade"] --> bool

    subgraph main["Haupt-Node Wand – Gruppe, zuklappbar zu einem Node"]
        l1["Schicht 1: Fassade<br/>außen"]
        l2["Schicht 2:<br/>Hinterlüftung"]
        l3["Schicht 3:<br/>Dämmung"]
        l4["Schicht 4:<br/>Tragwerk"]
        l5["Schicht 5: Innenputz<br/>innen"]
        layers["Schichten*"]
        asm["Aufbau"]
        axis["Achse"]
        height["Höhe"]
        body["Wandkörper"]
        l1 & l2 & l3 & l4 & l5 --> layers --> asm --> body
        axis & height --> body
    end

    off --> l1
    bool --> l3
    body --> wall["Wand wall-001"]

    classDef custom fill:#fff3e0,stroke:#ef6c00,color:#000
    class off,lam,holz,split,xps,sw,latt,bool custom
    style main fill:#e8f0fe,stroke:#1565c0,stroke-width:2px
```

Blau: aus dem Wand-Werkzeug (Haupt-Node) · Orange: in der Node-Ansicht ergänzt · \* werkzeugspezifische Node

*Als Datei: [SVG](diagramme/svg/element-beispiel-wand.svg) · [PNG](diagramme/png/element-beispiel-wand.png)*

### Speichern der Nodes eines Bauteils

**Stand:** Beschlossen am 12.10.2026, nicht gebaut

- **Haupt-Node = Geometrie und Parametrik der Datei** (präzisiert am 23.11.2026, [ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)): Der Haupt-Node ist nur eine Ansicht auf `placement`, `parameters` und die geometrischen Verweise (Host, Anschlüsse) der [Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md), mit dem aufgelösten Typ bzw. Aufbau, einschließlich der werkzeugspezifischen Nodes, die zu ihm gehören (z. B. Rahmen und Verglasung beim Fenster). Layer, Umbau-Status und Beschreibung stehen am Rahmen der Datei und gehören nicht dazu. Nichts wird doppelt gespeichert, und der Prototyp bleibt gültig.
- **Graph-Format** (beschlossen am 23.11.2026, [ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md), gebaut in M11): `nodes` ist ein **Objekt je Node-ID**, keine Liste, damit der Merge pro Bauteil zwei Branches, die je einen Node ergänzen, pro Node zusammenführt ([ADR 0016](../../docs/adr/0016-merge-pro-bauteil-in-zwei-schritten.md) vergleicht Listen als einen Wert). Eine Kante steht **am Eingang des Ziel-Nodes**; die **Positionen** der Nodes auf der Leinwand stehen unter einem eigenen Schlüssel. Node-IDs gelten nur in ihrer Datei. Die Feldnamen legt der Spec von M11 fest.
- **Element-Verweis** (M11): Ein Node kann den berechneten Körper eines anderen Elements als Eingang nehmen; das Feld mit dessen ID endet auf `Ref`, damit es beim Wechsel einer ID mit umgeschrieben wird. Damit und mit der Boolean-Schnittmenge sind Verschneidungen in M11 als Nodes möglich.
- **Ergänzte Nodes** liegen **in der Datei des Elements, an dem sie hängen**: an der Wand im `object.json`, an einer Schicht in der Datei dieser Schicht. Eine Schicht bekommt dafür über die *Promotion bei Bedarf* eine eigene ID (siehe [Verschachtelung](../text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung)). So bleibt es bei „ein Element = eine Datei“.
- **Werkzeug-Änderung danach:** Fällt durch eine Änderung im Werkzeug die Stelle weg, an der Nodes hängen, z. B. weil der Aufbau getauscht wird und die Fassadenschicht verschwindet, **bleiben die Nodes erhalten und werden als „verwaist“ markiert**, wie Bemaßungen. Es gibt eine Warnung; der Nutzer hängt sie an eine andere Schicht oder löscht sie.
- **Vorlagen:** Eine Ergänzung, z. B. eine Holzlattung für die Fassade, lässt sich **als Node-Vorlage speichern** und auf andere Bauteile anwenden (siehe [Node-Vorlagen](#node-vorlagen), M11.1).

### Node-Vorlagen

**Stand:** Beschlossen am 15.10.2026, nicht gebaut; kommt mit M11.1. Seit 23.11.2026 ist die Freiform-Vorlage ein Eintrag der Bibliothek ([ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)).

Eine **Node-Vorlage** (*Node Template*) ist ein gespeicherter Ausschnitt eines Node-Graphen zum Wiederverwenden, z. B. eine Holzlattung (Material → Raster/Array → Offset). Sie ist ein [CAD-Attribut](../zeichenwerkzeuge/cad-attribute.md#node-vorlagen) wie ein Aufbau; ein Aufbau ist aber eine Liste von Schichten, eine Vorlage besteht aus Nodes.

- **Ergänzungs-Vorlage:** Ergänzungs-Nodes, die man an ein bestehendes Element hängt, z. B. die Lattung an eine Wandschicht. Das ist die Node-Vorlage.
- **Freiform-Vorlage:** eine ganze [Freiform](../zeichenwerkzeuge/freiform.md) ohne Position, z. B. ein parametrischer Pflanzentrog, den man neu platziert. Sie ist seit 23.11.2026 **keine Node-Vorlage mehr, sondern ein Eintrag der Bibliothek** (siehe [Objekt](../zeichenwerkzeuge/objekt.md)), mit denselben drei Ablagen wie unten; platziert wird sie mit dem Node *Objekt* oder dem Objekt-Werkzeug.
- **Inhalt:** Name, Beschreibung, optional ein Vorschaubild, dazu die Nodes, ihre Verbindungen und Parameterwerte.
- **Eingänge:** Eine Node-Vorlage legt fest, **woran** sie sich hängen lässt: Schicht, Fläche, Kurve, Körper oder Teil (z. B. Rahmen). Beim Anwenden wird geprüft, ob das Ziel passt.
- **Freigegebene Parameter:** Beim Speichern wählt man, welche Parameter außen an der Vorlage einstellbar sind, z. B. Lattenabstand, Lattenbreite, Baustoff. Der Rest bleibt innen, ist aber bearbeitbar.
- **Anwenden:** In der Node-Ansicht zieht man die Vorlage auf eine Schicht oder ein Teil. Sie erscheint dort als **zugeklappte Node-Gruppe**, die sich aufklappen lässt (siehe [Regeln](#regeln)). Die KI kann Vorlagen genauso anwenden.
- **Kopie statt Verknüpfung:** Jedes Bauteil bekommt eine **eigene Kopie** in seiner Datei; gespeichert wird nur zur Info, aus welcher Vorlage sie stammt. Ändert man die Vorlage, ändern sich angewendete Kopien **nicht**. Verknüpfte Vorlagen, die alle Verwender mitändern, wären Instanzen und kommen später (siehe [Zurückgestellte Werkzeuge](../zeichenwerkzeuge/zurueckgestellt.md)).
- **Ablage auf drei Ebenen:**
  - **Standardvorlagen** werden mit der App geliefert.
  - **Eigene Vorlagen im Projekt** liegen in `cad/node-templates/` und werden mitversioniert, damit das ganze Team sie hat.
  - Eine **persönliche Bibliothek** gilt über alle Projekte; beim Anwenden wird die Vorlage ins Projekt kopiert.
- **Verwaist:** Fällt das Ziel weg, an dem eine angewendete Vorlage hängt, wird sie wie andere ergänzte Nodes als „verwaist“ markiert (siehe oben).

## Freier Node-Workflow

**Stand:** Beschlossen am 12.10.2026 für das MVP, nicht gebaut; kommt mit M11 (auch die 2D-Freiform; die Views dafür gibt es seit M24)

Statt von Hand zu zeichnen, baut man eine [Freiform](../zeichenwerkzeuge/freiform.md) als **Kette aus einfachen Nodes**. Der Ausgang eines Nodes ist der Eingang des nächsten. Der Graph ist **immer sichtbar und editierbar** und auch ohne KI baubar.

- **Manuell:** Den Graphen selbst bauen, genau wie in Grasshopper.
- **KI-gestützt:** „Schneide diese Fläche in 12 Lamellen mit 3 cm Stärke“ – die KI baut den Graphen, der Nutzer passt ihn an. Die KI ist dabei **selbst kein Node**: Sie schlägt Nodes und Parameter vor, wie jede KI-Änderung über den Project Kernel (siehe [KI-Änderungsablauf](../software-architektur/ki-aenderungsablauf.md)).

### Nodes

- **Nur mechanische Nodes** (beschlossen am 12.10.2026): Jeder Node ist deterministisch, gleicher Input ergibt gleichen Output. Nur so lässt sich der Graph live neu berechnen. KI-Nodes gibt es nicht.
- **Jeder Node hat** Eingänge (Geometrie oder Werte aus anderen Nodes), Parameter und einen Ausgang.
- **Erfolgs-Gate:** Jeder Node endet mit OK oder Fehler. Bei Fehler stoppt die Kette an diesem Node.
- **Optionale Parameter:** Fehlt ein Wert, gilt der Default oder der Node bricht ab.

### Speichern

**Stand:** Beschlossen am 12.10.2026

- **Eine Freiform, eine Datei:** Der Graph gehört zur Freiform und liegt in ihrer Datei: `objects/<freeform-id>/object.json` in 3D, eine Annotation in `views/<view-id>/annotations/` in 2D (siehe [Freiform](../zeichenwerkzeuge/freiform.md)). Das ist genauso wie bei den ergänzten Nodes eines Werkzeug-Bauteils (siehe [Speichern der Nodes eines Bauteils](#speichern-der-nodes-eines-bauteils)). Einen eigenen Ordner für Graphen gibt es nicht.
- **Gespeichert wird die Zusammensetzung**, nicht das Ergebnis. Was die Nodes erzeugen, z. B. 12 Lamellen, wird live berechnet, nie gespeichert. Es sind keine eigenen Bauteile und haben keine eigene ID (siehe [Gespeichert wird die Zusammensetzung](werkzeug-nodes.md#gespeichert-wird-die-zusammensetzung)).
- **Ändern heißt Nodes ändern:** Die Form ändert man über die Nodes und ihre Parameter. Verschieben oder Drehen der ganzen Freiform ändert nur ihren Haupt-Node.
- **Herkunft:** Was die KI an einer Freiform erzeugt oder ändert, steht wie bei jedem Bauteil im Provenance Log; Änderungen des Nutzers werden nicht protokolliert.

## Stand und Widersprüche

- **Nichts davon ist implementiert.**
- **Grundsätze des Graphen** (beschlossen am 23.11.2026, [ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)): Haupt-Node nur Geometrie und Parametrik, `nodes` als Objekt je Node-ID mit Kanten am Eingang, Verschneidung nur als Nodes, Ergebnis berechnet, nie gespeichert, Freiform als `freeform` getrennt vom Objekt (`genericObject`), Freiform-Vorlagen in der Bibliothek.
- **Freier Graph = Freiform** (beschlossen am 12.10.2026): Laut Ursprungsidee und ADR [0012](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0012-mvp-workflow-results-are-normal-entities-with-provenance.md) lag ein freier Graph in `workflows/` und erzeugte „gebackene“ Bauteile mit *Workflow Output Link*; von Hand geänderte Ergebnisse wurden *Diverged Workflow Output*. Jetzt ist ein freier Graph eine Freiform, deren Ergebnis nur berechnet wird. Der Ordner `workflows/` und beide Begriffe entfallen, die ADRs werden angepasst.
- **Keine KI-Nodes** (beschlossen am 12.10.2026): Die Ursprungsidee kannte mechanische Nodes und KI-Nodes mit eingefrorenem Prompt und Seed. Jetzt gibt es nur mechanische Nodes; die KI baut Graphen, ist aber kein Teil davon.
- **Haupt-Node, einfache Nodes und Node-Ansicht** sind neu (Oktober 2026) und stehen in keiner Quelle. Der frühere *Grund-Node* der Freiform ist seit 12.10.2026 im Haupt-Node aufgegangen: Beide hatten dieselbe Aufgabe, nur die Werkzeuge dahinter unterscheiden sich. Wie sie gespeichert werden, steht unter [Speichern der Nodes eines Bauteils](#speichern-der-nodes-eines-bauteils).
- **Live statt manuell:** ADR 0035 legte fest, dass Node Workflows nicht automatisch neu berechnet werden. Seit 12.10.2026 rechnen beide Wege live (siehe [Neuberechnung](#neuberechnung)); der ADR wird angepasst.
- **Eine Engine für zwei Arten:** ADR 0032 legte *ein* Graph-Schema für Node Workflows und Technical Workflows fest. Seit 12.10.2026 haben [Routinen](../routinen/routinen-README.md) ein eigenes Format; der ADR wird angepasst.
- **Erweiterung** (beschlossen am 12.10.2026): **Custom Nodes sind eine Art Plugin**, kein Gegenmodell. Ein Plugin kann neue Nodes, Werkzeuge oder Routinen mitbringen. Beides kommt nach dem MVP (siehe [Software-Architektur](../software-architektur/software-architektur-README.md#umfang-im-mvp)).

Quellen: [`dokumentation/cadagent/node-flow/CADAgent_Node-Workflow-System.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/node-flow/CADAgent_Node-Workflow-System.md) (ausführlichste Beschreibung) · ADR [0012](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0012-mvp-workflow-results-are-normal-entities-with-provenance.md), [0032](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0032-node-workflow-definitions-use-one-graph-schema-with-kind.md)–[0041](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0041-technical-workflow-annotation-outputs-are-editable-annotation-objects.md)
