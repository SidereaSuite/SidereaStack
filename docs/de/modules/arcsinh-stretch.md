# Arcsinh Stretch

**Schritt:** Stretch

Hellt ein lineares Astrobild mit dem Areasinus hyperbolicus auf. Schwache Strukturen werden stark
angehoben, helle Sterne brennen weniger aus als bei einer einfachen Verstärkung, und bei Farbbildern
behalten die Sterne ihren Farbton.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Kanäle | Gekoppelt, Getrennt | Gekoppelt | **Gekoppelt** nutzt einen **Schwarzpunkt** für alle Kanäle. **Getrennt** gibt Rot, Grün und Blau je einen eigenen **Schwarzpunkt**; **Stretch** bleibt gemeinsam. Nur Farbbilder haben die Auswahl; ein Mono-Bild nutzt immer den gekoppelten **Schwarzpunkt**. |
| Schwarzpunkt | `0 … 1` | `0` | Alles bis zu diesem Wert wird schwarz. Höher stellen, um den Himmelshintergrund abzudunkeln. Muss kleiner als 1 sein. Im Histogramm erscheint eine Markierung. Bei **Getrennt** hat jeder Kanal einen. |
| Stretch | `1 … 1000` | `100` | Wie stark das Bild aufgehellt wird. Höhere Werte heben schwächeres Signal an und drücken den hellen Bereich stärker zusammen. Der Regler ist logarithmisch (Mitte ≈ 32); das Zahlenfeld nimmt den exakten Wert. |

## Die Einstellungen

Wenn du im Werkzeugbereich auf **Arcsinh Stretch** klickst, öffnen sich seine Einstellungen unter dem Werkzeugbereich, in der linken Spalte. Sie sehen aus und funktionieren wie die von [Histogram Stretch](./histogram-stretch#die-einstellungen): das **Histogramm** deines Bildes mit einer Markierungslinie am **Schwarzpunkt**, die Auswahl **Kanäle**, **Schwarzpunkt** und **Stretch** mit je einem Regler und einem Zahlenfeld, die Auswahl **Maske** sowie **Zurücksetzen** und **Anwenden** unten. Das Bild zeigt eine Live-Vorschau, während du einen Regler bewegst; **Vorher** und **Nachher** schalten zwischen dem Bild, wie es ist, und der Vorschau um. **Anwenden** übernimmt den Stretch in den Verlauf (<kbd>⌘</kbd><kbd>↩</kbd> / <kbd>Strg</kbd><kbd>Eingabe</kbd>) und setzt die Werte auf ihre Standardwerte zurück, du kannst das Ergebnis also erneut strecken.

### Gekoppelte und getrennte Kanäle

**Kanäle** steht standardmäßig auf **Gekoppelt**. Wähle bei einem Farbbild **Getrennt**, um Rot, Grün und Blau je einen eigenen
**Schwarzpunkt** zu geben, zum Beispiel wenn die drei Kanäle auf verschiedenen Pegeln beginnen und der Hintergrund
farbstichig aussieht. Getrennt sind nur die Schwarzpunkte. **Stretch** bleibt ein Wert für alle Kanäle: Die Streckung läuft
über die Helligkeit jedes Pixels und wendet einen Faktor auf alle drei Kanäle an, das erhält die Verhältnisse zwischen ihnen
und damit die Farbe der Sterne. Getrennte Stretch-Werte würden diese Verhältnisse ändern und die Sternfarben verschieben. Ein Mono-Bild hat keine getrennten Kanäle; es ignoriert **Getrennt**.

Ein Bearbeitungsprojekt oder Verlauf aus der Zeit vor dieser Auswahl öffnet sich als **Gekoppelt** und ergibt dieselben Pixel.

## So funktioniert es

1. Der Schwarzpunkt wird abgezogen und der Rest auf 0…1 umgerechnet: `x = max(v − Schwarzpunkt, 0) / (1 − Schwarzpunkt)`.
   Bei getrennten Kanälen zieht jeder Kanal zuerst seinen eigenen Schwarzpunkt ab, und ein gemeinsamer Maßstab
   `1 / (1 − größter Schwarzpunkt)` gilt für alle drei, sodass die Kanäle die Verhältnisse ihrer hintergrundbereinigten Werte behalten.
2. **Mono-Bilder** werden mit der Arcsinh-Kurve abgebildet, die nahe Schwarz fast linear und zu Weiß hin
   logarithmisch verläuft. Sie bildet 0 auf 0 und 1 auf 1 ab (β ist der Stretch-Wert):

```
y = asinh(β · x) / asinh(β)
```

3. **Farbbilder** werden über ihre Helligkeit `I` gestreckt, den Mittelwert der drei Kanäle. Alle drei
   Kanäle werden mit demselben Faktor multipliziert, so bleiben ihre Verhältnisse und damit der Farbton
   erhalten:

```
k = asinh(β · I) / (asinh(β) · I)
R' = k · R    G' = k · G    B' = k · B
```

   Würde ein Kanal über 1 landen, werden alle drei Kanäle durch den größten geteilt, statt jeden einzeln
   abzuschneiden. Einzelnes Abschneiden ließe helle Sterne weißlich werden und verschöbe ihre Farbe.

Das Verfahren folgt R. Lupton et al., „Preparing Red-Green-Blue Images from CCD Data", PASP 116, 133 (2004),
das auf R. Lupton, J. E. Gunn und A. S. Szalay, AJ 118, 1406 (1999) aufbaut.

## Wann es sich lohnt

- Statt des Moduls [Histogram Stretch](./histogram-stretch), wenn helle Sterne ausbrennen oder ihre Farbe verlieren.
- Mit dem Standardwert für Stretch beginnen und den Schwarzpunkt knapp links davon setzen, wo das Histogramm
  ansteigt. Zu viel Abschneiden zerstört schwaches Signal endgültig.
- Lieber in mehreren kleinen Schritten strecken als in einem großen. Jeder Schritt steht im Verlauf und lässt sich zurücknehmen.
