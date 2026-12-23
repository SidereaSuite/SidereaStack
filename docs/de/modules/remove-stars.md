# Sterne entfernen

**Schritt:** Feinschliff

Trennt die Sterne vom Rest des Bildes. Das Bild, an dem du arbeitest, wird zum **sternlosen** Bild, und die Sterne öffnen
sich als neues Bildfenster mit dem Namen **„&lt;Name&gt; – Sterne“**. So kannst du den Nebel oder die Galaxie ohne die Sterne
bearbeiten und die Sterne für sich, zum Beispiel mit einem sanfteren Stretch oder in kleinerer Größe.

Das Modul findet die Sterne, legt über jeden eine weiche Maske und füllt die verdeckten Stellen aus ihrer Umgebung
(man nennt das *Inpainting*). Alles außerhalb der Masken bleibt genau, wie es war. Das Sternfenster enthält, was
weggenommen wurde: `Sterne = Original − sternlos`, nie unter 0, mit derselben Größe und denselben Dateiangaben wie das
Original.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Stärke | 0…1 | 1 | Wie viel von jedem Stern entfernt wird. 1 entfernt ihn ganz, 0,5 lässt die Hälfte seines Lichts, 0 ändert nichts (und öffnet kein Sternfenster). |
| Maskenvergrößerung | 0…20 Pixel | 3 | Zusätzliche Pixel auf dem Radius der Maske jedes Sterns. Erhöhe sie, wenn ein schwacher Ring oder Hof um die entfernten Sterne bleibt, senke sie, um die Umgebung zu schützen. |
| Große Sterne einbeziehen | an / aus | aus | Entfernt auch helle, **gesättigte** Sterne mit großem Hof, die die Sternerkennung sonst überspringt. Siehe unten. |

## Wann es passt

Nimm es an einem fertigen oder fast fertigen Bild, am Anfang des Schritts **Feinschliff**, oder am gestreckten Bild: Es
funktioniert an linearen und an gestreckten Daten, in Mono und Farbe, und Pixel ohne Daten bleiben ohne Daten.

- Nach **Anwenden** ist das aktive Bild das sternlose. Das Sternfenster öffnet sich daneben; es ist ein eigenes Bild mit
  eigenem Verlauf. **Rückgängig** nimmt den Schritt nur in dem Bild zurück, an dem du gearbeitet hast; das Sternfenster
  bleibt, wie es ist, schließe es selbst, wenn du es nicht willst.
- Das Sternfenster eines **linearen** Bildes sieht zuerst dunkel aus, weil der größte Teil schwarz ist: strecke es wie
  jedes andere Bild. Die Sterne später wieder einzusetzen ist ein eigener Schritt.
- Mit einer [Maske](../guide/masks) wirkt der Schritt nur, wo die Maske es zulässt, und das Sternfenster enthält genau,
  was der Schritt weggenommen hat. Mit der Maske **Ohne Sterne** bleiben die Sterne selbst an ihrem Platz; nur der schwache
  äußere Rand jedes Sterns, den diese Maske nicht erreicht, wird weggenommen, das Sternfenster ist also fast schwarz
  (Rauschniveau).
- Die Live-Vorschau zeigt das sternlose Ergebnis an einer verkleinerten Kopie des Bildes. Beurteile kleine Sternreste bei
  100 % am Ergebnis in voller Größe.

### Große Sterne

Die Sternerkennung sucht runde, ungesättigte Sterne. Ein **heller Stern mit flacher, gesättigter Spitze und großem Hof**
gehört nicht dazu. Schalte **Große Sterne einbeziehen** ein, um auch diese zu finden: Jeder wird von einer Scheibe
abgedeckt, die die Fläche der Region hat, die der Stern über den Himmel hebt, plus **Maskenvergrößerung**. Große Sterne
sind der anspruchsvollste Fall: Die gefüllte Stelle ist groß und glatt, und Beugungsspitzen, die dünn sind und weit
reichen, bleiben teilweise stehen. Nutze die Option nur, wenn solche Sterne das Bild stören, und prüfe das Ergebnis bei
100 %.

## Grenzen

Sterne entfernen ist eine klassische Methode ohne Trainingsdaten. Sie macht die vielen kleinen und mittleren Sterne eines
Himmels gut und ist ehrlich über ihre Grenzen:

- **Helle Sterne mit breiten Flügeln oder Höfen** hinterlassen einen schwachen Ring oder eine glatte Stelle ohne Korn.
  Die Maske eines hellen Sterns wächst mit seiner Helligkeit, aber nicht unbegrenzt; erhöhe die **Maskenvergrößerung**,
  wenn ein Ring bleibt.
- **Dichte Sternfelder** sind schwächer als Verfahren, die an tausenden Bildern trainiert wurden: Wo sich Sterne
  berühren, hat die Füllung wenig bekannten Himmel zum Lernen, du siehst glatte Stellen. Die Füllung erfindet nie
  Struktur, die hinter einem Stern verborgen war.
- **Sterne am Bildrand**, neben einem Pixel ohne Daten, und Sterne, die **zu schwach** für die Erkennung sind (etwa das
  Vierfache des Rauschens), bleiben im Bild. Enge Paare werden zusammen entfernt; Sterne, die übereinander liegen, können
  für einen Nebelknoten gehalten werden und bleiben.
- **Nebelknoten und Filamente** werden an Größe und Form von Sternen unterschieden (ein Stern ist ungefähr so breit wie
  der typische Stern des Bildes). Ein kleiner, runder, heller Knoten kann trotzdem für einen Stern gehalten werden;
  prüfe das Ergebnis bei 100 % und senke die **Stärke** oder schütze das Objekt mit einer gemalten Maske.
- **Beugungsspitzen** und **Spuren** sind für die Erkennung keine Sterne und bleiben.
- Ein Stern, der nur in einem Kanal gefunden wird, wird in allen Kanälen mit derselben Maske entfernt.

## So funktioniert es

1. **Sterne finden.** Dieselbe Erkennung wie für das Ausrichten der Stacking-Frames, etwas empfindlicher (das Vierfache
   des Rauschens über dem lokalen Hintergrund statt des Fünffachen) und tolerant gegenüber engen Paaren. Ein Farbbild wird
   im Mittel seiner Kanäle gesucht, alle Kanäle teilen also eine Maske. Danach fallen die Funde weg, die nicht wie Sterne
   aussehen: viel breiter als der typische Stern des Bildes, oder länglich und schwach. Eine helle, längliche Gruppe ist
   ein Sternpaar, das die Erkennung für einen Stern hielt, und bleibt erhalten.
2. **Maske.** Jeder Stern wird zu einer Scheibe mit dem Radius `1,5 · FWHM + Maskenvergrößerung`, mit einem Gauß-Filter
   weich gezeichnet (die Maske der Maskenwahl). Ein gaußscher Stern ist beim 1,5-fachen seiner FWHM auf etwa 0,2 % seiner
   Spitze gefallen, die Flügel eines hellen Sterns bleiben aber viel weiter außen über dem Rauschen. Für einen hellen
   Stern (Signal-Rausch-Verhältnis ab 50) wächst der Radius deshalb, bis der Median der Pixel in jedem Ring um den Stern
   auf ein Viertel des Himmelsrauschens über dem Himmel gefallen ist.
3. **Füllen.** Sich überlappende Masken bilden eine Gruppe, die zusammen gefüllt wird. Ein Pixel in der Maske bekommt den
   Durchschnitt der bekannten Pixel um es herum, so gewichtet, dass unbekannte Pixel nicht zählen: die *normalisierte
   Faltung* der Daten und einer Gewissheit (1, wo das Pixel bekannt ist, 0, wo die Maske oder ein fehlender Wert liegt),
   wie H. Knutsson und C.-F. Westin sie beschreiben („Normalized and differential convolution“, CVPR 1993). Geglättet wird
   mit dem Schritt der Starlet-Transformation, dem „à trous“-B3-Spline (J.-L. Starck und F. Murtagh, *Astronomical Image
   and Data Analysis*, Springer, 2. Aufl. 2006), immer wieder angewendet, mit jedes Mal doppelt so weit auseinander
   liegenden Stützstellen. Wo die Umgebung bekannt ist, entscheidet die feinste Stufe, mitten in einem Loch die gröbste,
   dazwischen mischen die Stufen: dieselbe Pull-and-Push-Struktur wie bei der Interpolation verstreuter Daten von
   S. J. Gortler und anderen („The Lumigraph“, SIGGRAPH 1996), hier aus den Stufen des Starlets gebaut.
4. **Korn.** Eine glatte Füllung im verrauschten Himmel fällt als Fleck auf, und das Rauschen eines Stacks ist nicht
   weiß. Die Füllung bekommt deshalb das Korn ihrer Umgebung zurück: Der Unterschied zwischen einem bekannten Pixel und
   seinem lokalen Mittel wird auf ein Pixel des Lochs in festem Abstand kopiert (dieselbe Verschiebung für alle Kanäle,
   die Farbe des Rauschens bleibt also erhalten). Wo kein bekannter Himmel in Reichweite ist, von dem sich kopieren ließe, bekommt die Füllung stattdessen Rauschen
   von derselben Stärke wie das Rauschen der Umgebung. Das Ergebnis ist für dasselbe Bild immer dasselbe (das Rauschen
   ist nicht zufällig, es hängt nur von der Position des Pixels ab).
5. **Mischen.** `Ergebnis = Pixel + Stärke · Maske · (Füllung − Pixel)`. Wo die Maske 0 ist, wird nichts berechnet, und
   das Pixel bleibt genau, wie es war. Die **Sterne** sind `max(Original − sternlos, 0)`.

**Pixel ohne Daten** (zum Beispiel die Ränder, die das Stacken hinterlässt) bleiben in beiden Bildern ohne Wert und
zählen im Durchschnitt nicht mit.

Die Dateiangaben (Belichtungszeit, Filter und so weiter) bleiben in beiden Bildern erhalten.

## Fehlermeldungen

- **Das Bild ist ein nicht debayertes Mosaik; das Entfernen der Sterne würde seine Farben vermischen.** Die Pixel des
  rohen Sensormosaiks unterscheiden sich wegen des Farbfilters in der Helligkeit von ihren Nachbarn, und die Füllung
  würde diese Farben mischen. Führe zuerst Debayer aus.
