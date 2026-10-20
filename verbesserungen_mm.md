## Noch Offen:


Verbesserungen UI:

- Live-Anzeige beim Zeichnen. Die Statusleiste zeigt nur x/y. Es fehlen Länge und Winkel der Wand, die man gerade zieht, direkt am Zeiger oder in der Statusleiste, dazu ein Feld zum Eintippen eines Werts.

- Sichtbarer Fang. Der Fang auf Wandenden (10 px) zeigt laut Code keine Markierung. In anderen CAD-Programmen erscheinen am Zeiger ein Symbol und ein Hinweistext („Endpunkt", „Mitte"). Ohne das weiß man nicht, wo der Punkt landet. Dazu gehört ein Schalter für den Fang in der Leiste.

- Einrasten: Beim Zeichnen, Verschieben und Ecke-Verschieben rastet die Richtung auf 0°, 90°, 180° und 270° ein, wenn der Zeiger innerhalb weniger Grad davon liegt. Ohne Winkelangabe wären das etwa 5°.
Weiter drehen: Zieht man den Zeiger weiter weg vom Winkel, löst sich der Fang wieder, und die Wand folgt frei dem Zeiger. Das entspricht deinem „außer man dreht es weiter".
Sichtbar machen: Solange der Fang aktiv ist, erscheint eine Hilfslinie und ein Hinweis („90°"). Ohne diese Rückmeldung merkt man das Einrasten nicht.
Bezug: Der Winkel bezieht sich auf die Achsen des Plans und zusätzlich auf vorhandene Wände. Eine neue Wand rastet also auch parallel oder rechtwinklig zu einer bestehenden Wand ein. Das zweite ist in der Praxis oft wichtiger als die Achsen.
Zum Abschalten: Eine Taste (zum Beispiel Alt gedrückt halten) hebt den Fang zeitweise auf, außerdem ein Schalter dafür in der Leiste.

- Panels ein- und ausblenden. Das linke Panel ist leer und nimmt 240 px weg. Das Ein- und Ausblenden beider Seitenpanels (oben rechts, wie in VS Code) kommt mit M4L und sollte vor allem anderen kommen.

- Design
Ein reduziertes Farbkonzept: Weiß und tiefes Schwarzgrau als Basis, Orange nur als Akzent für Auswahl und Aktives. Das deckt sich mit deinem Wunsch nach Orange und Weiß.
Eine einzige Linienstärke von 1 px und weniger Flächenfarben. Trennung durch Linien statt durch graue Kästen.
Eine eigene, klare Schrift statt Segoe UI, plus gleichmäßige Abstände auf einem festen 4-px-Raster.
Kleine, einheitliche Linien-Icons statt Textknöpfen in der Werkzeugleiste.

- Navigation. Verschieben geht nur mit der mittleren Maustaste, und „Alles zeigen" passiert nur beim Öffnen. Es braucht einen Knopf oder eine Taste für „Alles zeigen" und Verschieben per Leertaste+Ziehen oder Trackpad. Außerdem helfen eine Maßstabs- oder Zoom-Anzeige und ein Raster, das mitzoomt.




- Werkzeugleiste. Aktuell sind Auswahl und Wand zusammen mit allen Aktionen als Textknöpfe in einer Reihe in der Topbar. Das wird mit jedem Werkzeug unübersichtlich. Besser ist eine eigene Werkzeugleiste mit Symbolen und Tooltips, die den Kurzbefehl nennen („Wand (W)"). Das steht auch auf deiner Liste („Taskleiste anpassen").

- Infobox mit den Werten des Bauteils. Ausgewählt wird nur eine ID in der Statusleiste. Dicke, Höhe und Bezugsseite sieht man nirgends und ändert sie auch nicht. Eine schmale Leiste wie in ArchiCAD (Topbar oder Statusleiste) löst das. Sie ist in der ui-README schon beschlossen, aber noch nicht gebaut.

- Rechtsklick-Menü am Bauteil. Löschen, Bezugsseite, Eigenschaften. Heute gibt es dafür nur die Topbar. Rechtsklick ist in jedem CAD das erwartete Muster.

- Rückgängig-Verlauf als Liste. Der Verlauf hat bis zu 100 benannte Schritte („Wand anlegen", „Verschieben"). Ein kleines Ausklappmenü am Rückgängig-Knopf zeigt sie und erlaubt den Sprung zu einem Schritt. nur Lokal die letzten Schritte dokumentieren (hat nichts mit Git zu tun).

- Storey-Wechsler im Plan. Eine kleine Liste am Rand zum schnellen Wechseln des Geschosses, statt nur über die Tabs oben. Dazu eine Darstellung des Geschosses darunter in blasser Farbe („Durchscheinen"), wie in ArchiCAD. Ohne sie zeichnet man blind über dem Erdgeschoss.

- Linienstärken-Anzeige umschalten. Ein Schalter für „dünn/echte Stärke" wie in ArchiCAD. Beim Zeichnen sind einheitliche dünne Linien übersichtlicher, später braucht man die echte Wandstärke.




- Beliebige Messpunkte: Man klickt zwei Punkte und bekommt Abstand, Winkel sowie die Differenz in x und y. Die Punkte rasten auf Wandenden, Kanten, Bezugslinien, Mitten und Schnittpunkten ein.
Bezüge wählbar: Gemessen wird wahlweise an der Bezugslinie, an der Innen- oder Außenkante oder an der Mitte. Bei Wänden gibt es dafür schon die Bezugsseite (links, Mitte, rechts). Man sieht beim Messen, an welchem Bezug der Wert hängt.
Direkt am bestehenden Bauteil: Ein Klick auf eine Wand zeigt Länge, Dicke, Höhe, Fläche und Lage. Ein Klick auf zwei Wände zeigt Abstand und Winkel zwischen ihnen. Das ist das, was „nachmessen" im Alltag heißt.
Anzeige: Das Maß erscheint im Plan als temporäre Maßlinie mit Wert und in der Statusleiste. Es gehört nicht zum Projekt, wird nicht gespeichert und ist kein Undo-Schritt. Ein Klick auf den Wert kopiert ihn.
Mehrere Messungen bleiben stehen, bis man sie mit Escape verwirft. Ein Schalter überführt eine Messung in eine echte, gespeicherte Bemaßung. Die gehört zu M13, die Messung selbst nicht.

- Befehlsleiste oder Suche (Strg+K) zum Finden von Werkzeugen und Aktionen. Die ui-README schließt eine Befehlspalette bisher aus. Wenn die Topbar voller wird, wäre das ein Ersatz für lange Knopfreihen. Die Entscheidung läge bei euch.

- Rechnen im Feld („3,2 + 0,3"). Eine Kleinigkeit, die in Fusion und Revit sehr geschätzt wird.

- Im 3D arbeiten (groß, nicht geplant). Hier muss man Mausposition in 3D auf eine Zeichenebene projizieren. Der Fang braucht 3D-Punkte, und für das Auswählen müssen Flächen, Kanten und Ecken getroffen werden. Verschieben und Ecke ziehen brauchen Hilfsebenen. Das ist ein eigenes Vorhaben. Ich würde mit Wänden zeichnen und auswählen auf der Grundebene des aktiven Storeys beginnen. Der Rest käme später. Ist zum Teil auch nicht UI-Sache.




