# Arcsinh Stretch

**Schritt:** Strecken

Hellt ein lineares Astrobild mit dem Areasinus hyperbolicus auf. Schwache Strukturen werden stark
angehoben, helle Sterne brennen weniger aus als bei einer einfachen Verstärkung, und bei Farbbildern
behalten die Sterne ihren Farbton.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Kanäle | Gekoppelt, Getrennt | Gekoppelt | **Gekoppelt** nutzt einen **Schwarzpunkt** für alle Kanäle. **Getrennt** gibt Rot, Grün und Blau je einen eigenen **Schwarzpunkt**; **Stretch** bleibt gemeinsam. Nur Farbbilder haben die Auswahl; ein Mono-Bild nutzt immer den gekoppelten **Schwarzpunkt**. |
| Schwarzpunkt | `0 … 1` | `0` | Alles bis zu diesem Wert wird schwarz. Höher stellen, um den Himmelshintergrund abzudunkeln. Muss kleiner als 1 sein. Im Histogramm erscheint eine Markierung. Bei **Getrennt** hat jeder Kanal einen. |
| Stretch | `1 … 1000` | `100` | Wie stark das Bild aufgehellt wird. Höhere Werte heben schwächeres Signal an und drücken den hellen Bereich stärker zusammen. Der Regler ist logarithmisch (Mitte ≈ 32); das Zahlenfeld nimmt den exakten Wert. |

## Das Stretch-Fenster

Solange Arcsinh Stretch geöffnet ist, öffnet sich neben dem Bild ein schwebendes Fenster namens **Stretch** und schließt sich
mit dem Modul wieder. Schließt du es mit dem Schließen-Knopf, bleibt es zu, bis du das Modul erneut öffnest (auf dem Mac: klicke die Kachel zweimal, der erste Klick schließt das Modul, der zweite öffnet es mit dem Fenster) oder es im Menü **Fenster** wählst. Unter Windows holt **Stretch-Fenster anzeigen** im Panel des Moduls es zurück. Es ist
dasselbe Fenster wie bei [Histogram Stretch](./histogram-stretch#das-stretch-fenster); die Einzelheiten zu Histogrammen,
Dreiecken und Zoom stehen dort. Bei Arcsinh Stretch zeigt es:

- das **Ausgabe-Histogramm** der Live-Vorschau (dafür muss die **Live-Vorschau** an sein) und das **Eingangs-Histogramm**
  mit der darübergelegten Arcsinh-Kurve und einer Markierungslinie am **Schwarzpunkt**;
- ein **Dreieck** für den **Schwarzpunkt**. Ziehe es, oder fokussiere es und drücke <kbd>←</kbd> / <kbd>→</kbd> (0,0005) oder
  <kbd>⇧</kbd> mit einer Pfeiltaste (unter Windows <kbd>Umschalt</kbd>, 0,01); mit VoiceOver ist es ein einstellbares Element (Schritte von 0,005);
- die **Zoom**-Bedienung: Scrollen vergrößert die x-Achse von 1:1 bis 128:1, <kbd>⌥</kbd> und Scrollen die y-Achse bis 100:1,
  **1:1** setzt zurück. Vergrößert hat das Eingangs-Histogramm 65 536 Stufen, sodass du den **Schwarzpunkt** genau setzen
  kannst;
- die Zeile **Schwarzpunkt** mit **Autozero** und der Zahl der abgeschnittenen Werte;
- **Zurücksetzen** und **Anwenden**: **Anwenden** übernimmt den Stretch in den Verlauf und setzt das Fenster auf seine Standardwerte zurück, du kannst das Ergebnis also erneut strecken. Das Panel des Moduls hat keine eigenen Regler.

**Autozero** setzt den **Schwarzpunkt** auf den kleinsten Wert des Kanals, so eng wie möglich, ohne etwas abzuschneiden.
**Abgeschnitten n · p %** zählt die Werte unter dem **Schwarzpunkt** am vollen Bild und ihren Anteil am Kanal.

### Gekoppelte und getrennte Kanäle

**Kanäle** steht standardmäßig auf **Gekoppelt**. Wähle bei einem Farbbild **Getrennt**, um Rot, Grün und Blau je einen eigenen
**Schwarzpunkt** zu geben, zum Beispiel wenn die drei Kanäle auf verschiedenen Pegeln beginnen und der Hintergrund
farbstichig aussieht. Getrennt sind nur die Schwarzpunkte. **Stretch** bleibt ein Wert für alle Kanäle: Die Streckung läuft
über die Helligkeit jedes Pixels und wendet einen Faktor auf alle drei Kanäle an, das erhält die Verhältnisse zwischen ihnen
und damit die Farbe der Sterne. Getrennte Stretch-Werte würden diese Verhältnisse ändern und die Sternfarben verschieben.

Die Kanalwahl lautet **RGB/K · R · G · B**: **RGB/K** ist **Gekoppelt**; **R**, **G** und **B** sind **Getrennt** und bestimmen den
Kanal, dessen **Schwarzpunkt** du bearbeitest. Wechselst du zum ersten Mal zu **Getrennt**, starten alle drei Kanäle mit dem gekoppelten
**Schwarzpunkt**; der gekoppelte Wert bleibt erhalten, du kannst also zu **RGB/K** zurück. Wechselst du erneut zu **Getrennt**,
bleiben die je Kanal gesetzten Schwarzpunkte erhalten. Das Eingangs-Histogramm und die
Kurve zeigen diesen Kanal; die Kurve bei **RGB/K** ist die der Helligkeit. Ein Mono-Bild hat keine Kanalwahl. Bei **RGB/K**
eines Farbbildes schaltet **Autozero** auf **Getrennt** und setzt alle drei Schwarzpunkte; die Zahl der abgeschnittenen Werte
addiert die drei Kanäle (**Abgeschnitten (R+G+B) …**), der Prozentwert bleibt auf einen Kanal bezogen und kann deshalb 300 %
erreichen.

Ein Bearbeitungsprojekt oder Verlauf aus der Zeit vor dieser Auswahl öffnet sich als **Gekoppelt** und ergibt dieselben Pixel.

**Unter Windows:** Das Stretch-Fenster gehört zum Hauptfenster: Es bleibt vor ihm und verschwindet mit ihm beim Minimieren und hat keinen Taskleistenknopf, statt über anderen Apps zu schweben. Zum Zoomen in y hältst du <kbd>Alt</kbd> statt <kbd>⌥</kbd>, und <kbd>Strg</kbd><kbd>Eingabe</kbd> wendet an.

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
  ansteigt, oder die Kante von **Autozero** finden lassen. Zu viel Abschneiden zerstört schwaches Signal endgültig; die Zahl
  der abgeschnittenen Werte zeigt, wie viel.
- Lieber in mehreren kleinen Schritten strecken als in einem großen. Jeder Schritt steht im Verlauf und lässt sich zurücknehmen.
