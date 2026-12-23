# Farbkalibrierung

**Schritt:** Linear

Weißabgleich für das lineare Bild. Das Modul multipliziert den roten, grünen und blauen Kanal mit je einem
Faktor, sodass Sterne neutral erscheinen. Im Modus **Automatisch**, dem Standard, nimmt es die Faktoren aus den Farben von
Katalogsternen, wenn das Bild plattengelöst ist, und misst sie sonst an den Sternen deines Bildes; im Modus **Manuell**
stellst du sie selbst ein. Nutze es, wenn das Bild einen Gesamt-Farbstich von Optik, Filter
oder Sensor hat, den der Himmelshintergrund allein nicht erklärt.

Das Modul braucht ein Farbbild. Ein Mono-Bild oder ein Bayer-Mosaik, das noch nicht debayert wurde, wird
abgelehnt.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Modus | Automatisch, Sterne, Manuell, Katalog | Automatisch | **Automatisch** arbeitet wie **Katalog**, wenn das Bild plattengelöst ist und mindestens fünf seiner Sterne zu Katalogsternen passen, sonst wie **Sterne**; der Verlauf zeigt, welcher Modus lief (siehe [Automatischer Modus](#automatischer-modus)). **Sterne** misst die Faktoren an den Sternen des Bildes. **Manuell** nutzt die drei Faktoren darunter. **Katalog** nimmt sie aus den bekannten Farben von Katalogsternen; es braucht ein plattengelöstes Bild (siehe [Katalogmodus](#katalogmodus)). |
| Kamera (Katalog und Automatisch) | Generisches RGB, Farbsensor (nominell) | Generisches RGB | Die Kameraantwort, für die die Sternfarben vorausgesagt werden (siehe [Kamera und Filter](#kamera-und-filter)). Sterne und Manuell ignorieren sie. |
| Filter (Katalog und Automatisch) | Keiner, UV/IR-Sperrfilter, H-alpha + O III Dualband, H-alpha + O III + S II Triband (alle nominell) | Keiner | Der Filter vor der Kamera, den die Vorhersage berücksichtigt. Sterne und Manuell ignorieren ihn. |
| Eigene Kurve (Katalog und Automatisch) | Eine CSV-Datei oder keine | Keine | Eine Filter- oder Sensorkurve von dir, die die Vorhersage zusätzlich zu Kamera und Filter oben einrechnet (siehe [Deine eigene Kurve](#deine-eigene-kurve)). Sterne und Manuell ignorieren sie. |
| Rotfaktor (nur Manuell) | 0,1…10 | 1 | Multiplikator des roten Kanals. Nur im Modus Manuell wirksam. |
| Grünfaktor (nur Manuell) | 0,1…10 | 1 | Multiplikator des grünen Kanals. Nur im Modus Manuell wirksam. |
| Blaufaktor (nur Manuell) | 0,1…10 | 1 | Multiplikator des blauen Kanals. Nur im Modus Manuell wirksam. |

## Wann es passt

Wende es am linearen Bild an, vor jedem Stretch. Empfohlene Reihenfolge:

1. [Gradienten entfernen](./gradient-removal), falls der Himmel einen Verlauf hat.
2. [Hintergrund neutralisieren](./background-neutralization).
3. **Farbkalibrierung.**
4. Noch einmal Hintergrund neutralisieren, falls die Kalibrierung den Himmel getönt hat.

Die Faktoren multiplizieren den ganzen Kanal, den Himmel eingeschlossen. Ein Himmel, der vorher neutral war,
kann durch die neuen Faktoren einen leichten Stich bekommen; erneutes Neutralisieren des Hintergrunds danach
bringt das in Ordnung. Auch das Neutralisieren vorher hilft: Die Sternmessung zieht den Himmel um jeden Stern
ab und funktioniert deshalb in beiden Fällen, das Ergebnis lässt sich aber auf neutralem Hintergrund leichter
beurteilen.

Der Modus Sterne braucht mindestens fünf brauchbare Sterne. Sterne, die abgeschnitten sind (ein Pixel bei 0,95
oder darüber in irgendeinem Kanal), zu nah am Rand oder an Pixeln ohne Wert liegen, bleiben unberücksichtigt.
Meldet das Modul zu wenige Sterne, prüfe, dass das Bild nicht gestretcht ist und ungesättigte Sterne hat, oder
nutze den Modus Manuell.

## So funktioniert es

Im Modus **Sterne**:

1. **Sterne finden.** Das Modul erkennt die Sterne am Mittelwert der drei Kanäle, wie [Sterne
   verkleinern](./star-reduction) es auch tut.
2. **Jeden Stern in jedem Kanal messen.** Das ist Aperturphotometrie: die Summe aller Pixel in einem Kreis vom
   Doppelten der Stern-FWHM um den Stern, minus den Median eines Rings knapp außerhalb des Kreises, und zwar
   einmal für jedes Pixel im Kreis. Der Ring misst den lokalen Himmel für jeden Kanal getrennt, ein getönter
   Himmel stört die Sternfarbe also nicht.
3. **Unbrauchbare Sterne auslassen.** Sterne mit einem Pixel bei 0,95 oder darüber in irgendeinem Kanal sind
   abgeschnitten, ihre Farbe stimmt nicht. Ein Stern kann nur in einem Kanal abschneiden (bei starkem Farbstich
   typischerweise Rot oder Blau); deshalb wird je Kanal geprüft und nicht am Mittelwert. Sterne ohne positives
   Licht in irgendeinem Kanal fallen ebenfalls heraus.
4. **Zusammenfassen.** Für jeden Stern bildet das Modul die Verhältnisse Rot ÷ Grün und Blau ÷ Grün. Der
   **Median** jedes Verhältnisses über alle Sterne ist die Farbe des durchschnittlichen Sterns; der Median
   lässt sich von ein paar ungewöhnlich roten oder blauen Sternen oder einem schlecht gemessenen nicht
   verschieben.
5. **Faktoren.** Die Faktoren sind

   ```
   Rot  = 1 / Median(Rot ÷ Grün)
   Grün = 1
   Blau = 1 / Median(Blau ÷ Grün)
   ```

   Grün bleibt unverändert, die beiden anderen Kanäle werden auf sein Niveau gebracht, sodass der
   durchschnittliche Stern neutral wird. Die Gesamthelligkeit folgt den Faktoren; das Modul normiert sie nicht
   neu.

Im Modus **Manuell** werden die drei eingestellten Faktoren unverändert verwendet. Stehen alle drei auf 1,
ändert sich nichts.

Danach wird jedes Pixel mit dem Faktor seines Kanals multipliziert. Pixel ohne Wert bleiben ohne Wert. Die
Dateiinformationen (Belichtungszeit, Filter und so weiter) bleiben erhalten.

Die Idee: Das Licht vieler Sterne aller Spektraltypen ergibt zusammen ein Spektrum ohne vorherrschende Farbe,
der durchschnittliche Stern ist also eine „Weißreferenz“ — dieselbe Überlegung wie beim Weißabgleich auf einer
Graukarte in der Fotografie. Am besten klappt es mit sternreichen Feldern; ein Feld mit wenigen Sternen oder
ein großer, stark gefärbter Nebel kann das Ergebnis verfälschen. Aperturphotometrie mit einem Hintergrundring
ist die Standardmethode der astronomischen Bildanalyse (S. B. Howell, *Handbook of CCD Astronomy*, 2. Auflage,
Cambridge University Press, 2006, Kapitel zur Photometrie). Eine Kalibrierung an den bekannten Sternfarben eines Katalogs ist der
[Katalogmodus](#katalogmodus); er braucht eine Plattenlösung.

## Automatischer Modus

**Automatisch** wählt für jedes Bild selbst das bessere Verfahren. Hat das Bild eine Plattenlösung und passen mindestens fünf
seiner Sterne zu Katalogsternen mit bekannter Farbe, ist das Ergebnis genau das von **Katalog**; sonst (keine Plattenlösung, keine
Katalogfarben installiert, zu wenige Treffer) genau das von **Sterne**. Der Schritt im Verlauf zeigt, welcher Modus lief, zum
Beispiel **Automatisch → Katalog, 42 Sterne** oder **Automatisch → Sterne (keine Plattenlösung)**; fahr mit der Maus über den
Schritt, um alles zu lesen.

Nur Automatisch weicht aus. Wählst du **Katalog** selbst, endet es weiterhin mit einer Meldung, statt an den Sternen zu messen.
Schritte, die mit einem ausdrücklichen Modus gespeichert sind (ältere Bearbeitungsprojekte nutzen **Sterne**), behalten ihn.

## Katalogmodus

Statt anzunehmen, dass der durchschnittliche Stern weiß ist, schlägt das Modul nach, welche Farbe jeder Stern in deinem
Bild wirklich hat, und bringt das Bild auf diese Farben. Die Farben liefert die App mit, es wird nichts heruntergeladen.
Das Bild braucht eine Plattenlösung, weil das Modul wissen muss, welcher Katalogstern wo steht: einen Stack, dessen
Referenz-Frame du im [Schritt Analysieren](/de/guide/analyze#was-im-bild-ist) gelöst hast, hat eine, ebenso eine
FITS- oder XISF-Datei mit [Weltkoordinaten](/de/guide/file-formats#weltkoordinaten-wcs) im Header. Hat das Bild keine, endet die Wahl
von Katalog mit einer Meldung, die das sagt; auf den Modus Sterne weicht es nie von selbst aus.

So funktioniert es:

1. **Katalog.** Die Farben stammen von den [Tycho-2](https://cdsarc.cds.unistra.fr/viz-bin/cat/I/259)-Sternen bis etwa
   Helligkeit 11: für jeden Stern der Unterschied seiner blauen und seiner visuellen Helligkeit (BT − VT). Eine
   veröffentlichte Relation (Casagrande et al. 2010, A&A 512, A54) macht aus dieser Farbe eine Temperatur; Sterne, deren
   Farbe außerhalb des Bereichs der Relation liegt (BT − VT von 0,19 bis 1,49, etwa 7600 K bis 4300 K), werden nicht
   benutzt.
2. **Zuordnen.** Das Modul findet und misst die Sterne deines Bildes wie der Modus Sterne und ordnet sie Katalogsternen
   innerhalb von 2 Pixeln zu. Ein gemessener Stern mit zwei so nahen Katalogsternen bleibt außen vor, weil seine Farbe
   zu keinem von beiden gehört.
3. **Voraussagen.** Aus der Temperatur jedes Katalogsterns und den Kurven von Sensor und Filter sagt das Modul die
   Verhältnisse Rot/Grün und Blau/Grün voraus, die der Stern haben sollte.
4. **Zusammenfassen.** Die Korrekturen der einzelnen Sterne werden nach dem Aussortieren von Ausreißern (3 Sigma) über
   den Median zusammengefasst, Grün bleibt wie im Modus Sterne bei 1. Mindestens fünf zugeordnete Sterne sind nötig.

Was du erwarten kannst: Das ist ein einfacheres Verfahren als eine Kalibrierung an gemessenen Sternspektren. Es ist eine gute
Alternative, wenn das Feld nur wenige Sterne aller Typen oder einen großen farbigen Nebel hat, der den Modus Sterne
in die Irre führt, aber es ist weniger genau als ein Verfahren, das für jeden Stern Spektren nutzt. Die Temperatur
kommt aus zwei gemessenen Helligkeiten mit einem Fehler von etwa einer zehntel Größenklasse bei den schwachen Sternen,
und das Modul nimmt den Median über viele Sterne; es nimmt Sonnenmetallizität an und entfernt die Rötung durch Staub
nicht, in einem Feld hinter starkem Staub wirken also alle Sterne etwas kühler, als sie sind. Ohne Kurven deiner
eigenen Kamera nutzt das Modul nominelle Bänder, keine Herstellerdaten; das Ergebnis ist also nur so gut, wie deine
Kamera ihnen ähnelt. Findet ein Lauf im Modus **Katalog** weniger als fünf Treffer oder keinen Katalogstern im Feld,
sagt er das und ändert nichts.

## Kamera und Filter

Der Modus Katalog (und Automatisch, wenn er den Katalog nutzt) sagt voraus, welche Farbe jeder Stern in *deiner* Kamera hat; dafür
muss er wissen, wie die Kamera und der Filter davor Licht sehen. **Kamera** und **Filter** legen das fest; beide stehen zuerst auf
**Generisches RGB** und **Keiner**, das ist, was das Modul bisher benutzt hat, bestehende Schritte geben also dasselbe Ergebnis.

- **Generisches RGB** sind drei glatte Bänder (Rot um 600 nm, Grün um 540 nm, Blau um 460 nm) ganz ohne Infrarot.
- **Farbsensor (One-Shot-Color), nominell** ist ein Farbsensor mit den üblichen Farbstoffbändern und einer siliziumartigen
  Empfindlichkeit, die bis ins nahe Infrarot reicht. Nutze ihn zusammen mit dem **UV/IR-Sperrfilter**, wie bei einer echten Kamera
  ohne eingebauten Sperrfilter.
- Die Filter sind der **UV/IR-Sperrfilter** (400 bis 700 nm) und zwei Schmalbandfilter mit 3 nm breiten Durchlassbereichen bei
  H-alpha (656,3 nm), O III (500,7 nm) und S II (672,4 nm). Schmale Durchlassbereiche werden über ihre wirkliche Breite
  integriert, sie funktionieren also, wo immer sie liegen.

**Alle mitgelieferten Kurven sind nominell:** Es sind konstruierte Formen, in der Liste so bezeichnet, keine gemessenen Kurven
einer Kamera oder eines Filters. Sie enthalten keine Herstellerdaten. Das Ergebnis mit ihnen ist nur so gut, wie deine Kamera und
dein Filter ihnen ähneln; besonders ein Schmalbandfilter hängt davon ab, wo genau seine Durchlassbereiche liegen. Hast du die
echte Kurve deines Filters oder deines Sensors, importiere sie, wie unter [Deine eigene Kurve](#deine-eigene-kurve) beschrieben.

### Deine eigene Kurve

**Eigene Kurve** nimmt die Transmission eines Filters oder die Quanteneffizienz eines Sensors aus einer Datei von dir, zum Beispiel
aus der Kurve, die ein Hersteller veröffentlicht. Sie zählt als ein weiterer Filter im Strahlengang: Die Vorhersage multipliziert sie
in die gewählte Kamera und den gewählten Filter hinein, beides wirkt also zusammen. Lass **Kamera** auf **Generisches RGB** oder wähle
eine mitgelieferte Kamera und lass **Eigene Kurve** den Teil ergänzen, der von dir ist.

Klicke auf **Kurve importieren…** und wähle eine `.csv`- oder `.txt`-Datei. Die Datei hat zwei Spalten, die Wellenlänge in nm und den Wert:

```
wavelength_nm,transmission
400,0.02
500.7,0.91
656.3,0.88
700,0.03
```

- Trenne die beiden Zahlen mit einem Komma oder einem Semikolon. Nutze einen Dezimalpunkt, kein Dezimalkomma. Leerzeichen um die Zahlen sind in Ordnung.
- Eine Kopfzeile vor der ersten Zahl ist in Ordnung, ebenso leere Zeilen und Zeilen, die mit `#` beginnen.
- Die Wellenlängen müssen von Zeile zu Zeile steigen, die Werte dürfen nicht negativ sein, und die Datei braucht mindestens zwei Zeilen mit Zahlen.
  Zwischen deinen Punkten verläuft die Kurve in geraden Linien.
- **Außerhalb der Wellenlängen der Datei zählt die Kurve als null**, sperrt dort also alles Licht. Achte darauf, dass die Datei den
  ganzen Bereich abdeckt, den deine Kamera sieht, mindestens aber den, den dein Filter durchlässt; eine Kurve, die nur von 400 bis
  700 nm gemessen ist, wirkt wie ein Filter, der alles andere abschneidet.
- Nur die Form zählt, nicht der Maßstab: Werte von 0 bis 1 und von 0 bis 100 geben dasselbe Ergebnis.

Das Modul zeigt den Dateinamen unter der Beschriftung. **Kurve entfernen** nimmt sie wieder heraus. Die Kurve wird mit dem Schritt
gespeichert, Verlauf, Widerrufen und ein Bearbeitungsprojekt behalten sie also, und die Datei wird danach nicht mehr gebraucht. Eine
Datei, die keine Kurve ist, wird mit einer Meldung abgelehnt, die die Zeile nennt. Haben Kurve und Kamera keine gemeinsame
Wellenlänge, hält das Modul mit der Meldung *Der Filter lässt nirgends Licht durch, wo die Kamera etwas sieht* an.

## Fehler

- **Die Farbkalibrierung braucht ein Farbbild.** Das Bild hat einen Kanal. Ist es ein Mosaik einer
  One-Shot-Color-Kamera, wende zuerst [Debayer](./debayer) an.
- **Der Filter lässt nirgends Licht durch, wo die Kamera etwas sieht.** Der gewählte Filter und die Kamera haben keine gemeinsame Wellenlänge. Wähle einen anderen Filter oder eine andere Kamera.
- **Nur N brauchbare Sterne gefunden, mindestens 5 sind nötig.** Der Modus Sterne hat nicht genug
  ungesättigte Sterne gefunden. Nutze den Modus Manuell oder kalibriere ein Bild mit mehr Sternen.
