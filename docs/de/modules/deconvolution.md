# Dekonvolution

**Schritt:** Linear

Gibt den Sternen und feinen Strukturen etwas von der Schärfe zurück, die Atmosphäre, Optik und Nachführung ihnen genommen
haben. Jeder Stern in deinem Bild ist ein kleiner Fleck: ein Lichtpunkt, der über mehrere Pixel verschmiert ist. Die
Dekonvolution misst diese Unschärfe an den Sternen deines eigenen Bildes und macht sie dann rückgängig. Sterne werden
enger, und Details in Galaxien und Nebeln werden knackiger. Du musst die Unschärfe nicht kennen: Ein Klick auf **Anwenden**
genügt. Das Modul ist klassische Mathematik, keine künstliche Intelligenz, und arbeitet am **linearen** Bild, vor dem
Stretch.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Stärke | 0…1 | 0,5 | Wie weit das Bild wiederhergestellt wird. Sie legt die Zahl der Iterationen fest (bei 1 bis zu 30), ein Bruchteil blendet den letzten Schritt anteilig ein. 0 lässt das Bild genau so, wie es ist. |
| Rauschdämpfung | 0…1 | 0,5 | Wie stark das Modul sich zurückhält, wo es nur Rauschen verstärken würde. 0 ist das reine Verfahren, das den Himmel mit jeder Iteration körniger macht; bei 1 wird nur dort geschärft, wo sich das Bild deutlich von seiner Unschärfe unterscheidet. |
| Sternschutz | 0…1 | 0,85 | Wie viel von der Korrektur um sehr helle und gesättigte Sterne zurückgehalten wird, wo Schärfen dunkle Ringe zeichnen würde. 0 schärft auch sie, 1 lässt sie unberührt. |
| Manuelle PSF | An, Aus | Aus | Aus: Die Unschärfe wird an den Sternen gemessen, auch wie stark sie gestreckt ist und in welche Richtung. An: Du stellst sie mit **FWHM**, **Elliptizität** und **Winkel in Grad** ein. |
| FWHM (nur Manuelle PSF) | 1…20 Pixel | 3 | Breite der Unschärfe als volle Breite eines Sterns auf halber Höhe, in Pixeln (der Mittelwert aus langer und kurzer Achse). Wird nur verwendet, wenn **Manuelle PSF** an ist. Der Regler ist logarithmisch. |
| Elliptizität (nur Manuelle PSF) | 1…2 | 1 | Um wie viel länger die Unschärfe entlang ihrer langen Achse ist als quer dazu. 1 ist rund. Wird nur verwendet, wenn **Manuelle PSF** an ist. |
| Winkel in Grad (nur Manuelle PSF) | 0…180 | 0 | Richtung der langen Achse, von der Waagerechten aus im Uhrzeigersinn auf dem Bildschirm gemessen. Wird nur verwendet, wenn **Manuelle PSF** an ist und die **Elliptizität** über 1 liegt. |
| Wirkung | Helligkeit, RGB | Helligkeit | **Helligkeit** stellt die Luminanz eines Farbbildes wieder her und erhält seine Farbe. **RGB** stellt jeden Kanal für sich wieder her. Ein Mono-Bild ist in beiden Fällen gleich. |

Unter den Parametern sitzt die **Maske** des Schritts. Um nur die Sterne zu schärfen, wähle **Sterne**, um alles außer den
Sternen zu schärfen, wähle **Ohne Sterne**; die Maske funktioniert wie bei jedem anderen Modul.

## Wann es passt

Nutze es am **linearen** Bild, direkt nach der [Farbkalibrierung](./color-calibration) und vor dem Stretch. An einem
gestreckten Bild sind die Sterne kein treues Abbild der Unschärfe mehr, und das Modul würde die falsche Helligkeitskurve
schärfen. Sieht das geöffnete Bild schon gestreckt aus (sein Himmel ist hell), sagt das ein Hinweis unter den Parametern.

- Beginne mit den Standardwerten und sieh dir die Vorschau bei 100 % an. Erhöhe die **Stärke**, solange die Sterne
  enger werden und der Himmel glatt bleibt; höre auf, wenn kleine dunkle Ringe oder ein körniger Himmel auftauchen.
- Wird der Himmel körnig, erhöhe die **Rauschdämpfung**. Soll es knackiger werden, senke sie. Führe danach die
  [Rauschreduzierung](./noise-reduction) aus, wenn du einen glatteren Hintergrund willst.
- Erscheinen dunkle Ringe um die hellsten Sterne, erhöhe den **Sternschutz**.
- Meldet das Modul, dass es die Unschärfe nicht messen kann (zu wenige brauchbare Sterne), schalte **Manuelle PSF** ein und
  stelle die **FWHM** auf die Breite eines typischen Sterns. Die Sternmessung in [Analyze](/de/guide/analyze) zeigt sie
  für deine Frames.
- Sind deine Sterne gezogen (ein Nachführfehler oder ein verkippter Sensor streckt sie alle gleich), misst das Modul das
  und stellt mit einer Unschärfe derselben Form wieder her, sodass die Sterne rund werden, statt gestreckt zu bleiben. Mit
  **Manuelle PSF** stellst du die Streckung selbst mit **Elliptizität** und **Winkel in Grad** ein.
- Es wird eine Unschärfe für das ganze Bild angenommen. Sterne in den Ecken, die sichtbar schlechter sind als in der Mitte
  (Koma, Verkippung), werden dort etwas zu wenig oder zu stark geschärft.

**Die Live-Vorschau** wird in voller Auflösung an dem Teil des Bildes berechnet, der sichtbar ist, nicht an einer
verkleinerten Kopie: Die Unschärfe wird in Pixeln gemessen, eine verkleinerte Kopie würde also etwas anderes zeigen als
**Anwenden**. Der berechnete Teil wird über denselben Teil des Bildes gelegt; der Rest des Bildes bleibt, wie er ist,
bis du anwendest. Verschiebst oder zoomst du, folgt die Vorschau. Weit herausgezoomt wird nur die Mitte der Ansicht
berechnet. Die Unschärfe selbst wird immer an allen Sternen des Bildes gemessen. Der Vorher-Nachher-Trenner erscheint
bei diesem Modul nicht; schalte die **Live-Vorschau** aus, um das Bild so zu sehen, wie es ist.

## So funktioniert es

1. **Die Unschärfe messen.** Das Modul findet die Sterne und behält die, die etwas über die Unschärfe aussagen: hell genug
   (ein schwacher Stern ist meist Rauschen), nicht gesättigt, den Rand nicht berührend, frei stehend (kein Nachbar
   innerhalb von vier Sternbreiten) und typisch in der Form. Die Breiten und Längenverhältnisse dieser Sterne werden mit dem
   Median nach Sigma-Clipping zusammengefasst, sodass ein paar unscharfe oder verschmolzene Sterne nicht ins Gewicht
   fallen; die Richtungen ihrer langen Achsen werden als Achsen gemittelt (eine Achse bei 1° und eine bei 179° zeigen
   fast in dieselbe Richtung). Die Unschärfe wird als Gauß-Kurve dieser Breite angenommen, gestreckt und gedreht wie die
   Sterne, für das ganze Bild gleich. Sind die Sterne auf 5 % genau rund, ist die Unschärfe eine runde Gauß-Kurve.
2. **Wiederherstellen.** Das Modul führt die Richardson-Lucy-Iteration aus (Richardson 1972, Lucy 1974). Sie sucht das Bild,
   das, mit der gemessenen Unschärfe weichgezeichnet, das ergibt, das du hast. In jedem Schritt wird die aktuelle
   Schätzung weichgezeichnet, mit deinem Bild verglichen und um das Verhältnis der beiden korrigiert; das gesamte Licht
   bleibt gleich, und kein Wert wird negativ.
3. **Das Rauschen dämpfen.** Das reine Verfahren passt auch das Rauschen an. Nach Lucy (1994) und White (1994) wird die
   Korrektur abgeschwächt, wo das Bild innerhalb des Rauschens mit der Schätzung übereinstimmt: Mit *Δ* als Unterschied
   und *σ* als Rauschpegel des Bildes (am Bild selbst gemessen) wird die Korrektur mit *Δ² / (Δ² + (T·σ)²)*
   multipliziert, mit *T = 3 · Rauschdämpfung*. Große Unterschiede passieren, Unterschiede von der Größe des Rauschens
   werden zurückgehalten.
4. **Helle Sterne schützen.** Helle und gesättigte Sterne haben kein Gauß-Profil, und beim Schärfen schwingen sie nach. Um
   sie herum (die Sternmaske, um zwei Sternbreiten vergrößert) wird die Korrektur mit *1 − Sternschutz · Maske*
   multipliziert.

Ein Farbbild wird an seiner Luminanz (Rec. 709) wiederhergestellt, und jeder Kanal wird mit demselben Faktor skaliert, sodass
die Farbverhältnisse bleiben; im Dunkeln, wo ein Verhältnis nichts bedeutet, wird auf jeden Kanal derselbe Unterschied
addiert.

Pixel ohne Daten (zum Beispiel die Ränder, die das Stacken übrig lässt) bleiben ohne Daten. Das Ergebnis wird nicht
beschnitten: Werte können unter 0 fallen oder über 1 steigen, bis Anzeige und Export sie abschneiden. Die
Dateiinformationen (Belichtungszeit, Filter und so weiter) bleiben erhalten.

## Fehlermeldungen

- **Kein brauchbarer Stern gefunden, zum Messen der Unschärfe sind mindestens 5 nötig.** (oder **Nur N brauchbare Sterne
  gefunden …**) Der Stretch wurde schon angewendet, die Sterne sind gesättigt, oder es gibt sehr wenige. Schalte
  **Manuelle PSF** ein.
- **Die Sterne sind schon so scharf, wie die Pixel es zulassen.** Die Sterne sind schmaler als 1,5 Pixel; die Abtastung,
  nicht die Unschärfe, bestimmt ihre Breite, und es gibt nichts rückgängig zu machen. Schalte **Manuelle PSF** ein, um
  trotzdem zu schärfen.
- **Das Bild ist ein nicht debayertes Mosaik.** Führe zuerst [Debayer](./debayer) aus.
