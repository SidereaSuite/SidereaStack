# Histogram Stretch

**Schritt:** Strecken

Hellt ein lineares Astrobild so auf, dass schwache Nebel sichtbar werden, ohne dass helle Sterne
ausbrennen.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Kanäle | Gekoppelt, Getrennt | Gekoppelt | **Gekoppelt** nutzt einen Satz Werte für alle Kanäle. **Getrennt** gibt Rot, Grün und Blau je eigene **Tiefen**, **Mitteltöne** und **Lichter**. Nur Farbbilder haben die Auswahl; ein Mono-Bild nutzt immer den gekoppelten Satz. Siehe [Gekoppelte und getrennte Kanäle](#gekoppelte-und-getrennte-kanale). |
| Tiefen | `0 … 1` | `0` | Alles bis zu diesem Wert wird schwarz. Höher stellen, um den Himmelshintergrund abzudunkeln. |
| Mitteltöne | `0,001 … 0,999` | `0,5` | Biegt die Kurve. Unter 0,5 hellt auf, über 0,5 dunkelt ab. Astrobilder brauchen meist sehr kleine Werte. |
| Lichter | `0 … 1` | `1` | Alles ab diesem Wert wird weiß. Muss größer als Tiefen sein. |

## Das Stretch-Fenster

Solange Histogram Stretch geöffnet ist, öffnet sich neben dem Bild ein schwebendes Fenster namens **Stretch** und schließt
sich mit dem Modul wieder. Ziehe es an die gewünschte Stelle und ändere seine Größe; Siderea Stack merkt sich den Platz. Schließt
du es mit dem Schließen-Knopf, bleibt es zu, bis du das Modul erneut öffnest (auf dem Mac: klicke die Kachel zweimal, der erste Klick schließt das Modul, der zweite öffnet es mit dem Fenster). Du kannst es auch im Menü **Fenster** öffnen. Unter Windows holt **Stretch-Fenster anzeigen** im Panel des Moduls es zurück. Es verschwindet, solange Siderea Stack im Hintergrund ist, bleibt also nie über anderen Apps, und schließt mit dem Hauptfenster. Von oben nach unten zeigt das Fenster:

- **Ausgabe-Histogramm:** das Histogramm der Live-Vorschau, du siehst das Ergebnis also vor dem Anwenden. Dafür muss die
  **Live-Vorschau** an sein; sonst fordert das Fenster dich auf, sie einzuschalten. Der Schalter **Live-Vorschau** in der
  Kopfzeile des Fensters schaltet sie ein und aus (dieselbe Einstellung wie der Augen-Knopf im Panel): Auf einem langsamen
  Rechner schaltest du sie aus, Dreiecke und Kurve folgen der Maus trotzdem, nur Bild und dieses Histogramm warten bis zum Anwenden.
- **Eingangs-Histogramm:** das Histogramm des Bildes, das du streckst, mit der darübergelegten Transferkurve (die
  Ausgabehelligkeit zu jeder Eingangshelligkeit) und einer Markierungslinie je Parameter. **LOG** / **LIN** schaltet die
  y-Achse um, wie im Panel.
- **Dreiecke** unter dem Histogramm, je eines für **Tiefen**, **Mitteltöne** und **Lichter**, darunter die Werteachse.
- Eine **Kanalwahl** und die **Zoom**-Bedienung.
- Die **Parameter** mit denselben Reglern wie im Panel, dazu **Autozero** und die Zahl der abgeschnittenen Werte.
- **Zurücksetzen** und **Anwenden** unten. **Anwenden** übernimmt den Stretch in den Verlauf und setzt das Fenster auf seine Standardwerte zurück, du kannst das Ergebnis also immer wieder strecken, in kleinen Schritten. **Zurücksetzen** setzt die Werte zurück, ohne etwas anzuwenden (<kbd>⌘</kbd><kbd>Return</kbd> wendet ebenfalls an).

Das Panel des Moduls links hat keine eigenen Regler: alles steckt in diesem Fenster.

### Dreiecke

Ziehe ein Dreieck, um seine Markierung zu verschieben; Bild und Parameterfeld folgen sofort. **Tiefen** und **Lichter**
behalten immer einen kleinen Abstand, die **Mitteltöne** wandern dazwischen. Klicke ein Dreieck an, um es zu fokussieren,
und verschiebe es dann mit <kbd>←</kbd> und <kbd>→</kbd> um 0,0005 oder mit <kbd>⇧</kbd> und einer Pfeiltaste (unter Windows
<kbd>Umschalt</kbd>) um 0,01. Mit VoiceOver ist jedes Dreieck ein einstellbares Element: Wische nach oben oder unten, um
seinen Wert in Schritten von 0,005 zu ändern.

### Zoom

Schwaches Signal liegt sehr nah an Schwarz, deshalb lassen sich die Diagramme vergrößern:

- Scrolle mit dem Rad, um die x-Achse um den Mauszeiger zu vergrößern, von 1:1 bis 128:1. Halte beim Scrollen <kbd>⌥</kbd>,
  um die y-Achse zu vergrößern, von 1:1 bis 100:1 (höhere Säulen, oben abgeschnitten). Seitliches Scrollen verschiebt ein
  vergrößertes Diagramm.
- **−** und **+** halbieren und verdoppeln den x-Zoom. Die Anzeige nennt den aktuellen Zoom, zum Beispiel
  **x 4:1  y 2:1**, und **1:1** setzt beide zurück.
- Das Eingangs-Diagramm, der Streifen und die Werteachse zoomen gemeinsam; das Ausgangs-Diagramm hat eine eigene Ansicht (scrolle darüber, um es zu vergrößern; es beginnt bei 1:1). Sobald du vergrößerst, schaltet das Eingangs-Histogramm
  auf 65 536 Stufen um, sodass du einen Punkt für **Tiefen** genau setzen kannst.

### Gekoppelte und getrennte Kanäle

**Kanäle** steht standardmäßig auf **Gekoppelt**: ein Satz **Tiefen**, **Mitteltöne** und **Lichter** für alle Kanäle, die
Farbbalance bleibt also, wie sie ist. Wähle bei einem Farbbild **Getrennt**, um zum Beispiel drei Kanäle, die auf
verschiedenen Pegeln beginnen, auf dasselbe Schwarz zu ziehen.

Die Kanalwahl des Fensters lautet **RGB/K · R · G · B**. **RGB/K** ist **Gekoppelt**; **R**, **G** und **B** sind **Getrennt**
und bestimmen, welchen Kanal du bearbeitest. Diagramme, Kurve, Markierungen, Dreiecke und Parameter zeigen nur diesen
Kanal. Wechselst du zum ersten Mal zu **Getrennt**, starten alle drei Kanäle mit den aktuellen gekoppelten Werten; die gekoppelten
Werte bleiben erhalten, du kannst also zu **RGB/K** zurück. Wechselst du später erneut zu **Getrennt**, bleiben die Werte, die du
je Kanal gesetzt hast, erhalten (sie werden nur aus den gekoppelten kopiert, solange alle drei Kanäle noch auf ihren
Standardwerten stehen). Ein Mono-Bild hat keine Kanalwahl; es ignoriert **Getrennt**.
Im Panel steht über den Parametern eine Segment-Auswahl **R · G · B**, solange die Kanäle getrennt sind.

Ein Bearbeitungsprojekt oder Verlauf aus der Zeit vor dieser Auswahl öffnet sich als **Gekoppelt** und ergibt dieselben Pixel.

### Autozero und abgeschnittene Werte

Unter **Tiefen** und **Lichter** hat das Fenster eine Schaltfläche **Autozero** und eine Zahl wie
**Abgeschnitten 1.204 · 0,03 %**.

- **Autozero** setzt **Tiefen** auf den kleinsten Wert des Kanals und **Lichter** auf den größten, so eng wie möglich, ohne
  einen Wert abzuschneiden (NaN-Bereiche ausgerichteter Frames bleiben außer Acht). Bei **RGB/K** eines Farbbildes schaltet
  es auf **Getrennt** und setzt alle drei Kanäle; bei **R**, **G** oder **B** nur diesen Kanal; bei einem Mono-Bild den einen
  Satz.
- Die Zahl nennt, wie viele Werte die aktuellen **Tiefen** (Werte darunter) oder **Lichter** (Werte darüber) abschneiden, und
  ihren Anteil am Kanal. Sie zählt am vollen Bild, nicht an der Vorschau, und aktualisiert sich einen Moment, nachdem du
  aufhörst zu ziehen. Bei **RGB/K** eines Farbbildes addiert sie die drei Kanäle (**Abgeschnitten (R+G+B) …**), der
  Prozentwert bleibt aber auf einen Kanal bezogen und kann deshalb 300 % erreichen.

**Unter Windows:** Das Stretch-Fenster gehört zum Hauptfenster: Es bleibt vor ihm und verschwindet mit ihm beim Minimieren und hat keinen Taskleistenknopf, statt über anderen Apps zu schweben. Zum Zoomen in y hältst du <kbd>Alt</kbd> statt <kbd>⌥</kbd>, und <kbd>Strg</kbd><kbd>Eingabe</kbd> wendet an.

## Histogramm

Auch das Panel hat über den Parametern ein eigenes Histogramm. Es zeigt eine Kurve
pro Kanal (eine orange Kurve bei Graustufenbildern, Rot, Grün und Blau bei Farbbildern). Senkrechte Linien
markieren die Parameter: **Tiefen** und **Lichter** als durchgezogene Linien, **Mitteltöne** als gestrichelte
Linie an der Eingangshelligkeit, die die Kurve auf 50 % Helligkeit abbildet. Die Linien wandern mit, wenn du
die Regler ziehst.

Unter den Kurven stehen **Median** und **MAD** (Median der absoluten Abweichungen vom Median) jedes Kanals.
Die Schaltfläche **LOG** / **LIN** in der Ecke wechselt zwischen logarithmischer und linearer y-Achse. Sie
ändert die Einstellung **Logarithmische Skala**, siehe [Einstellungen](../guide/settings#histogram).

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
- Tiefen knapp links davon setzen, wo das Histogramm ansteigt, oder die Kante von **Autozero** finden lassen und dann ein wenig
  zurückgehen. Zu viel Abschneiden zerstört schwaches Signal endgültig; die Zahl der abgeschnittenen Werte zeigt, wie viel.
- Beginnen die drei Kanäle auf verschiedenen Pegeln, sodass der Hintergrund farbstichig aussieht, nutze **Getrennt** und setze
  in allen dreien dasselbe Schwarz.
