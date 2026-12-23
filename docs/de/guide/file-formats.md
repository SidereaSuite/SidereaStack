# Dateiformate

## Öffnen

| Format | Endungen | Hinweise |
|--------|----------|----------|
| FITS | `.fits`, `.fit`, `.fts` | Mono oder RGB, 8/16/32-Bit-Ganzzahl oder 32/64-Bit-Gleitkomma. Ganzzahlen werden über den vollen Bereich des Datentyps skaliert, nicht über das hellste Pixel des Bildes. So bleiben Aufnahmen derselben Kamera vergleichbar. Aufnahmedaten aus dem Header (Bildtyp, Belichtung, Gain, Temperatur, Filter, Bayer-Muster) bleiben erhalten und werden beim FITS-Export zurückgeschrieben. |
| XISF | `.xisf` | Das offene Astro-Format von PixInsight. Mono oder RGB, 8 Bit, 16 Bit oder 32-Bit-Gleitkomma, planar und unkomprimiert in einer Datei. Die Aufnahmedaten stammen aus den FITS-Schlüsselwörtern im Header; fehlt eines, springen die XISF-Eigenschaften für Belichtungszeit, Sensortemperatur, Filter und Beobachtungsbeginn ein. Die Eigenschaft `Instrument:Camera:Gain` ist die Konversionsverstärkung in e⁻/ADU (zum Beispiel 0,25), nicht die Gain-Einstellung der Kamera (zum Beispiel 120, die FITS-Karte `GAIN`); sie wird deshalb als Elektronen-Gain geführt und nie als Gain. Komprimierte oder verschränkt gespeicherte XISF-Dateien sowie 16- oder 32-Bit-Dateien in Big-Endian-Byte-Reihenfolge werden mit einer Meldung abgelehnt. |
| Kamera-RAW | `.cr2`, `.cr3`, `.nef`, `.arw`, `.dng` und weitere | **Öffnen** entwickelt die Datei: Sie wird beim Laden entmosaikt und weißabgeglichen, bereit zum Bearbeiten, aber nicht für die Kalibrierung mit Darks und Flats. Unter Windows entwickelt Siderea Stack sie selbst (LibRaw, bilineare Entmosaikung, ein einfacher Weißabgleich) ohne das Farbprofil der Kamera; die Farben weichen deshalb vom Mac ab. **Ablage → Sensor-Rohdaten öffnen…** und der [Schritt Stacken](./stacking) lesen stattdessen die unentwickelten Sensordaten, siehe unten. |
| TIFF, PNG, JPEG | `.tif`, `.tiff`, `.png`, `.jpg`, `.jpeg` | Wird beim Öffnen in lineare Werte umgerechnet. Windows öffnet auch `.bmp`. |

Statt **Ablage → Bild öffnen…** kannst du Dateien aus dem Finder (Windows: Explorer) auf die Arbeitsfläche in der Mitte des Fensters ziehen. Jedes Bild öffnet sich in einem eigenen Fenster; eine Datei, die Siderea Stack nicht lesen kann, wird gemeldet, ohne die übrigen zu stoppen, und andere Ordner werden ignoriert. Bearbeitungsprojekte und Sitzungen (siehe unten) lassen sich genauso ablegen.

### FITS-Header-Informationen

Siderea Stack liest die Aufnahme-Schlüsselwörter eines FITS-Headers in eigene Felder und schreibt sie beim FITS-Export in
normalisierter Form zurück: `EXPOSURE` wird zu `EXPTIME`, `FRAMETYP` zu `IMAGETYP` (geschrieben als Light, Dark, Flat,
Bias oder Dark Flat), und `XBAYROFF` und `YBAYROFF` werden in `BAYERPAT` eingerechnet. Die exportierte Datei nennt das
Muster also ab ihrer ersten Zeile, beide Offsets stehen auf 0. Ein Wert, den Siderea Stack nicht deuten kann, etwa ein
unbekanntes Bayer-Muster wie X-Trans, ein nicht numerischer `GAIN`, ein negativer `EXPTIME` oder eine Zahl, die unendlich oder keine Zahl ist (`INF`, `1E999`), oder ein `IMAGETYP` wie „Snapshot“, bleibt
unverändert im Header stehen. `COMMENT`- und `HISTORY`-Karten, die Kommentare hinter den Werten und Karten mit mehr als
80 Zeichen werden nicht übernommen. Zahlen dürfen `D` als Exponentenbuchstaben tragen (`1.8D2` ist 180).

### XISF

Siderea Stack liest und schreibt monolithische XISF-Dateien. Das Öffnen funktioniert wie bei FITS: Ganzzahlen werden über den
vollen Bereich des Datentyps skaliert, Gleitkommawerte unverändert übernommen. Der XISF-Export schreibt 32-Bit-
Gleitkomma und legt die Aufnahmedaten als FITS-Schlüsselwörter in den Header. Die exportierte Datei liefert beim Öffnen
also genau dieselben Pixel und dieselben Informationen zurück. Die Schlüsselwörter folgen den FITS-Regeln: Zeichen
außerhalb von ASCII werden zu „?“ (ein Filter *Hα* wird als *H?* geschrieben), und Header-Einträge mit mehr als 80
Zeichen oder Namen mit mehr als acht Zeichen werden nicht übernommen. COMMENT- und HISTORY-Schlüsselwörter werden wie
bei FITS nicht übernommen. Komprimierte XISF-Dateien (zlib, LZ4, zstd) und Dateien
mit verschränkten Kanälen sowie 16- oder 32-Bit-Dateien in Big-Endian-Byte-Reihenfolge lassen sich noch nicht öffnen;
speichere sie in PixInsight unkomprimiert, planar und Little-Endian neu oder exportiere sie dort als FITS.

### Weltkoordinaten (WCS)

Ein FITS- oder XISF-Header kann angeben, welche Himmelsposition jedes Pixel zeigt (das Ergebnis eines Plate Solves).
Siderea Stack liest das als Weltkoordinaten des Bildes und schreibt es beim FITS- oder XISF-Export zurück. Verstanden werden
die gnomonische Projektion (`CTYPE1 = 'RA---TAN'`, `CTYPE2 = 'DEC--TAN'`, mit dem Suffix `-SIP`, wenn ein
Verzeichnungspolynom in den Karten `A_`, `B_`, `AP_` und `BP_` folgt, bis Ordnung 9), der Referenzpunkt (`CRVAL`,
`CRPIX`) und die Matrix als `CD1_1` bis `CD2_2`, als `CDELT` mit `PC` oder als `CDELT` mit `CROTA2`. Der Himmel muss
ICRS oder FK5 zur Epoche J2000 sein (`RADESYS`, `EQUINOX`), die Einheit Grad. Beim Export schreibt Siderea Stack immer die
`CD`-Form und `RADESYS = 'ICRS'`.

Header-Karten, die nicht passen, etwa eine andere Projektion, ein anderes Äquinoktium oder ein fehlender Referenzpunkt,
werden nicht gedeutet und bleiben unverändert im Header stehen. Siderea Stack hat dann keine Weltkoordinaten für das Bild.

FITS zählt Pixel ab 1 und Zeilen von der Unterkante des Bildes; die XISF-Schlüsselwörter folgen derselben Regel, obwohl
XISF die oberste Zeile zuerst speichert; nur eine FITS-Datei mit `ROWORDER = 'TOP-DOWN'` zählt die Zeilen von oben.
Siderea Stack rechnet in beide Richtungen um, damit andere Programme eine exportierte Datei richtig lesen.

Ein Stack, der gemacht wurde, nachdem sein Referenz-Frame im [Schritt Analyse](./analyze#was-im-bild-ist) gelöst war, trägt die Weltkoordinaten dieses
Frames im Header seines FITS-Ergebnisses und in jedem FITS- oder XISF-Export davon, sodass andere Programme ihn beschriften können. Der Stack hat das Pixelraster
des Referenz-Frames (jedes Light wird darauf ausgerichtet, nichts wird beschnitten oder skaliert); die Koordinaten sind also unverändert die des Referenz-Frames. Ein Stack
ohne gespeicherte, gültige Lösung seines Referenz-Frames hat keine. Siehe [Das Ergebnis](./stacking#das-ergebnis).

Die Module Zuschneiden, Drehen und Spiegeln sowie Binning und Skalieren führen die Weltkoordinaten mit den Pixeln mit.
Enthält ein Header Koordinaten, die Siderea Stack nicht deuten kann, entfernen diese Module die Karten, statt falsche
zurückzulassen.

### Zeigerichtung und Optik

Aufnahmeprogramme schreiben, wohin das Teleskop gezeigt hat und womit aufgenommen wurde. Siderea Stack liest diese Hinweise in
eigene Felder und schreibt sie beim Export zurück; sie helfen nur, die Position des Bildes schneller zu finden, und
sind nie Voraussetzung.

| Angabe | FITS-Karte | Hinweise |
|--------|------------|----------|
| Zeigerichtung | `RA`, `DEC`, sonst `OBJCTRA`, `OBJCTDEC` | Grad (`83.82`) oder Stunden und Grad als Text (`'05 35 17.3'`, `'05:35:17'`, `'-05 23 28'`). Eine einzelne Zahl in `OBJCTRA` zählt als Grad. Der Export schreibt `RA` und `DEC` in Grad und `OBJCTRA` und `OBJCTDEC` als Text. XISF-Dateien ohne diese Schlüsselwörter nutzen die Eigenschaften `Observation:Center:RA` und `Observation:Center:Dec` (Grad). |
| Objekt | `OBJECT` | |
| Brennweite | `FOCALLEN` | Millimeter. XISF: fehlt das Schlüsselwort, die Eigenschaft `Instrument:Telescope:FocalLength` (Meter). Eine Kamera-RAW-Datei liefert die Objektivbrennweite aus ihren EXIF-Daten (nicht das Kleinbildäquivalent); sie wird als `FOCALLEN` geschrieben, wenn ein Stack die RAW-Frames in FITS umwandelt. |
| Pixelgröße | `XPIXSZ`, sonst `PIXSIZE1`, `PIXSIZE` | Mikrometer. XISF: `Instrument:Sensor:XPixelSize`. |
| Binning | `XBINNING`, `YBINNING` | Ganze Zahlen ab 1. |

Aus Pixelgröße, Binning und Brennweite schätzt Siderea Stack den Abbildungsmaßstab: 206,265 × Pixelgröße × Binning ÷
Brennweite Bogensekunden pro Pixel. Aufnahmeprogramme unterscheiden sich darin, ob die Pixelgröße das Binning schon
enthält; das Ergebnis ist also ein erster Schätzwert und kein Messwert. Ein Wert, der null, negativ oder keine Zahl ist,
wird nicht verwendet und bleibt unverändert im Header stehen.

### Gain, Elektronen-Gain und ISO

Drei Header-Werte beschreiben, wie eine Kamera verstärkt, und es sind nicht dieselben Zahlen. Der **Gain** ist die Einstellung der Kamera (FITS `GAIN`, zum Beispiel 120 bei N.I.N.A. oder einer ZWO-Kamera). Der **Elektronen-Gain** ist die Konversionsverstärkung in e⁻/ADU (FITS `EGAIN`, XISF `Instrument:Camera:Gain`, zum Beispiel 0,25): eine Eigenschaft der Kamera, die Siderea Stack in der Datei behält, aber nicht vergleicht. Der **ISO** (`ISOSPEED`, auch aus Kamera-RAW-Dateien gelesen) ist die Einstellung einer DSLR, die keinen Gain hat. Die Prüfungen für Darks, Flats und Bias-Frames und die [Master-Zuordnung](./window#master-bibliothek) vergleichen den Gain; nennt keine der beiden Seiten einen Gain, vergleichen sie stattdessen den ISO (ISO-800-Darks passen nicht zu ISO-1600-Lights). Ein Gain wird nie mit einem ISO verglichen, und ein Frame, das keines von beiden nennt, wird nicht beurteilt. Die Sensortemperatur (`CCD-TEMP`) ist der Messwert des Sensors. Die Temperatur des Kameragehäuses, die manche RAW-Dateien enthalten, ist Umgebungsluft und nicht der Sensor; Siderea Stack verwendet sie deshalb nicht als Sensortemperatur, und die Dark-Prüfung ignoriert sie.

### Kamera-RAW als Sensordaten

**Ablage → Sensor-Rohdaten öffnen…** öffnet eine Kamera-RAW-Datei so, wie ein FITS-Frame einer Astrokamera aussieht: ein
einzelnes Graustufenbild, das noch das Bayer-Mosaik enthält. Schwarz- und Weißpunkt sind angewendet, ein Frame ohne
Licht liegt also bei etwa 0 und volle Sättigung ist 1; Bayer-Muster, Belichtungszeit, ISO, Sensortemperatur und
Aufnahmedatum bleiben als Header-Informationen erhalten und werden beim FITS-Export mitgeschrieben. Mit dem Modul
[Debayer](../modules/debayer) entwickelst du daraus ein Farbbild. Das Aufnahmedatum (DATE-OBS) ist die Uhrzeit der
Kamera, nicht UTC: RAW-Dateien enthalten keine Zeitzone.

Der [Schritt Stacken](./stacking) liest Kamera-RAW immer auf diese Weise, damit sich Darks, Flats und Bias-Frames vor
dem Debayern anwenden lassen.

Unterstützt werden Kameras mit Bayer-Sensor (Rot-, Grün- und Blaufilter). Fujifilm-X-Trans- und Foveon-Sensoren werden
nicht unterstützt, ebenso wenig DNG-Dateien mit verlustbehafteter oder Deflate-Kompression. Der abgedeckte Rand des
Sensors wird abgeschnitten.

## Projektordner

Ein Projekt (**Ablage → Projekt sichern**) ist ein Ordner. Er enthält `project.siderea`, eine kleine Textdatei im
JSON-Format, und fünf Unterordner für alles, was Siderea Stack für das Projekt erzeugt: `cache`, `masters`, `results`,
`export` und `logs`. Siderea Stack legt die Unterordner beim Anlegen des Projekts an und beim Öffnen erneut, falls einer fehlt. Zum
Öffnen eines Projekts wählst du seinen Ordner (**Ablage → Projekt öffnen…**).

**Projekt sichern** speichert auch, was du offen hast: jedes Bildfenster auf jeder Arbeitsfläche mit Platz, Zoom und den angewendeten Schritten, die Namen der Arbeitsflächen, das vorderste Fenster und den Workflow-Schritt, in dem du bist. Sie liegen in `workspace.sidereasession` im Projektordner (dasselbe Format wie [Sitzungen](#sitzungen)). Öffnest du das Projekt, kommen die Fenster so zurück, wie du sie gespeichert hast, auch nach einem Neustart der App. Ein Bild ohne eigene Datei, etwa ein Stack-Ergebnis, wird als Verweis auf seine Ergebnisdatei in `results` gespeichert, relativ zum Projektordner; behalte diese Datei. Ein Projektordner, den du kopierst oder verschiebst, findet seine eigenen Ergebnisse. **Projekt sichern** ist verfügbar, solange ein Projekt offen ist, auch wenn sich nur die Fenster geändert haben. Für die Fenster musst du es aber nicht drücken: Sie werden auch von selbst gespeichert, kurz nachdem du eines öffnest, schließt, verschiebst oder in der Größe änderst, einen Schritt anwendest oder zurücknimmst, auf der Maske malst, zoomst oder scrollst oder den Workflow-Schritt wechselst, wenn du das Projekt schließt oder ein anderes öffnest und beim Beenden. Konnten beim Öffnen des Projekts nicht alle Fenster wiederhergestellt werden (etwa eine Datei auf einem nicht angeschlossenen Laufwerk), werden die Fenster nicht automatisch gespeichert, bis du selbst **Projekt sichern** wählst, damit nichts verloren geht.

`project.siderea` enthält den Projektnamen, die Version des Dateiformats und für jeden Frame, wo die Datei liegt und zu
welcher Gruppe sie gehört: Lights, Darks, Flats, Bias oder Unsortiert. Die Frames selbst werden weder in den
Projektordner kopiert noch verändert.

- **Gruppen bleiben, wie du sie eingestellt hast.** Ein Frame, den du in eine andere Gruppe verschoben hast, bleibt dort,
  wenn du das Projekt wieder öffnest, auch wenn sein Header (`IMAGETYP`) etwas anderes sagt.
- **Verschobene Frames werden wiedergefunden.** Neben dem Pfad speichert das Projekt für jede Datei ein macOS-Lesezeichen.
  Siderea Stack öffnet damit die Frames, ohne erneut nach Zugriff zu fragen, und findet auch eine Datei, die du nach dem
  Sichern verschoben oder umbenannt hast. Unter Windows speichert das Projekt nur den Pfad; einen verschobenen Frame findest du mit **Fehlende Frames suchen…** wieder.
- **Fehlende Frames gehen nicht verloren.** Ist eine Datei weg oder nicht lesbar, öffnet sich das Projekt trotzdem, und
  der Frame ist als fehlend markiert. Sicherst du das Projekt erneut, bleibt sein Verweis erhalten. Liegt die Datei beim
  nächsten Öffnen wieder an ihrem Platz, ist sie wieder ein Frame ihrer Gruppe.
- **Sessions bleiben erhalten.** Hast du einen Frame von Hand einer Session zugewiesen, steht in `project.siderea` für ihn das Feld `session`: die ID der Session oder `all` für Alle Sessions. Flats, Darks und Bias, die du **zwei oder mehr** Sessions zugewiesen hast, haben stattdessen das Feld `sessions`, die Liste der IDs. Ein Frame ohne eines von beiden folgt der Regel seiner Gruppe: Lights und unsortierte Frames gehören zur Session der Nacht, in der sie aufgenommen wurden (die ID `night-2026-04-20` für die Nacht, die an diesem Abend begann; `nodate` ohne lesbares `DATE-OBS`), Flats, Darks und Bias zu allen Sessions. Selbst angelegte Sessions sowie umbenannte oder aus dem Stack genommene Nächte stehen im Feld `sessions` mit `id` und `name` (eine Nacht hat zusätzlich `night`; `excluded: true` kennzeichnet eine aus dem Stack genommene Session und wird nur dann geschrieben). Das Feld `flatOverrides` listet die Lights, die [ohne Flat laufen](/de/guide/stacking#flats-aus-der-ubersicht-zuweisen): Jeder Eintrag hat die `session`, für deren Lights er gilt, den `filter` (klein geschrieben, fehlt bei Lights ohne Filter) und die `source` `none`. Die Formatversion bleibt 1. Dateien, die vor dieser Ordnung gesichert wurden, öffnen sich mit den Regeln oben und werden mitgenommen: Eine Zuweisung an eine Nacht ohne Lights wird zu Alle Sessions (eine Zuweisung an eine selbst angelegte Session bleibt, mit oder ohne Lights), ein Flat, das seiner Nacht folgte, liegt in Alle Sessions, und die Wahl, das Flat einer anderen Session zu verwenden (eine `source`, die eine Session-ID ist), wird zur Zuweisung dieser Flats an die Session. Dateien, die vor den Sessions gesichert wurden, haben keins dieser Felder; ein Projekt, das nichts davon nutzt, schreibt keins. Die Nacht selbst wird nicht gespeichert, sie folgt der im Projekt gespeicherten Zeitzone (siehe unten). Siehe [Sessions](/de/guide/window#sessions).
- **Die Zeitzone der Nächte bleibt erhalten.** `project.siderea` hat das Feld `timeZone`, den Namen der Zeitzone (etwa `Europe/Berlin`), in der eine Nacht von Mittag bis Mittag dauert. Ein Projekt, das auf einem Rechner in einer anderen Zone geöffnet wird, behält seine Nächte und damit die Namen, Ausschlüsse und Zuweisungen seiner Sessions. Dateien, die vorher gespeichert wurden, öffnen sich wie bisher in der Zeitzone des Rechners; ebenso eine Datei mit einem Namen, den dieser Rechner nicht kennt. Die Formatversion bleibt 1.
- **Entscheidungen zu Mastern bleiben erhalten.** Für den Bias, jede Dark-Belichtungszeit und jeden Flat-Filter speichert `project.siderea` das Feld
  `masterChoices`: pro Eintrag die Art (`kind`), den Satz (`set`: der Filter eines Flats, die Belichtungszeit eines Darks in Sekunden; beim Bias keiner) und entweder die ID des Masters (aus dem Projekt oder der Bibliothek), den du angenommen hast, oder dass du keinen verwenden
  willst. Ein Master ohne Eintrag ist unentschieden. Dateien, die vor diesem Feld gesichert wurden, haben schlicht keins,
  ein Eintrag ohne `set` (aus einer älteren Version) gilt für den einen Satz seiner Art, und ein Eintrag für einen Typ, den diese Version nicht kennt, wird ignoriert.
- Beim Öffnen eines Projekts werden nur die Header der Frames gelesen, nicht ihre Pixel.
- **Logs sind reiner Text.** Jeder Stacking-Lauf schreibt `logs/stack-<Datum>-<Uhrzeit>Z.log`, der Start in UTC (ein zweiter Lauf in derselben Sekunde bekommt `-2`). Die Datei gibt es vom Start des Laufs an; sie wird atomar ersetzt, sobald der Lauf etwas meldet. Bis zum Ende steht darin *Run in progress* mit der Zeit der letzten Aktualisierung, und ein Absturz lässt sie bis zum letzten Ereignis zurück. Es ist englischer Text im Stil des WBPP-Logs von PixInsight: der Lauf und seine Einstellungen, die Frame-Gruppen, dann ein Block pro Schritt mit Startzeit, Frame-Zahl, Dauer und Cache-Nutzung, die übersprungenen Frames, Tabellen pro Frame (**Star alignment** mit Sternen, Zuordnungen und Umrechnung, **Normalization**, **Pixel rejection counts**) und das Ergebnis. Siehe [Das Lauf-Log](/de/guide/stacking#das-lauf-log). Siderea Stack liest die Dateien nie zurück und löscht sie nie.

Ein Projekt, das eine neuere Version von Siderea Stack gesichert hat, lässt sich nicht öffnen; Siderea Stack sagt das, statt zu
raten. Dasselbe gilt für einen Ordner ohne Datei `project.siderea`. Projekte, die frühere Versionen als einzelne
`.siderea`-Datei gesichert haben, werden nicht umgewandelt; lege das Projekt neu an.

## Zwischenstände

**Ablage → Zwischenstand sichern** (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>S</kbd>) speichert den aktuellen Stand des vorderen Bildes ohne Dialog als Kopie und öffnet die Kopie als neues Bildfenster, sodass du damit weiterarbeiten kannst. Gedacht ist es für schnelle Zwischenstände, nicht für den Export. Die Kopie liegt neben der Datei, aus der das Bild geladen wurde, und heißt `<Name>_v01`, dann `_v02` und so weiter (die nächste Nummer nach der höchsten im Ordner; ein Zwischenstand von `M31_v02.fits` wird `M31_v03.fits`).

Der Kopier-Knopf in der Symbolleiste (rechts vom Disketten-Knopf) und **Ablage → Zwischenstand sichern unter …** (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>) öffnen zuerst einen kleinen Dialog: den **Namen** (wie oben vorgeschlagen; die Endung des Formats steht hinter dem Feld), den **Ort** (der Ordner der Datei, mit **Auswählen …** nimmst du einen anderen) und das Kästchen **Kopie gleich öffnen**, das standardmäßig an ist. Einen Namen, den es im Ordner schon gibt, ersetzt das Programm nicht: Der Dialog sagt es, und **Sichern** bleibt aus.

- **Gleiches Format.** Ein FITS-Bild wird als FITS gespeichert, ein XISF-Bild als XISF, in voller Auflösung mit den Werten, wie sie sind (32-Bit-Gleitkomma), und dem Dateikopf. Ein Bild aus einer TIFF-, PNG-, JPEG- oder Kamera-RAW-Datei und ein Bild ohne Datei werden als FITS gespeichert, weil FITS und XISF die linearen Werte verlustfrei halten.
- **Keine Datei als Nachbar.** Ein Bild ohne eigene Datei, etwa das Stack-Ergebnis eines Projekts, fragt im Dialog nach Name und Ort, auch bei **Zwischenstand sichern**. Das tut auch ein Bild, das du aus dem Ordner `results` des Projekts geöffnet hast, aus der Ergebnisliste oder aus einem Vergleich. Der Dialog schlägt den Export-Ordner vor, nie den Ordner `results` des Projekts: Jede FITS-Datei dort gilt als fertiger Stack.
- **Das Original bleibt.** Das Fenster, aus dem du gespeichert hast, behält seine Schritte und seinen Verlauf; der Zwischenstand öffnet sich als eigenes Bild ohne Verlauf.

## Bearbeitungsprojekte

**Ablage → Bearbeitungsprojekt sichern…** speichert, wo du in einer Bearbeitung stehst: das Originalbild und die
angewendeten Schritte mit den jeweiligen Werten. **Ablage → Bearbeitungsprojekt öffnen…** (oder der auf die Arbeitsfläche gezogene Ordner) öffnet es wieder und wendet
die Schritte erneut an, sodass du weiterarbeiten oder einen Schritt zurückgehen kannst. Ein Bearbeitungsprojekt ist ein
Ordner namens `<Name>.sidereaedit`, den der Finder als eine Datei zeigt (Windows zeigt einen Ordner).

- **Eine geöffnete Datei wird nicht kopiert.** Das Projekt merkt sich, wo sie liegt, auf dem Mac auch über ein macOS-Lesezeichen,
  und findet sie nach dem Verschieben oder Umbenennen wieder (unter Windows kennt es nur den Pfad). Ist sie wirklich weg, sagt Siderea Stack, welche Datei fehlt.
  Eine Kamera-RAW-Datei, die du als Sensordaten geöffnet hast, wird wieder als Sensordaten geöffnet. Über den Pfad
  findet Siderea Stack das Original nur, solange macOS den Zugriff darauf noch erlaubt; ohne brauchbares Lesezeichen gilt
  eine verschobene Datei oder eine an einem Ort, den Siderea Stack nicht mehr lesen darf, als fehlend.
- **Ein fertiger Stack hat keine Datei.** Das Projekt legt deshalb eine FITS-Kopie davon im Ordner ab. Kopierst du das
  Projekt auf einen anderen Rechner, nimm den ganzen Ordner mit.
- **Die Schritte werden neu angewendet, nicht als Pixel gespeichert,** das Projekt bleibt also klein. Lässt sich ein
  Schritt nicht anwenden, etwa weil eine neuere Version das Modul nicht mehr hat oder die gespeicherten Werte abgelehnt
  werden, hält Siderea Stack dort an, nennt den Schritt und behält die Schritte davor. Hat ein Schritt für einen Parameter
  keinen gespeicherten Wert, weil der Parameter erst nach dem Sichern dazukam, gilt dessen Standardwert. Passt ein
  gespeicherter Wert nicht mehr zu seinem Parameter (andere Art von Wert oder eine Menü-Auswahl, die es nicht mehr
  gibt), rät Siderea Stack nicht, sondern lehnt den Schritt ab und nennt den Parameter. Werte für Parameter, die es nicht
  mehr gibt, werden ignoriert.
- **Eine gemalte Maske ist eine eigene Datei** im Ordner: `masks/mask-1.sdmask` (und `mask-2.sdmask` …, eine je verschiedener Maske),
  die `project.json` nennt, siehe [Gemalte Maske](/de/guide/masks#gemalte-maske). Fehlt eine solche Datei oder ist sie beschädigt, sagt Siderea Stack, welche.
- Ein Projekt, das eine neuere Version von Siderea Stack gespeichert hat, lässt sich nicht öffnen; Siderea Stack sagt das, statt zu raten.

Der Rückgängig-Verlauf einer Bearbeitung gehört nicht zum Projekt: Nach dem Öffnen erscheinen die Schritte wieder im Verlauf und lassen sich einzeln zurücknehmen.

## Sitzungen

**Ablage → Sitzung sichern…** speichert alle [Bildfenster](/de/guide/window#bildfenster) auf einmal: ihren Platz auf der
Bildfläche, Größe und Zustand (minimiert, eingerollt, maximiert), Zoom und Ausschnitt und je ein Bearbeitungsprojekt, das
das Bild wieder aufbaut. **Ablage → Sitzung öffnen…** (oder der auf die Arbeitsfläche gezogene Ordner) fügt diese Fenster der Bildfläche hinzu; schon offene Fenster bleiben.
Eine Sitzung ist ein Ordner namens `<Name>.sidereasession`, den der Finder als eine Datei zeigt (Windows zeigt einen Ordner), mit einem
Bearbeitungsprojekt-Ordner je Fenster darin.

- Alles, was über [Bearbeitungsprojekte](#bearbeitungsprojekte) gesagt ist, gilt für jedes Fenster: Dateien werden nicht
  kopiert, ein fertiger Stack liegt als FITS-Kopie im Ordner, und die Schritte werden beim Öffnen neu angewendet.
- Lässt sich ein Fenster nicht wiederherstellen, etwa weil seine Originaldatei fehlt, stellt Siderea Stack die übrigen wieder
  her und nennt die Probleme in einer Meldung.
- Eine Sitzung, die eine neuere Version von Siderea Stack gespeichert hat, lässt sich nicht öffnen; Siderea Stack sagt das, statt zu raten.

## Master-Frames

Ein Master-Frame ist eine FITS-Datei, die Siderea Stack mit `MASTER = T` kennzeichnet. Neben den üblichen
Aufnahme-Schlüsselwörtern (`IMAGETYP`, `EXPTIME`, `GAIN`, `CCD-TEMP`, `FILTER`, `BAYERPAT`) enthält ihr Header `NCOMBINE`
(aus wie vielen Frames er entstand), `DATE` (wann er erzeugt wurde, UTC), `INSTRUME` (die Kamera, aus den Frames
übernommen) und bei einem Dark mit abgezogenem Bias `BIASSUB = T`. Ein Master aus RAW-Frames der Kamera trägt außerdem `TIMESYS = 'LOCAL'`: Sein `DATE-OBS` ist die Uhrzeit der Kamera, die keine Zone hat, so übernommen, wie die Frames sie schrieben, und Siderea Stack liest seine Nacht in UTC statt in der Zeitzone des Projekts. Ein Master ohne diese Karte hat ein `DATE-OBS` in UTC, wie jede FITS-Datei. Die [Master-Bibliothek](./window#master-bibliothek)
liest genau diese Angaben aus dem Header und nie die Pixel. Sie hält von jedem Master eine FITS-Kopie, dazu eine kleine
`index.json` neben den Kopien. Ist der Index beschädigt oder wurde eine Kopie von Hand hinzugefügt oder gelöscht,
stellt Siderea Stack ihn aus den FITS-Headern wieder her; nur die Namen, die du den Mastern gegeben hast, gehen dabei
verloren. Eine Bibliothek, die eine neuere Version von Siderea Stack gespeichert hat, wird nur gelesen und nie verändert:
Die Master werden aus ihren Headern aufgelistet, Hinzufügen, Umbenennen und Entfernen werden aber abgelehnt.

## Exportieren

Der Schritt **7 Export** schreibt das Bild des aktiven Fensters; die Einstellungen stehen unter [Der Schritt Export](./window#der-schritt-export).
Die Dateien landen im Ordner `export` des Projekts, solange du keinen anderen Ordner wählst.

| Format | Bittiefe | Endung | Wofür |
|--------|----------|--------|-------|
| FITS | 32-Bit-Gleitkomma | `.fits` | Lineare Daten exakt erhalten, z. B. für andere Astro-Software. Werte außerhalb von 0–1 bleiben erhalten. |
| XISF | 32-Bit-Gleitkomma | `.xisf` | Dasselbe für PixInsight. Werte außerhalb von 0–1 bleiben erhalten. |
| TIFF | 32-Bit-Gleitkomma | `.tif` | Weiterarbeiten in einem anderen Programm ohne großen Genauigkeitsverlust. Die Werte werden auf 0–1 begrenzt. |
| TIFF | 16 Bit | `.tif` | Drucken und Weiterarbeiten an einem fertigen, gestreckten Bild. |
| PNG | 16 Bit | `.png` | Teilen eines fertigen, gestreckten Bildes ohne Verlust. |
| JPEG | 8 Bit | `.jpg` | Teilen im Web und in Nachrichten; kleine Dateien, Qualität 50–100 %. |

Mit **Stretch: Linear** werden die Pixeldaten so geschrieben, wie sie sind. Ein lineares Bild sieht in anderen Programmen
fast schwarz aus, deshalb beginnen die Formate, die zum Ansehen gedacht sind (16-Bit-TIFF, PNG, JPEG), mit **Wie angezeigt**;
das schreibt das Bild so, wie die Leinwand es zeigt. Die Größe lässt sich auf eine lange Kante in Pixeln verkleinern;
FITS- und XISF-Dateien, die aus einem verkleinerten Bild geschrieben werden, enthalten die gemittelten Pixel, nicht die
Originaldaten.
