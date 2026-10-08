
# Noch Offen:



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








# verbessert: 



    Nodes 07.10.26:
        - die bezeichnung nodes sollen nur im kontext von Geometrischen und parametrischen kontext verwendet werden. jedes zeichnerische tool 2d oder 3d hat parametrische eigenschaften und kann so teoretisch in nodes unterteilt werden. Nodes sollen eine möglchkeit biete die einzelnen elemente noch tiefgründeiger zu bearebiten und zu parametisieren. zb. eine wand könnte aus mehreren schichten bestehn und ist so ein mehrschichiges bauteil, dieses kann man ganzeinfach im wand tool einstellen. aber was ist wenn man einer der schichten wie zb die fassade geomerisch und optisch ganz anderst haben möchte. dies währe ein sehr grosser aufwand standartmässig in den tool einstellungen eizustelle jedoch könnte man in die node ansicht einer bestimmten wand wechseln und würde sehen welche nodes wie zusammenhängen um diese zu ergänzen und zu bearebeiten. so bleibt das tool für den normal gebrauch übersichtlich jedoch kann man wenn man möchte sehr tiefgründige konstuktionen erstellen.
        - die texchnische automation soll anderst benent werden. sie sind für organisation, Dokumentation und berechnungen zuständig. 