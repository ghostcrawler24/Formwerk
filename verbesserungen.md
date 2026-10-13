
## Noch Offen:

Florplan generator mit Nodes 13.10.2026 (keine priorität im MVP):
- https://www.youtube.com/watch?v=tTK2OScezLI





## verbessert: 

    UI Don'ts 13.10.2026 19:45 bis :
    - Purple & Blau grediants
    - over rounded corners
    - Inter Typography
    - pill shaped buttons
    - Glowing effkts
    - bento grid layout
    - frosted glass effects
    - Oversized bold headlines
    - Overused shadows
    - Generic Color palettes.
    Rückfragen:
    - die generischen farben kann man am ende noch verbessern.
    - das Flow overlay muss noch etwas angepasst werden.
    - gnaue angaben für die ecken: sie dürfen fasst so gerunded werden wie in VS-Code 20-50% weniger.

    UI / Plansets / Views  13.10.2026 10:25 bis 12:35 und 15:30 bis 18:30:
    Rückfragen:
    1. ja das soll schon im MVP sein.
    2. ich finde die voll modularer Aufbau gut aber es soll nicht das arbeiten kompliezeirter machen er soll sich ergänzend anfüheln. das grund gerüsst soll so sein wie ich es beschrieben haben. jadoch kann man wenn man möchte alles neu anordnen jedoch mit einem einfachen und intuitiven snapping funktion.
    3. es soll zu einem Plan gehören heisst zu einem Grundriss, Schnitt, ansicht etc. und mit layers ein und aus geblendet werden.
    4. Seitenpanel:
    - die bauteil liste soll so funktionieren das man sie im chat panel ein und aus schalten kann und sie oderhalb odr unterhalb der Chatfesters angezeit wird.
    - die bauteil liste soll sich mit den Elementen die man ausgewählt hat korrekt anordenen so das wenn man eine Wand x auswählt dies ganz uben auftauch und daruter die sub-blöcke so das man direkt sieht was alles in diesem Bauteil enthalten ist.

    A: ja archiCAD art
    B: pro plan/layout
    C: einzelenes layout und auch Planset möglich als einzelne PDFs pro Plan und zusammengefast. 
    D: 
        - In der bauteilliste werden nur noch die namen und sub-blocks angezeit aber keine parameter.
        - wie in punkt 4 erklärt.
    E: wie in VS Code einfach wechselbar zwischen den Aufteilungen.
    F: ich finde ja jedoch wird das design noch überarebitet. es soll oben und unten von den View Panel jeweil einen schmalen balten geben. unten den chat und keine informationen zu selektierten elementen und oben eine minimalistische top-bar wie bei VS-Code.
    G: ja sie passt:
    H: per Doppelklick wie in ArchiCAD oder über shortcut
    I: nach geschoss geordnet ist gut.
    J: ja frei verschiebbar aber auch an allen 4 seiten anhengbar wie normal modus.
    K: index Vorschlag ist gut.
    L: Wie in ArchiCAD




    0. pläne und plansets sind dafür da das model in einer besimmten darstellung fest zu halten und es als presentable pläne zu exportieren mit Plankopf etc.

    1. ja das ist wichtig und ich möchte die pläne auch als PDF etc. exportieren können.
    2. es ist wie bei ArchiCAD es werden die layers, Stiftset etc. ind der konfiguration festgehalten. man kann sie ändern aber dann muss man sie auch speichern falls man die neue kombination behalten möchte. 
    3. Grundriss, Schnitt, Ansicht und 3D sind genügend.
    4. ich stimme dir zu. zuerst grundriss und dan ansicht/schnitt linie
    5. so wie in ArchiCAD oder gibt es bessere systeme?
    6. ja
    7. A4 bis A0, Hoch- und Querformat, frei wählbar ist gut.
    8. Plankopf:
        - man kann eigene vorlagen machen
        - eine kompakte version von ArchiCAD (nur das nötigste) man kann es auch manuel mit normalen text pro plan anpassen
        - es soll die möglichkeit geben.
    9. ja jedoch ist es ein Layout uf denen man Views/pläne plaziert.
    10. ja auch die 2d zeichnhungstools sind wichtig.
    11. das ist ein set von plänenen/ordner der sie nummeriert und ordnet
    12. ja das ist eine gute idee und ich würde sogar eine funktion haben die erlaubt nur die index commits zu sehen oder zu begutachten.
    13. man kan einzelne Layouts exportieren in DWG/DXF und PDF
    14. 
        - in der mitte kann man sie anschuen und man kann mehrere tabs offen haben wie in vs-Code.
        - die navigation durch die verschiedenen pläne ist ein panel das standartmässig auf der linken seite ist wie bei VS-Code.
        - das gehört auch zum navigations panel dazu. man kann es wie bei Archicad unterhalb der ordenerstruktur die plan einstellungen bearabiten, neu layouts erstellen etc.
    15. ich habe noch weitere UI punkte die ich klären möchte

    Extra:
    16. ich glaube ganz modular soll es nicht sein nur die extra funktionen kann man alls extra Panele oder funktionen anhägen jadoch.
    17. die Grundanordnung ist so das die zeichnungstools kann man an einer der 4 seiten der view ankleben und auf der linken ist git und ordner/Plan struktur und auf der rechten ist der AI Chat. Mann kann ober rechts wie bei VS-Code die beiden panelle auf den seiten zumachen oder sogar entfernen und selber anordnen.
    18. die Views können entweder als singel view oder bis zu 4 split screen Views in der mitte aufgeteilt werden. 
    19. es gibt auch die möglichkeit eine View komplett zu lösen und auf einen zweiten bildschirm seperat zu ziehen.


    KI Interaktionen 12.10.2026 bis 23:45:

        Element berechntigungen:
        - es gibt 2 möglichkeiten. free= bearbeitbar für ki und Locked= unterkeinen umständen von ki veränderbar (in keinster weise)

        Referenzieren:
        - um möglichst effizent tokens und kontext zu nutzen kann man einzele teil des Modeles referenzieren (Geschoss, Elemente oder auch parameter)

        Exicution modi:
        - question mode: man kann fragen zu allen themen stellen die man möchte und bekommt auskunft über die Software und über das Projekt selber.
        - auto mode: Es werden Aufgeben und instuktionen im model umgesetz und am ende gibt es einen aprove all oder partial funktion wo man die einzelnen Implementierungen/Änderungen aproven kann.

        Review:
        - wenn etwas am model von ki geändert wir wird dies visuel ge highlighted bis alle Implementierungen/Änderungen aproved worden sind

        Add:
        - die möglichkeit dinge zu referenzieren wie PDFs, Fotos, Files, Webseiten etc.


    Rutinen 12.10.2026:
        - diese werden erst nach den MVP erstellt.


    bearbeitet 08.10.26: 
        - Push/Pull auf dem Desktop: Damit der Desktop einen iPad- oder Web-Branch prüfen und übernehmen kann, braucht er eine Verbindung zum Anbieter. Das MVP ist laut ADR 0030 aber rein lokal. Das gehört am besten in deine Abgrenzung der ersten Version, also ob es dort schon drin ist oder erst später kommt.
        - Flow Mode auf dem iPad: Was er genau automatisch übernimmt, ist noch nicht festgelegt.
        - OpenCascade in der Web-Version: Die Bibliothek für exakte Geometrie macht die Web-Version im Browser schwer und langsam.



    MVP / Version 1.0 abgabe für die BMA 12.10.2026:

        Git struktur:
            - lokal und Online (github) verbunden und funktionen wie commit, push, pull, branch, merge, Issues etc.
            - projekt austausch und zusammenarbeit mit min 2 computern
            - visuelle darschtellung von verschiedenen ständen (commits & branches)

        Node flow:
            Entstehung eines Node-Trees
            1. Neu aufbauen: Entweder mit einem Werkzeug als Grundbaustein (→ Haupt-Node des Werkzeugs) oder als freie Form (→ nur ein Grund-Node: in 3D Position und Geschoss, in 2D die View).
            2. Bestehendes Bauteil erweitern: Ein gezeichnetes Bauteil in der Node-Ansicht öffnen und mit eigenen Nodes ergänzen, z. B. die Fassadenschicht einer Wand als organische Holzlattung.

            Regeln
            - Haupt-Node: enthält die Grundeigenschaften des Werkzeugs (= Werkzeug-Einstellungen). Alle weiteren Nodes spezifizieren oder ergänzen ihn.
            - Einfache Nodes: sind werkzeugunabhängig, werden auch von freien Formen genutzt und definieren Formen, Zeichnungen und Strukturen parametrisch. Einzelne Nodes dürfen werkzeugspezifisch sein.
            - Verbindungen: Werden Bauteile verbunden (z. B. eine Wandecke), werden ihre Haupt-Nodes verbunden.
            - 2D und 3D getrennt: 3D-Flows haben immer Standard-Nodes (Geschoss, Position), 2D-Flows hängen an genau einer View.

            Priorisierte Werkzeuge

            (In Klammern) = optional, mögliche Erweiterung.

            Wand:
            - Haupt-node:
                - Achse (Start- und Endpunkt)
                - Höhe
                - Dicke oder Aufbau
                - Bezugsseite (links, rechts, Mitte, Schicht, frei)
                - Bezugsgeschoss, optional oberes Geschoss
            - Einfache-nodes:
                - Schichten*
                - Anschluss/Ecke*
                - Öffnung*
                - Profil
                - Raster/Array
                - Extrude
                - Material
                - (Sockel*)
                - (Laibung*)
                - (Attika/Krone*)
                - (Unterteilen: Fassadenfelder)
                - (Loft: organische Fassade)
                - (Linie/Kurve: freie Fassadenkontur)
                - (Boolean: eigene Ausschnitte)
                - (Transformieren)

            Decke/Boden:
            - Haupt-node:
                - Umriss (Polygon)
                - Dicke oder Aufbau
                - Bezugsseite (oben, unten, Mitte, Schicht, frei)
                - Geschoss/Höhe
            - Einfache-nodes:
                - Schichten*
                - Boolean (Aussparung)
                - Offset
                - Extrude
                - Material
                - (Gefälle*)
                - (Randabschluss/Stirn*)
                - (Unterzug*)
                - (Unterteilen: Plattenstoss, Felder)
                - (Raster/Array: Rippen, Lattung)
                - (Linie/Kurve: gebogener Rand)
                - (Abrunden/Fase)

            Fenster:
            - Haupt-node:
                - Host-Wand
                - Abstand Mitte ab Wandanfang
                - Breite
                - Höhe
                - Brüstungshöhe
            - Einfache-nodes:
                - Rahmen*
                - Verglasung*
                - Fensterbank*
                - Raster/Array (Teilung, Sprossen)
                - Profil (Rahmenquerschnitt)
                - Material
                - (Laibung*)
                - (Sonnenschutz/Storen*)
                - (Öffnungsart/Flügel*)
                - (Sturz*)
                - (Boolean: Sonderform der Öffnung)
                - (Linie/Kurve: Rund- oder Bogenfenster)
                - (Objekt: Griff)

            Türe:
            - Haupt-node:
                - Host-Wand
                - Abstand Mitte ab Wandanfang
                - Breite
                - Höhe
                - Schwellenhöhe
                - Aufschlagrichtung
                - Flügelanzahl
            - Einfache-nodes:
                - Türblatt*
                - Zarge*
                - Aufschlag-Symbol (2D)*
                - Objekt (Beschlag)
                - Profil (Zargenquerschnitt)
                - Material
                - (Oberlicht*)
                - (Seitenteil*)
                - (Schwelle*)
                - (Raster/Array: Kassetten, Füllungen)
                - (Boolean: Glasausschnitt)
                - (Objekt: Türschliesser)

            Treppe (Vorschlag):
            - Haupt-node:
                - Geschoss unten/oben
                - Lauflinie
                - Laufbreite
                - Steigung/Auftritt
                - Treppentyp (gerade, L, U, Wendel)
            -   Einfache-nodes:
                - Stufe*
                - Podest*
                - Wange/Holm*
                - Raster/Array (Stufen entlang der Lauflinie)
                - Profil (Stufenquerschnitt)
                - Material
                - (Geländer*)
                - (Handlauf*)
                - (Setzstufe*)
                - (Linie/Kurve: freie Lauflinie)
                - (Unterteilen: Stufenverteilung)
                - (Extrude: Stufenkörper)
                - (Loft: Wendel- oder Freiformwange)
                - (Abrunden/Fase: Stufenkante)

                Alle einfachen nodes erklärung:
                - Punkt: setzt eine Koordinate, Grundlage für Linien, Kurven und Positionen.
                - Linie/Kurve: verbindet Punkte gerade oder gekrümmt, z. B. als Achse, Lauflinie oder Pfad.
                - Polygon: geschlossener Umriss aus Punkten, z. B. für Flächen oder Aussparungen.
                - Profil: 2D-Querschnitt (Rechteck, Kreis, eigene Form), der extrudiert oder entlang eines Pfads geführt wird.
                - Extrude: zieht ein Profil oder Polygon um eine Länge oder entlang eines Pfads zu einem Körper.
                - Loft: erzeugt einen Körper oder eine Fläche zwischen mehreren Profilen oder Kurven, z. B. für organische Formen.
                - Offset: verschiebt eine Kurve oder Fläche parallel um einen Abstand nach innen oder aussen.
                - Raster/Array: vervielfältigt ein Element in Reihe, Raster oder entlang einer Kurve, mit Anzahl oder Abstand.
                - Boolean: vereinigt Körper oder zieht einen von einem anderen ab, z. B. für Aussparungen.
                - Transformieren:** verschiebt, dreht oder skaliert ein Element.
                - Objekt: setzt ein Bibliotheksobjekt ein, z. B. einen Beschlag.
                - Material: weist einer Fläche oder einem Körper Material und Textur zu.
                - (Unterteilen: teilt eine Kurve oder Fläche in gleiche oder freie Abschnitte, z. B. Fassadenfelder oder Stufen.)
                - (Abrunden/Fase: rundet Kanten ab oder schrägt sie an.)
            
        Software Architektur:
            - die software architektur wir folständig so aufgebaut wie dokumentiert jedoch werden die Plugin Dokumentation und funktionen in den hintergrund gestellt da zuerst das grundgerüsst stehehn muss und dies nicht der fokus des MVPs ist.

        Text basiertes speichern:
             - der aufbau der text struktur soll so implementiert werden das die elment abhängigkeiten nicht limitiert sind in dem detailierungs grad.Sie soll so sein das wenn man ein Element hat das bereit ein teil eines andern ist dieses noch deteiliertet darstellen kann und so weitere sub-blocks in abhängigkeit des obern blockes erstellen läst.
             - beim import von externen elementen 2d oder 3d sollen diese in das grundformat (text) convertiert werden und node-flow parametiesiert werden wenn möglich. 

        UI:
            - die UI ist konzeptionel gut wie sie ist jedoch braucht sie noch mehr prezision. Unteranderm wäre die möglichkeit einesmodularen aufbaues eine überlegung wärt da man so die einzelnen Funktionen und UI Elemente so anordnen kann wie man sie möchte. 


        Zeichenwerkzeuge:

            2D werkzeuge:

                - 2D gehört nicht zum 3D-Modell, sondern immer zu genau einer View
                - kein vollständiges 2D-CAD
                - Von Hand gezeichnet oder per Routine erzeugt: Das Format ist dasselbe.
                - Ändert sich ein Bauteil, wird die Annotation als „veraltet“ oder „verwaist“ markiert, aber nicht gelöscht.
                - Der Kernel prüft nur die Bezüge, nicht den Inhalt.
                - Hinter jedem Bauteil steht ein Graph aus Nodes. Auch wen sie einfacher sind wie die 3d Objekte.

            - Linien
                - hat einen anfangs punkt und einen endpunkt.
                - punkte können dazwisch hinzugefügt werden jedoch unterteilen sie die line in mehrere
                - falls eine line gekrümt werden möcht wird sie zu einem kreis. 

            - Polylinien
                - polylinien sind zusammenhängende linien die zwischen anfang und ende punkte haben können ohne in einzelen linien zerlegt werden.
                - wen ein baschnitt einer polylinie gekrümt wir diese nicht in einen kreis umgewandelt.
            
            - Kreise
                - kann kreise zichnen und auch nur teilkreisse.

            - Schraffuren
                - sind eine 2d oberfläche die verschiedene musster darstellen kann wie in ArchiCAD

            - Bemassung
                - Bemassungen haben 2 verschiedene formen einmal normale masse und Kohten. diese können einzeln odern in ketten aneinader greit sein. 

            - Text
                - einfacher text der in der View sichtbar ist.


            3D werkzeuge:

                - Jedes Werkzeug ist ein Objekttyp
                - Parametrisch: Das Bauteil wird über Parameter beschrieben (Achse, Höhe, Dicke etc.), nicht als fertiger 3D-Körper.
                - Berechnet, nie gespeichert, Sie liegen nur zwischengespeichert im .cache/.
                - Hinter jedem Bauteil steht ein Graph aus Nodes.

            - Base (name wir noch gesucht):
                - ist ein undefiniertes element das importiert, gezeichnet oder mit den node-flow von grundauf parametiesiert wurden jedoch nicht zu einem zeichnungstool gehört.



            - Wand (priorität)
                - Die Achse ist eine gerade Strecke aus zwei Punkten. Eine Polylinien-Wand besteht aus mehreren Wänden, gebogene Wände kommen später.
                - Höhe plus Dicke. Die Dicke kommt entweder direkt aus thickness (mit optionalem Material) oder aus einem mehrschichtigen Aufbau (assemblyRef), nie aus beidem.
                - Die Bezugsseite (links, rechts, Mitte, schicht, frei) bestimmt, wohin die Dicke von der Achse aus wächst.
                - Das Bezugsgeschoss ist Pflicht, ein oberes Geschoss optional. Ist es gesetzt, wächst die Wand mit, wenn sich die Geschosshöhe ändert.
                - Ecken, Anschlüsse und die Löcher für Fenster und Türen werden berechnet, nicht gespeichert.
                - Einzelne Schichten, z. B. die Fassade, lassen sich in der Node-Ansicht umgestalten.


            - Decke/Boden (priorität)
                - 2D-Umriss (Polygon) plus Dicke.
                - Löcher oder Aussparungen werden mit dem auswählen einer decke und das darüberzeichnen des decken werkzeuges erstellt wie bei ArchiCAD.
                - Die Dicke funktioniert wie bei der Wand: direkt oder über einen Aufbau.
                - Die Bezugsseite (oben, unten, Mitte, schicht, frei) legt fest, welche Kante auf der Höhe liegt.

            - Dach
                - ......




            - Fenster (priorität)
                - Gehört immer zu einer Wand und liegt im Ordner dieser Wand.
                - Die Öffnung ist beschrieben durch den Abstand ihrer Mitte vom Wandanfang, die Breite und die Höhe.
                - Dazu kommt die Brüstungshöhe.
                - Verglasung und Rahmen sind esenziell 
                - Der Kernel prüft, ob die Öffnung in die Wand passt.
                - Eine Wandänderung, die das Fenster ungültig machen würde ist möglich, aber gibt einen hinweis (alle hinweise kann min in den einstellungen ausschalten oder ein mal bei der frage bestätigen)

            - Türe (priorität)
                - Funktioniert wie das Fenster, hat aber eine Schwellenhöhe statt einer Brüstung.
                - Aufschlagrichtung und Anzahl der Flügel sind esenziell.

            - Seule 
                - .....

            - Treppe (priorität)
                - 
                - 

            - Gelender
                - 

            - Objekts
                - 


    Node-Flow 12.10.2026
        Grundbausteine:
        - es gibt zwei wege wie ein node-tree entsteht.
            1. man erstellt ihn von grundauf und wählt am anfang entweder ein bereits vorgegebenen grundbausten wie  die zeichnungs tools oder man wählt eine freiform die man über verschiedene parameter zusammenstellt.
            2. Wenn man dereit ein element gezeichnet hat in einer der Views (zb. eine Wand) un man es weiter bearbeiten möchte um mehr feriheit zu haben. 
                - zb. könnte man bei den mehrschichtigen bauteile die fassade speziel anpassen und eine organische form mit Holz latungen erstellen dan würden man dies mit dem Node-flow custom erweitern.
        - Für jeden flow der mit eine spezifischen Zeichnugstool erstellt wurde gibt es ein haupt-node der immer weiter definirt wir.
        - bei einem von grundauf gebauten freier form/element gibt es nur einen grund node der die position, geschoss oder dei 2D elementen die View definiert.
        - wenn einzelne Elemente verbunden werden wie zb. zwei Wände die eine perfekte ecke bilden den werden die haupt nodes miteinander verbunden.
        - es gibt 2d und 3d node-flows die sich unterscheiden da sie ganz andere ding darstellen. bei den 3d nodeflow gibt es immer stadart nodes die von grundauf definert werden wie zb. geschos, position etc.
        - der haupt-node sollen bei den zeichnungtools die grundlegenden eigenschaften des tooles beinhalten und die restlichen nodes spezifiezieren diese oder ergenzen sie mit custome lösungen.
        - die ergänzenden nodes oder bessergesagt die einfachen nodes die auch die freien formen verwenden sollen nicht tool spezifisch sein. jedoch können manche nodes nur für ein zeichnungs tool erstellt werden. die einfachen nodes sind dafürda um grundlegende formen, zeichnungen und trukturen parametrisch zu definieren.



    Techstack und aufbau der Software Architektur 08.10.26:
         - okey der techstack ist gut so. ich habe noch ein paar fragen bezüglich rendering engen und der modularität der einzelnen teile der Architektur. Ist sie so aufgebaut das die einzelnen bausteine vom backend untereinander austauschbar sind, so das man ein refaktoing nur an spezifischen stellen vornehmen kann? ist die UI kommplet unabhängig vom backend? kann ich für die rendering engin auch Unreal 5 verwenden?
    
        - 1. die empfehlung die du gegeben hast mit einem eigenen Rust-Crate mit einer Trait-Schnittstelle finde ich gut.
        - 2. die ui soll möglichst unabhängig agieren.was heisst das: Die Engine hängt sich direkt in den DOM ?
        - 3. ich finde deine vorschlag einleuchtend das Unreal 5 erst pätter als externe option integiert werden soll über ein austauschbares file format. wichtig ist jedoch zu schauen das man die model struktur so aufbaut das der austausch mit verschiedenen file formaten einwandfrei funktioniert (zb. Unreal 5 format, dwg, dxf, bim, 3d formate etc.).
        - erkläre mir mit was genau das model gerendet wird. (Tauri-Webview vor, mit three.js oder WebGPU)


        - wichtig ist wie wollen zuerst einen Desktop Software erstellen aber die möglichkeit durch die modularietät unserer architektur eine web version und soger eine optimierte Ipad version zu bauen.
        - wichtig: die formwerk-ui.html ist nur für die darstellung wichtig wie das backend dort funktioniert ist nicht von belangen konzentirere dich nur auf die projekt.md oder die bestehende Dokumentation!
        - Layers sind in jedem element enthalten. Materialien sind nur dan von belangen wenn die elemente eine fläche haben ansonsten sind es linien und die haben stift sets und dicken wie bei ArchiCAD.
        - ich stimme dir im workflow von punkt 5. zu bezüglich des Importablaufes. 


    Desktop zuerst, später Web und iPad 08.10.2026:
        - Verbindung UI ↔ Kern: wen ich das korekt verstanden habe sollte die UI ohne wirklichen probleme umsetzbar sein?

        - Projektablage: die ablage sieht auch gut aus. ich würde forschlagen das man auf dem IPad nur den stand bis zum letzten kommit speichert so das man möglichst wenig platz brauch. es soll aber die möglichkeit geben die datei lokal zu speichern jedoch ist ohne internet auch keine git versionierung möglich.

        - Git: git ist auf desktop lokal und auf den anderen werden sie wie bei claude code im web verwendet und es wird nur eine verbindung hergestellt also keine direkte lokale speicherung. nur möglich mit anbietern wie Github etc.

        - Plugins: werden fürs erste ein Desktop exlussiv sein. 

        - Eingabe: eingabe bei IPad könnte über eien externe maus und tastatur erfolgen jedoch ist das nicht der main imput fokus für Ipad sonder finger und Apple Pencil. auch der Flow modus soll optiomiert werden für das Ipad da die bedinung am besten vereinfacht werden soll so das im hintergrund automisch im flow modus sachen übernommen werden für den nutzer. 


    Aufbau von Views/Zeichnungs anichten 08.10.2026:
    - ja übernimm die ArchiCAD Art für schraffuren und linien, layer und materialien.
        2D: Grundriss, Schnitt und Ansichten
        - in jeder 2d View gibt es schrafuren, linien etc. auf wen die originalen infos aus eine 3d Objekt/Element kommen. das heisst diese flächen und linien gehören zwar zu den Eigenschaften des 3d werden aber nur im 2d dargestellt.

        3D: Perspektive, Isometrie oder Kamera
        - 3d Objekt/Element zeigen das Volumen, Textur und materialien an.

    Web aplikation 08.10.2026:
    - diese ist rein online basiert deswegen werden im normalfal keine lokalen daten gespeichert. es kann aber eine lokale copy gespeicht werden ohne direkte verbindung zu web version. Sozusagen als lokales Backup falls nötig.
    iPad-Ablage:
    - die ablage ist so das automatisch der letzte commit stand geseichert wird. der rest müsste manuel exportiert/gespeichert werden da es viel speicherpaltz benötigt jedoch ist der fokus auf online git verbindung. 

    Offene Punkte 08.10.2026:
    - Ipad wir in der ersten version gar nicht verfügbar sein.
    - ich werden eine genauere erklärung zu der ersten version machen und was zusätzlich später geplannt ist aber noch nicht implementiert werden muss. 
    - wenn man am Ipad arbeitet speichert man die dinge alle in eine Ipad branch ab und der wird dan später reviewed und übernommen.
    - zu den einheiten habe ich noch keine antwort.


    Nodes 07.10.26:
        - die bezeichnung nodes sollen nur im kontext von Geometrischen und parametrischen kontext verwendet werden. jedes zeichnerische tool 2d oder 3d hat parametrische eigenschaften und kann so teoretisch in nodes unterteilt werden. Nodes sollen eine möglchkeit biete die einzelnen elemente noch tiefgründeiger zu bearebiten und zu parametisieren. zb. eine wand könnte aus mehreren schichten bestehn und ist so ein mehrschichiges bauteil, dieses kann man ganzeinfach im wand tool einstellen. aber was ist wenn man einer der schichten wie zb die fassade geomerisch und optisch ganz anderst haben möchte. dies währe ein sehr grosser aufwand standartmässig in den tool einstellungen eizustelle jedoch könnte man in die node ansicht einer bestimmten wand wechseln und würde sehen welche nodes wie zusammenhängen um diese zu ergänzen und zu bearebeiten. so bleibt das tool für den normal gebrauch übersichtlich jedoch kann man wenn man möchte sehr tiefgründige konstuktionen erstellen.
        - die texchnische automation soll anderst benent werden. sie sind für organisation, Dokumentation und berechnungen zuständig. 