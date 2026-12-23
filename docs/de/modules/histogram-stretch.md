# Histogram Stretch

**Schritt:** Stretch

Hellt ein lineares Astrobild so auf, dass schwache Nebel sichtbar werden, ohne dass helle Sterne
ausbrennen.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Kanäle | Gekoppelt, Getrennt | Gekoppelt | **Gekoppelt** nutzt einen Satz Werte für alle Kanäle. **Getrennt** gibt Rot, Grün und Blau je eigene **Tiefen**, **Mitteltöne** und **Lichter**. Nur Farbbilder haben die Auswahl; ein Mono-Bild nutzt immer den gekoppelten Satz. Siehe [Gekoppelte und getrennte Kanäle](#gekoppelte-und-getrennte-kanale). |
| Tiefen | `0 … 1` | `0` | Alles bis zu diesem Wert wird schwarz. Höher stellen, um den Himmelshintergrund abzudunkeln. |
| Mitteltöne | `0,001 … 0,999` | `0,5` | Biegt die Kurve. Unter 0,5 hellt auf, über 0,5 dunkelt ab. Astrobilder brauchen meist sehr kleine Werte. |
| Lichter | `0 … 1` | `1` | Alles ab diesem Wert wird weiß. Muss größer als Tiefen sein. |

## Die Einstellungen

Wenn du im Werkzeugbereich auf **Histogram Stretch** klickst, öffnen sich seine Einstellungen unter dem Werkzeugbereich, in der linken Spalte. Von oben nach unten zeigen sie:

- das **Histogramm** des Bildes, das du streckst, eine Kurve pro Kanal (eine Kurve bei einem Mono-Bild, Rot, Grün und Blau bei einem Farbbild), mit einer Markierungslinie je Parameter: **Tiefen** und **Lichter** als durchgezogene Linien, **Mitteltöne** als gestrichelte Linie. Die Linien wandern mit, wenn du die Regler ziehst. Die y-Achse ist standardmäßig logarithmisch, siehe [Einstellungen](../guide/settings#histogram);
- die Auswahl **Kanäle** und die drei Parameter, jeweils mit Regler und Zahlenfeld;
- die Auswahl **Maske** (siehe [Masken](../guide/masks));
- **Zurücksetzen** und **Anwenden** unten. **Anwenden** übernimmt den Stretch in den Verlauf (<kbd>⌘</kbd><kbd>↩</kbd> / <kbd>Strg</kbd><kbd>Eingabe</kbd> wendet ebenfalls an), **Zurücksetzen** setzt die Werte zurück, ohne etwas anzuwenden. **Anwenden** setzt die Werte außerdem auf ihre Standardwerte zurück, du kannst das Ergebnis also immer wieder strecken, in kleinen Schritten.

Während du einen Regler bewegst, zeigt das Bild das Ergebnis als Live-Vorschau; **Vorher** und **Nachher** in der Kopfzeile der Einstellungen schalten zwischen dem Bild, wie es ist, und der Vorschau um. Der Info-Knopf öffnet diese Seite.

### Gekoppelte und getrennte Kanäle

**Kanäle** steht standardmäßig auf **Gekoppelt**: ein Satz **Tiefen**, **Mitteltöne** und **Lichter** für alle Kanäle, die
Farbbalance bleibt also, wie sie ist. Wähle bei einem Farbbild **Getrennt**, um zum Beispiel drei Kanäle, die auf
verschiedenen Pegeln beginnen, auf dasselbe Schwarz zu ziehen. Rot, Grün und Blau bekommen dann je eigene **Tiefen**, **Mitteltöne** und **Lichter**; die Markierungslinien im Histogramm haben die Farbe ihres Kanals. Ein Mono-Bild hat keine getrennten Kanäle; es ignoriert **Getrennt**.

Ein Bearbeitungsprojekt oder Verlauf aus der Zeit vor dieser Auswahl öffnet sich als **Gekoppelt** und ergibt dieselben Pixel.

## So funktioniert es

1. Die Werte werden auf den Bereich von Tiefen bis Lichter begrenzt und auf 0…1 umgerechnet. Bei getrennten Kanälen
   nutzt jeder Kanal seine eigenen drei Werte.
2. Das Ergebnis wird mit der Mitteltonkurve gebogen, einer rationalen Funktion, die auch als Schlicks
   Bias-Funktion bekannt ist (Graphics Gems IV, 1994). Sie bildet 0 auf 0, den Mitteltöne-Wert auf 0,5 und
   1 auf 1 ab:

```
f(m, x) = (m − 1) · x / ((2m − 1) · x − m)
```

## Tipps

- Lieber in mehreren kleinen Schritten strecken als in einem großen. Jeder Schritt steht im Verlauf und lässt sich zurücknehmen.
- Tiefen knapp links davon setzen, wo das Histogramm ansteigt. Zu viel Abschneiden zerstört schwaches Signal endgültig.
- Beginnen die drei Kanäle auf verschiedenen Pegeln, sodass der Hintergrund farbstichig aussieht, nutze **Getrennt** und setze
  in allen dreien dasselbe Schwarz.
