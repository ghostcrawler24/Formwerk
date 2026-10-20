# Zeitdokumentation Formwerk


## 13.10.2026

Zeitaufwand: ca. 10 h (10:00 bis 12:30, 15:10 bis 18:10 und 19:45 bis 00:30; KI-Chat und Sperre für die KI ca. 2,5 h, Pläne und Oberfläche ca. 3 h, Gestaltung und Parameter der Zeichenwerkzeuge ca. 4,5 h)

Am Morgen ging es um die KI:
- Die drei Modi sind genauer beschrieben. Im Ask Mode kann man zu allem Fragen stellen, zur Software wie zum Projekt. Im Approval Mode setzt die KI den Auftrag direkt im Modell um, die Änderungen sind hervorgehoben, bis man alle annimmt oder pro Eintrag entscheidet.
- Jedes Element hat einen AI Access: „free“ (Standard) oder „locked“. Ein gesperrtes Element darf die KI in keinem Modus ändern, auch nicht indirekt. Der Nutzer selbst kann es weiter bearbeiten. Das Schloss in der Bauteil-Liste ist genau diese Sperre.
- Im Chat lassen sich gezielt Geschosse, Elemente und einzelne Parameter referenzieren, zum Beispiel `#wall-001.height`. Was man gerade ausgewählt hat, kann man wie in VS Code direkt in den Chat übernehmen. Ohne Referenz bekommt die KI nur eine kompakte Übersicht des Modells, damit sie wenig Kontext braucht.
- PDFs, Fotos und Webseiten kann man an einen Auftrag hängen. Sie sind nur Kontext für die KI und kommen nicht ins Projekt.

Am Nachmittag (15:10 bis 18:10) habe ich die Pläne und die Oberfläche festgelegt:
- Pläne sind jetzt im MVP. Der Aufbau folgt ArchiCAD: Gezeichnet wird in der View, gespeicherte Ausschnitte (Saved Views) halten Ausschnitt, Maßstab und Darstellung fest, und diese werden auf Layouts mit Plankopf platziert. Plansets ordnen und nummerieren die Layouts.
- Ein neuer Planindex auf einem Layout erstellt einen Commit mit Git-Tag. So lässt sich jeder ausgegebene Planstand wiederherstellen. Layouts lassen sich als PDF, DWG und DXF exportieren, Plansets als einzelne oder zusammengefasste PDFs.
- Die Oberfläche hat eine feste Grundanordnung: links Navigator und Git, in der Mitte Tabs mit bis zu vier Split-Views, rechts der KI-Chat mit zuschaltbarer Bauteil-Liste. Per Snapping lässt sich alles umstellen. Parameter bearbeitet man wie in ArchiCAD im Einstellungsdialog. Der Flow Mode bleibt, sein Design wird noch überarbeitet.

Am Abend (19:45 bis 00:15) habe ich zuerst festgehalten, was bei der Gestaltung vermieden wird, zum Beispiel Milchglas, Glow-Effekte, Pillen-Buttons und die Schrift Inter. Ecken werden höchstens 8 px gerundet, 20 bis 50 % weniger als in VS Code.

Danach habe ich für alle Zeichenwerkzeuge aufgeschrieben, welche Parameter und Nodes sie haben: Wand, Decke, Deckenausschnitt, Fenster, Tür, Dach, Treppe, Freiform, Schraffur sowie Baustoffe und Oberflächen. Dazu habe ich die offenen Fragen beantwortet. Unter anderem:
- Im MVP gibt es als 3D-Werkzeuge Fenster, Tür, Wand, Decke, Deckenausschnitt, Dach, Treppe, Freiform und Objekt, dazu alle 2D-Werkzeuge.
- Wände und andere Elemente werden wie in ArchiCAD verknüpft: in einem Zug gezeichnet direkt, sonst durch Annähern an den Anschlusspunkt. Wegziehen löst die Verknüpfung.
- Verknüpfte Dachflächen passen sich gegenseitig an. Standardmäßig bleiben die Traufen fest, das ist pro Verknüpfung umstellbar.
- Im MVP hat ein Element nur eine Oberfläche für alle Seiten.
- Die Fragen zur Treppe sind noch offen.

Commits: 12:27, 19:53 und 20:20 (die Arbeit an den Werkzeug-Parametern ist noch nicht committet)


## 12.10.2026

Zeitaufwand: ca. 6 h (10:45 bis 13:10, 14:50 bis 16:20 und 18:45 bis 20:45; Node-Flow ca. 0,5 h, MVP in die Doku übernommen ca. 1 h, offene Fragen geklärt ca. 1 h, Architektur und Diagramme ca. 1,5 h, Node-Workflows und SVG-Diagramme ca. 2 h)

Zuerst habe ich den Node-Flow genauer beschrieben. Jedes Zeichenwerkzeug hat einen Haupt-Node mit seinen Grundeinstellungen. Daran hängen einfache Nodes, die für alle Werkzeuge gleich sind, zum Beispiel Extrude, Raster oder Boolean. Eine freie Form startet nur mit einem Grund-Node für Position und Geschoss. Für Wand, Decke, Fenster, Tür und Treppe habe ich festgehalten, welche Nodes dazugehören.

Danach habe ich den Umfang der ersten Version für die BMA in die Doku übernommen. Dafür gibt es eine neue Übersichtsseite. Die wichtigsten Änderungen:
- Git ist mit GitHub verbunden: Push, Pull, Merge und Issues, damit man an zwei Computern zusammenarbeiten kann.
- Treppe, Dach und Geländer kommen schon in die erste Version, die Treppe sogar mit Priorität.
- Decken können Aussparungen haben, Fenster brauchen Rahmen und Verglasung, Türen Aufschlagrichtung und Flügel.
- Ein neues Element „Freiform“ für alles, was zu keinem Werkzeug gehört.
- Importierte DWG-, DXF-, IFC- und OBJ-Dateien werden ins eigene Format umgewandelt; dieselben Formate gibt es auch beim Export.
- Elemente lassen sich beliebig tief verschachteln, zum Beispiel Wand, Fenster, Flügel, Beschlag.

Zum Schluss habe ich die offenen Fragen Schritt für Schritt geklärt. Unter anderem:
- Beim Merge wird pro Einstellung zusammengeführt, und nur echte Konflikte muss man selbst entscheiden.
- Wird eine Wand gelöscht, verschwindet alles mit, was darin sitzt.
- Ein Fenster, das nach einer Wandänderung nicht mehr passt, bleibt stehen und wird nur markiert.
- Einheiten sind wie in ArchiCAD frei einstellbar.
- Die Oberfläche lässt sich frei anordnen.
- Als Geometrie-Kern kommt OpenCascade zum Einsatz.

Wo diese Entscheidungen den alten Grundsatzentscheidungen (ADRs) widersprechen, werden die ADRs angepasst. Die README-Dateien heißen jetzt nach ihrem Ordner, damit man sie im Editor auseinanderhalten kann.

Am Nachmittag (14:50 bis 16:20) habe ich die Diagramme an die neuen Entscheidungen angepasst:
- Das Architektur-Diagramm zeigt jetzt farbig, was es schon gibt, was ins MVP kommt und was erst später folgt (Plugins, Web, iPad). Neu darin sind das Modul für Import und Export und die Verbindung zu GitHub.
- Für den Export gibt es ein neues Diagramm mit drei Ebenen: Projektmodell, neutrales Zwischenmodell und die einzelnen Formate. Der Geometrie-Kern OpenCascade ist eingetragen.
- Der Grund-Node der Freiform ist im Haupt-Node aufgegangen. Jedes Element beginnt jetzt mit einem Haupt-Node, bei der Freiform enthält er nur Position und Geschoss.
- Nodes lassen sich zu einer Gruppe zusammenfassen und zuklappen. Der Haupt-Node ist standardmäßig eine solche Gruppe.
- Als Beispiel gibt es eine Außenwand mit fünf Schichten, bei der die Fassade Holzlamellen bekommt und die Dämmung bei 30 cm von XPS auf Steinwolle wechselt.

Am Abend (18:45 bis 20:45) ging es um die Diagramme und die Node-Workflows:
- Alle Diagramme gibt es jetzt auch als SVG, damit sie beim Hineinzoomen lesbar bleiben. SVG- und PNG-Dateien liegen in eigenen Ordnern.
- Die Node-Diagramme sind getrennt: ein Überblick für den freien Node-Workflow (startet mit einer Freiform), einer für den Edit-Node-Workflow (startet mit einem gezeichneten Element) und ein genaues Element-Beispiel. Das alte Node-Flow-Diagramm ist weggefallen.
- Neuer Begriff „Ergänzungs-Node“: jeder Node, der nicht zum Haupt-Node gehört. Werkzeugspezifische Nodes gibt es nur in der Node-Ansicht eines Bauteils.
- Beide Node-Workflows werden live neu berechnet. Bisher sollte der freie Workflow nur auf Knopfdruck rechnen; der ADR dazu wird angepasst. Von Hand geänderte Ergebnisse werden weiterhin nicht überschrieben.
- Notizen für später: Pläne und Plansets halten das Modell in einer bestimmten Darstellung fest und werden mit Plankopf exportiert. Routinen kommen erst nach dem MVP.

Commits: 12:40, 12:58, 13:09, 13:19, 20:36 und 20:48


## 08.10.2026

Zeitaufwand: ca. 6 h (Nodes und Routinen ca. 1,5 h, Techstack und Architektur 3 h, Zeichenwerkzeuge und MVP ca. 1,5 h)

Am Morgen habe ich die Notizen vom Vortag zu den Nodes und Routinen in die Doku übernommen. Nodes gibt es jetzt nur noch für Geometrie und Parametrik, zum Beispiel um eine einzelne Schicht einer Wand anders zu gestalten. Was früher „technische Automation“ hieß, heißt jetzt Routinen und kümmert sich um Organisation, Dokumentation und Berechnungen.

Danach ging es um den Techstack und die Architektur. Tauri, React und Rust bleiben so. Neu festgelegt:
- Jeder Teil des Backends wird ein eigenes Modul, damit man später einzelne Teile umbauen kann, ohne den Rest anzufassen.
- Die Oberfläche bleibt vom Backend getrennt.
- Das Modell wird mit three.js im Fenster angezeigt, die Berechnung läuft in Rust.
- Unreal Engine 5 kommt nicht als Anzeige rein, sondern später als Export-Möglichkeit.
- Das Modell wird so aufgebaut, dass es sich in viele Formate exportieren lässt (IFC, DWG, DXF, 3D-Formate).
- Importierte Dateien kommen zuerst unverändert ins Projekt.

Zu den Plattformen: Zuerst kommt die Desktop-Version. Web und iPad folgen später, das iPad aber nicht in der ersten Version. Die Web-Version läuft komplett online. Auf dem iPad wird nur der letzte Stand gespeichert, und alles, was dort entsteht, landet in einem eigenen Branch, der später geprüft wird. Plugins gibt es vorerst nur auf dem Desktop.

Bei den Zeichnungsansichten übernehmen wir das Prinzip von ArchiCAD: Jedes Element hat einen Layer, Linien haben Stifte, Flächen haben Materialien. 2D-Ansichten (Grundriss, Schnitt, Ansicht) und 3D-Ansichten (Perspektive, Isometrie, Kamera) sind getrennt.

Zum Schluss habe ich mir einen Überblick über alle Zeichenwerkzeuge verschafft und angefangen, den Umfang der ersten Version für die BMA festzuhalten. Das steht vorerst nur in meinen Notizen und kommt am 12.10. in die Doku.

Commits: 10:13, 12:23 und 15:56


## 06.10.2026

Zeitaufwand: ca. 4 h

Ich habe die lange Projektbeschreibung in einzelne, übersichtliche Bereiche aufgeteilt: Zeichenwerkzeuge (pro Werkzeug eine Seite), Speichern, Git, Nodes, Software-Architektur, Oberfläche und eine Liste der Fachbegriffe. Danach kamen die Diagramme als Bilder dazu.

Commits: 09:48 und 11:47


## 03.10.2026

Zeitaufwand: ca. 2,5 h

Start des neuen Repos. Ich habe den Projektüberblick aus dem alten Projekt „CAD Agent“ und die Vorlage für die Oberfläche übernommen.

Commit: 14:34
