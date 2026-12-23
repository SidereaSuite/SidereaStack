# Zuschneiden

**Schritt:** Linear

Schneidet Ränder vom Bild ab. Du gibst für jede Seite eine Zahl von Pixeln an, alles außerhalb wird entfernt.
Damit entfernst du Stacking-Ränder, setzt einen Bildausschnitt oder lässt eine Ecke mit einem Fehler weg.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Format | Frei, 1:1, 2:3, 3:4 | Frei | Die Form des Rechtecks, das du auf dem Bild aufziehst. **Frei** hat keine feste Form. Es ändert nicht, was **Anwenden** schneidet: das sind immer die vier Ränder. |
| Oben | 0…10000 px | 0 | Zeilen, die oben entfernt werden. |
| Unten | 0…10000 px | 0 | Zeilen, die unten entfernt werden. |
| Links | 0…10000 px | 0 | Spalten, die links entfernt werden. |
| Rechts | 0…10000 px | 0 | Spalten, die rechts entfernt werden. |

Stehen alle Ränder auf 0, bleibt das Bild unverändert. Lassen die Ränder nichts vom Bild
übrig, zeigt das Modul eine Fehlermeldung statt eines Ergebnisses.

## Rechteck auf dem Bild aufziehen

Du musst die Ränder nicht tippen: Zieh mit der Maus über das Bild, um den Bereich aufzuziehen, den du behalten willst. Der Rest wird abgedunkelt, und eine Plakette zeigt die Größe des Rechtecks in Pixeln. Danach änderst du es so, wie du ein Fenster in der Größe änderst:

- Zieh eine **Kante**, um nur diese Seite zu verschieben, eine **Ecke**, um zwei Seiten zugleich zu verschieben.
- Zieh **im Rechteck**, um es als Ganzes zu verschieben.
- Zieh **außerhalb**, um ein neues aufzuziehen.

Ein kleines **Kreuz** markiert die Mitte des Rechtecks, damit du ein Objekt genau mittig setzen kannst; es folgt dem Rechteck beim Aufziehen, Ändern und beim Wechsel des Formats und ist nur eine Hilfe: **Anwenden** schneidet weiter nach den vier Kanten.

Zwei senkrechte und zwei waagerechte Linien teilen das Rechteck in 3 × 3 gleiche Felder, die Drittelregel, als Hilfe beim Gestalten des Ausschnitts; sie folgen dem Rechteck wie das Kreuz und sind ebenfalls nur eine Hilfe.

Wähle ein **Format** (1:1, 2:3 oder 3:4), damit das Rechteck beim Aufziehen und Ändern in dieser Form bleibt. Das Format gilt nur für das, was du aufziehst: mit der Wahl entsteht kein Rechteck, du ziehst es weiter selbst auf. Ist schon eins da, formt das Umschalten es um seine Mitte herum auf etwa dieselbe Fläche um, du kannst also 1:1, 2:3 und 3:4 nacheinander ausprobieren. Das Rechteck liegt oder steht, wie du es aufziehst: zieh höher als breit, und 2:3 steht. Eine Kante zu ziehen lässt die andere Seite gleichmäßig um ihre Mitte wachsen, eine Ecke hält die gegenüberliegende fest. Bei **Frei** ist nichts festgelegt. Einen Rand zu tippen folgt dem Format nicht.

Die vier Felder folgen dem Rechteck, und wenn du einen Rand tippst, wandert das Rechteck mit. **Anwenden** schneidet es aus. Solange das Rechteck offen ist, zeigt das Fenster das ganze Bild darunter, nicht die Live-Vorschau des Schnitts. Scrollen und Zoomen mit zwei Fingern bewegen und zoomen weiter das Bild; die Maus zeichnet, statt zu verschieben. Das Rechteck bleibt im Bild und hat mindestens 8 Pixel Seitenlänge. Nach **Anwenden** gehen die Ränder auf 0 zurück.

## So funktioniert es

Das Ergebnis behält die Pixel innerhalb des Rechtecks, das die Ränder übrig lassen. Mono- und Farbbilder werden
gleich zugeschnitten; die Dateiinformationen (Belichtungszeit, Filter usw.) bleiben erhalten.

Verschiebt sich die obere linke Ecke um eine ungerade Zahl von Pixeln, wandert bei einem Bild ohne Debayer das
Bayer-Muster mit. Siderea Stack passt das Muster an, Debayer liefert nach dem Zuschneiden also weiterhin die richtigen
Farben.

## Tipps

- Schneide nach dem Stacken zu: gestackte Bilder haben oft ausgefranste, dunklere oder leere Ränder.
- Um ausgefranste Ränder zu entfernen, zieh das Rechteck knapp innerhalb der Daten auf.
- Die Live-Vorschau arbeitet mit einer verkleinerten Kopie des Bildes; die Ränder werden passend umgerechnet,
  die Vorschau zeigt also denselben Ausschnitt, den **Anwenden** abschneidet.
