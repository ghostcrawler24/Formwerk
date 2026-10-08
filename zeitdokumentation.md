# Zeitdokumentation Formwerk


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

Zum Schluss habe ich mir einen Überblick über alle Zeichenwerkzeuge verschafft und angefangen, den Umfang der ersten Version für die BMA festzuhalten. Das ist noch nicht committet.

Commits: 10:13 und 12:23


## 06.10.2026

Zeitaufwand: ca. 4 h

Ich habe die lange Projektbeschreibung in einzelne, übersichtliche Bereiche aufgeteilt: Zeichenwerkzeuge (pro Werkzeug eine Seite), Speichern, Git, Nodes, Software-Architektur, Oberfläche und eine Liste der Fachbegriffe. Danach kamen die Diagramme als Bilder dazu.

Commits: 09:48 und 11:47


## 03.10.2026

Zeitaufwand: ca. 2,5 h

Start des neuen Repos. Ich habe den Projektüberblick aus dem alten Projekt „CAD Agent“ und die Vorlage für die Oberfläche übernommen.

Commit: 14:34
