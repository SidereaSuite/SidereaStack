# Zuschneiden

**Schritt:** Linear

Schneidet Ränder vom Bild ab. Du gibst für jede Seite eine Zahl von Pixeln an, alles außerhalb wird entfernt.
Damit entfernst du Stacking-Ränder, setzt einen Bildausschnitt oder lässt eine Ecke mit einem Fehler weg.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Format | Frei, 1:1, 2:3, 3:4 | Frei | Die Form eines Rechtecks, das auf dem Bild aufgezogen wird. Dieses Fenster zieht kein Rechteck auf, die Wahl ändert also nichts: **Anwenden** schneidet immer die vier Ränder. |
| Oben | 0…10000 px | 0 | Zeilen, die oben entfernt werden. |
| Unten | 0…10000 px | 0 | Zeilen, die unten entfernt werden. |
| Links | 0…10000 px | 0 | Spalten, die links entfernt werden. |
| Rechts | 0…10000 px | 0 | Spalten, die rechts entfernt werden. |

Stehen alle Ränder auf 0, bleibt das Bild unverändert. Lassen die Ränder nichts vom Bild
übrig, zeigt das Modul eine Fehlermeldung statt eines Ergebnisses.

## Ränder einstellen

Stell die vier Ränder in den Einstellungen ein. Die Live-Vorschau zeigt das Bild mit abgeschnittenen Rändern, du siehst also, was **Anwenden** ergibt. Nach **Anwenden** gehen die Ränder auf 0 zurück.

## So funktioniert es

Das Ergebnis behält die Pixel innerhalb des Rechtecks, das die Ränder übrig lassen. Mono- und Farbbilder werden
gleich zugeschnitten; die Dateiinformationen (Belichtungszeit, Filter usw.) bleiben erhalten.

Verschiebt sich die obere linke Ecke um eine ungerade Zahl von Pixeln, wandert bei einem Bild ohne Debayer das
Bayer-Muster mit. Siderea Stack passt das Muster an, Debayer liefert nach dem Zuschneiden also weiterhin die richtigen
Farben.

## Tipps

- Schneide nach dem Stacken zu: gestackte Bilder haben oft ausgefranste, dunklere oder leere Ränder.
- Um ausgefranste Ränder zu entfernen, stell die Ränder knapp innerhalb der Daten ein.
- Die Live-Vorschau arbeitet mit einer verkleinerten Kopie des Bildes; die Ränder werden passend umgerechnet,
  die Vorschau zeigt also denselben Ausschnitt, den **Anwenden** abschneidet.
