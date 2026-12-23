# Kurven

**Schritt:** Stretch

Eine frei formbare Tonwertkurve für den Kontrast des Bildes. Sie beginnt als sanfte S-Kurve: Die Schatten werden etwas
dunkler, die Lichter etwas heller, und ein Punkt dazwischen, der **Drehpunkt**, bleibt, wo er ist. So steigt der Kontrast
des Objekts, ohne dass der Himmel absackt. Nutze das Modul nach dem Stretchen.

## Parameter

| Parameter | Auswahl | Standard | Wirkung |
|-----------|---------|----------|---------|
| Wirkung | Helligkeit, RGB, Einzelkanäle | Helligkeit | Worauf die Kurve wirkt. **Helligkeit** verbiegt die Helligkeit jedes Pixels und behält dessen Farbe. **RGB** wendet eine Kurve auf Rot, Grün und Blau gleich an. **Einzelkanäle** gibt Rot, Grün und Blau je eine eigene Kurve. Ein Mono-Bild hat nur eine Kurve, die Auswahl bleibt dort ohne Wirkung. |
| Kurve | der Kurveneditor | sanfte S-Kurve | Die Tonwertkurve, die du im Kurveneditor darunter formst. |

Eine Kurve hat 2 bis 16 Punkte mit je einem Eingang und einem Ausgang zwischen 0 und 1. Die Eingänge steigen von Punkt zu
Punkt. Erster und letzter Punkt beginnen bei 0 und 1 und lassen sich verschieben: Damit legst du Schwarz- und Weißpunkt fest.

## Die Einstellungen

Wenn du im Werkzeugbereich auf **Kurven** klickst, öffnen sich seine Einstellungen unter dem Werkzeugbereich, in der linken Spalte: die Wahl **Wirkung**, der Kurveneditor, die Auswahl **Maske** sowie **Zurücksetzen** und **Anwenden** unten. Das Bild zeigt eine Live-Vorschau, während du einen Punkt ziehst; **Vorher** und **Nachher** in der Kopfzeile der Einstellungen schalten zwischen dem Bild, wie es ist, und der Vorschau um. **Anwenden** (<kbd>⌘</kbd><kbd>↩</kbd> / <kbd>Strg</kbd><kbd>Eingabe</kbd>) übernimmt die Kurve in den Verlauf und setzt die Kurve auf die sanfte S-Kurve zurück, du kannst das Ergebnis also erneut formen; **Zurücksetzen** setzt sie zurück, ohne etwas anzuwenden.

## Der Kurveneditor

Die Fläche ist quadratisch: Der Eingang (der Wert im Bild) läuft unten entlang, der Ausgang (der Wert nach dem Modul) an der Seite
nach oben. Die gestrichelte Diagonale ist der Bezug für „keine Änderung“. Bei **Einzelkanälen** wählst du über der Fläche Rot, Grün oder Blau, und jede Kurve hat die Farbe
ihres Kanals.

![Der Kurveneditor des Moduls Kurven: die Kurve mit ihren Punkten, der Drehpunkt als senkrechte Linie und die Schaltflächen Leicht, Mittel, Stark, Drehpunkt neu bestimmen und Kurve zurücksetzen](/images/curves-editor.png)

- **Punkt setzen:** auf die Kurve klicken. Bis zu 16 Punkte passen.
- **Punkt verschieben:** ziehen. Ein Punkt lässt sich nicht über seinen Nachbarn ziehen, die Kurve kehrt also nie um.
- **Punkt löschen:** doppelklicken, oder mit <kbd>Tab</kbd> fokussieren und <kbd>Entf</kbd> oder <kbd>⌫</kbd> drücken. Zwei Punkte bleiben immer.
- **Schwarz- und Weißpunkt:** den ersten oder letzten Punkt nach rechts oder links ziehen. Alles dahinter bekommt dessen Ausgang.
- **Tastatur:** <kbd>Tab</kbd> springt von Punkt zu Punkt, die Pfeiltasten bewegen den Punkt um 1 %, mit <kbd>Umschalt</kbd> um 10 %.
  Jeder Punkt hat für Screenreader eine Beschriftung mit Eingang und Ausgang.
- Der **Drehpunkt** ist durch eine senkrechte Linie markiert. **Drehpunkt neu bestimmen**
  misst ihn am Bild neu und baut die Kurve als sanfte S-Kurve um ihn herum auf.
- **Leicht**, **Mittel** und **Stark** ersetzen die Kurve durch eine S-Kurve dieser Stärke um den Drehpunkt. **Kurve zurücksetzen**
  setzt die bearbeitete Kurve auf die gerade Linie zurück.

Die Vorschau folgt, während du ziehst, wie bei den Reglern anderer Module.

## So funktioniert es

Zwischen zwei Punkten ist die Kurve ein glatter kubischer Verlauf, der so gewählt ist, dass er nie über oder unter den
Werten dieser beiden Punkte liegt (monotone stückweise kubische Interpolation, siehe Quellen). Die Kurve erzeugt also
keine Helligkeitsumkehr und keine Werte außerhalb von 0…1, egal wie eng zwei Punkte stehen.

**Helligkeit** arbeitet mit der Luminanz eines Pixels

```
L = 0,2126 R + 0,7152 G + 0,0722 B
```

Die Kurve liefert die neue Helligkeit *f*(*L*), und die drei Kanäle werden mit demselben Faktor *f*(*L*) / *L*
multipliziert. Die Verhältnisse zwischen den Kanälen und damit die Farbe bleiben. Ein fast schwarzes Pixel hat keine
Farbe, die sich erhalten ließe, und wird stattdessen das Grau *f*(*L*).

Der **Drehpunkt** ist der Eingangswert, um den sich die S-Kurve dreht. Er gehört knapp über den Hintergrund des Bildes:
Der automatische Drehpunkt ist der Median der Helligkeit plus das Dreifache der robusten Streuung (1,4826 × MAD), dasselbe
Maß wie bei den Hintergrund-Modulen. Die Vorgaben behalten den Drehpunkt und ändern nur die Stärke.

Eingangswerte unter 0 oder über 1 gelten als 0 oder 1. Ein Pixel ohne Wert bleibt ohne Wert. Eine gerade Linie von
(0, 0) nach (1, 1) lässt das Bild genau so, wie es war. Wie bei jedem Modul lässt sich der Schritt mit der Maske
eingrenzen.

## Quellen

- F. N. Fritsch, R. E. Carlson, „Monotone Piecewise Cubic Interpolation“, *SIAM Journal on Numerical Analysis* 17 (2),
  238–246, 1980.
- ITU-R Recommendation BT.709 (die Luminanzgewichte).
