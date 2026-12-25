# Was ist neu

Was sich für dich in jeder Version von Siderea Stack geändert hat, die neueste zuerst. Siderea Stack für den Mac und Siderea Viewer für
iPhone und iPad haben dieselbe Versionsnummer.

Die Windows-App nutzt dieselben Nummern. Eine Zeile, die mit **Nur Windows:** beginnt, betrifft allein die Windows-App; die
übrigen Zeilen gelten für die Mac-App und die Viewer-App, und die Windows-App hat sie in derselben Version, sofern eine
Zeile nichts anderes sagt. Windows hat keine 0.5.1 (dort folgt 0.5.2 auf 0.5.0) und keine 0.6.2 bis 0.6.4 (dort folgt 0.7.0 auf 0.6.1 und bringt deren Neuerungen mit), die Mac-App hat keine 0.8.1 (dort folgt 0.8.2 auf 0.8.0) und begann mit 0.2.0 und 0.2.1, vor der
ersten Mac-Version weiter unten. Das Badge unter jeder Version zeigt, welche Apps sie haben: **Mac** und **Windows**, oder
**Nur Mac** / **Nur Windows**, bis die andere App nachgezogen hat.

## 1.0.2 — 2026-12-25

<Badge type="tip" text="macOS · Windows · Linux" />

### Verbessert

- **Überlagerungen und Frame-Bericht im Design der Suite**: Die Abdunklung außerhalb eines Zuschnitts, die Beschriftungen auf dem Bild und der Exportrahmen nutzen in jeder Erscheinung die gemeinsamen Carbon-Werte (in **Rotlicht** dunkler), und der Frame-Bericht druckt seinen Akzent im dunkleren Orange von Carbon.

## 1.0.1 — 2026-12-24

<Badge type="tip" text="macOS · Windows · Linux" />

### Neu

- **Installieren und aktualisieren über Siderea Launcher**: ab dieser Version kann Siderea Launcher Siderea Stack unter macOS, Windows und Linux installieren und aktuell halten. Jedes Update ist signiert, und der Launcher prüft die Signatur, bevor er etwas installiert.

## 1.0.0 — 2026-12-24

<Badge type="tip" text="macOS · Windows · Linux" />

### Neu

- **Eine App für macOS, Windows und Linux**: Siderea Stack ist auf einem neuen Kern neu gebaut und läuft auf allen drei Systemen mit denselben Schritten, Modulen und Dateiformaten. Alles unterhalb dieser Version beschreibt die früheren Mac- und Windows-Apps; ab hier gilt eine Zeile für jedes System, außer sie beginnt mit **Nur macOS:**, **Nur Windows:** oder **Nur Linux:**. Siehe [Erste Schritte](/de/guide/getting-started).
- **Eine Menüleiste mit jedem Befehl und Kurzbefehlen für jedes System**: Die Menüs **Datei**, **Bearbeiten**, **Ansicht**, **Bild**, **Frame**, **Stack**, **Fenster** und **Hilfe** enthalten die Befehle der App, mit den Kurzbefehlen der Mac-App (<kbd>⌘</kbd>) und ihren Formen mit <kbd>Strg</kbd> und <kbd>Alt</kbd> unter Windows und Linux, wo die Menüs in einer Leiste unter der Titelleiste stehen; [Barrierefreiheit](/de/guide/accessibility#tastatur) listet sie alle auf. **Datei** öffnet, ergänzt und leert die Frames eines Projekts, **Frame** wirkt auf die gewählten Frames, **Stack** bricht einen Lauf ab oder öffnet die Varianten aus jedem Schritt, und im Hilfefenster geht **Hilfe** zurück, vorwärts und sucht. FITS- und XISF-Bilder, Bearbeitungsprojekte und Sessions öffnen Siderea Stack aus dem Dateimanager (Doppelklick oder **Öffnen mit**).
- **Eingebaute Hilfe**: Das Menü **Hilfe** (<kbd>⌘</kbd><kbd>?</kbd> / <kbd>Strg</kbd><kbd>?</kbd>), der Info-Knopf jedes Schritts und der Einstellungen jedes Moduls und **Alle Neuerungen ansehen** auf der Startseite öffnen diese Seiten in einem eigenen Fenster, ohne Internet. Die Tastenkürzel stehen für macOS und für Windows und Linux da. Siehe [Einstellungen](/de/guide/settings).

## 0.9.1 — 2026-12-23

<Badge type="warning" text="Nur Mac" />

### Geändert

- **Lizenzen**: Siderea nutzt LibRaw, das Kamera-RAW-Dateien liest, jetzt unter der LGPL 2.1 statt der CDDL 1.0 (LibRaw bietet beide an); die LGPL passt zur GPL 3.0 von Siderea. Siehe [Lizenzen](/de/guide/licenses#libraw).

### Behoben

- **Nur Mac:** **Projekt sichern**: Ein Stack-Ergebnis, das mit dem Projekt zurückkam oder das du aus der Ergebnisliste geöffnet hast, bleibt an den Projektordner gebunden; ein kopiertes oder verschobenes Projekt öffnet sein eigenes Ergebnis. Siehe [Projektordner](/de/guide/file-formats#projektordner).
- **Nur Mac:** **Zwischenstand sichern**: Ein Ergebnis, das du aus dem Ordner `results` des Projekts, aus der Ergebnisliste oder aus einem Vergleich geöffnet hast, bekommt seine Kopie nicht mehr in diesen Ordner geschrieben, wo sie als fertiger Stack gezählt hätte; der Dialog fragt nach dem Ort und schlägt den Export-Ordner vor. Siehe [Zwischenstände](/de/guide/file-formats#zwischenstande).
- **Kurven**: Ein Bearbeitungsprojekt oder eingefügte Schritte mit einem Schritt **Kurven** öffnen wieder mit den gesicherten Kurven; der Schritt schlug vorher mit „Der gespeicherte Wert von „Kurve“ passt nicht zu diesem Parameter.“ fehl. Siehe [Bearbeitungsprojekte](/de/guide/file-formats#bearbeitungsprojekte).
- **Nur Mac:** **Schritte einfügen**: Einfügen verhält sich jetzt wie das Anwenden von Hand: ein eingefügtes **Sterne entfernen** öffnet sein Sternbild, ein eingefügter **Zuschnitt** setzt die Zuschnitt-Ränder zurück, und ein **Widerrufen** nimmt das ganze Einfügen auch nach dem Schließen und erneuten Öffnen des Projekts zurück. Siehe [Schritte auf ein anderes Bild übertragen](/de/guide/window#schritte-auf-ein-anderes-bild-ubertragen).

## 0.9.0 — 2026-12-07

<Badge type="warning" text="Nur Mac" />

### Neu

- **Nur Mac:** **Rotlicht**: ein viertes Farbschema für die Nacht am Teleskop, jede Farbe der App ein Rot auf fast Schwarz; Siderea Viewer hat es als Mond-Knopf über der Projektliste. Das Bild behält seine Farben, und die eingebaute Hilfe wird mit der App rot. Siehe [Einstellungen](/de/guide/settings).

### Verbessert

- **Nur Mac:** **Größere Schrift und Bedienelemente**: Die App nutzt jetzt die Maße der ganzen Siderea-Suite. Text ist 13 pt statt 11,5 groß, nichts ist kleiner als 11, Schaltflächen und Felder sind höher, das Werkzeugpanel startet breiter und die Statusleiste ist niedriger. Abschnittsüberschriften stehen nicht mehr in Großbuchstaben. **Textgröße** in den [Einstellungen](/de/guide/settings) skaliert von dort aus.
- **Nur Mac:** **Ein Aussehen für die Suite**: Schaltflächen haben eine halbfette Beschriftung und werden unter dem Zeiger heller, die Anzeigen und Schaltflächen über dem Bild liegen auf einer dunklen Platte, und alle Symbole liegen auf einem feineren Raster und haben einen dünneren Strich; die Symbole der Symbolleiste sind kleiner.

## 0.8.4 — 2026-11-27

<Badge type="warning" text="Nur Mac" />

### Verbessert

- **Nur Mac:** **RAW-Mosaik**: So heißt jetzt die Kachel **Rohdaten** im Abschnitt **Bild**. Sie öffnet eine Kamera-RAW-Datei als unentwickeltes Bayer-Mosaik, anders als **Öffnen**, das sie entwickelt.
- **Nur Mac:** **Größere Modul-Icons**: in den Kacheln von Linear, Strecken und Feinschliff.

### Behoben

- **Nur Mac:** **In GraXpert öffnen**: Es endet nicht mehr in zwei Fehlermeldungen von macOS, GraXpert startet mit dem geladenen Bild. Siehe [In GraXpert öffnen](/de/guide/graxpert).
- **Nur Mac:** **Ergebnis aus GraXpert**: Es öffnet sich als neues Bild statt als History-Schritt; das gesendete Bild bleibt, wie es ist. Siehe [In GraXpert öffnen](/de/guide/graxpert).
- **Nur Mac:** **Fokusrahmen**: Die Kacheln im Abschnitt **Bild** zeigen ihn nicht mehr alle gleichzeitig, nur noch die Kachel mit dem Tastaturfokus.
- **Nur Mac:** **Kanalverschiebung**: Der Name in der Kachel wird jetzt zwischen „Kanal“ und „verschiebung“ getrennt.
- **Nur Mac:** **Neu in dieser Version**: In der Liste auf der Startseite hat jetzt jede Änderung ihre eigene Überschrift; vorher stand dort **Nur Mac:**, und der erste Eintrag konnte sich wiederholen.

## 0.8.3 — 2026-11-27

<Badge type="warning" text="Nur Mac" />

### Neu

- **Nur Mac:** Eine [Stack-Variante](/de/guide/stacking#stack-varianten) kann jetzt neben ihrer Kalibrierung wählen, welche Sessions sie stackt: Ein Lauf macht den gemeinsamen Stack des Projekts und einen Stack pro Nacht (**Eine Variante pro Session** im Dialog Stack-Varianten legt für jede Session eine Variante an) oder jede andere Kombination, etwa die Nächte 1 und 3. Auch eine Session, die das Projekt aus dem Stack genommen hat, lässt sich wählen. Jede Variante wird auf das Referenz-Frame des Projekts ausgerichtet, auch wenn dieses Frame in einer Session liegt, die die Variante weglässt, und **Diese Variante übernehmen** macht auch die Sessions der Variante zu denen des Projekts.

### Verbessert

- **Nur Mac:** In Linear, Strecken und Feinschliff sind die vier Buttons des Abschnitts **Bild** (Bild öffnen, Exportieren, Sensor-Rohdaten öffnen, In GraXpert öffnen) quadratische Symbol-Kacheln in einer Reihe, mit einem kurzen Namen unter dem Symbol; der Zeiger über einer Kachel zeigt ihren vollen Namen. Exportieren, Rohdaten und GraXpert haben neue Symbole. Siehe [Der Abschnitt Bild](/de/guide/window#der-abschnitt-bild).
- **Nur Mac:** In Linear, Strecken und Feinschliff stehen die Module des Werkzeugbereichs als quadratische Kacheln in Dreierreihen, mit dem Symbol, dem Namen darunter und der Nummer in der Ecke, statt als Liste; mit den Pfeiltasten wanderst du durch sie. Histogram Stretch, Arcsinh Stretch und Kurven öffnen jetzt nur noch ihre eigenen Fenster, mit der Wahl **Maske** und dem Hilfe-Knopf darin, und Arcsinh Stretch hat ein eigenes Symbol. Siehe [Das Fenster](/de/guide/window).
- **Nur Mac:** Die Symbole der Module sind farbig: die Kanäle in Rot, Grün und Blau, Sterne in Gelb und je eine Farbe für Geometrie, Helligkeit und Streckung sowie für Details. Sie erscheinen in den Modulkacheln, im Verlauf und in den Köpfen der Modulfenster (siehe [Farben der Modulsymbole](/de/guide/window#farben-der-modulsymbole)), folgen dem hellen und dem dunklen Erscheinungsbild und werden mit **Kontrast erhöhen** kräftiger; Werkzeugleiste und Menüs bleiben einfarbig.

## 0.8.2 — 2026-11-23

<Badge type="warning" text="Nur Mac" />

### Neu

- **Nur Mac:** **Bearbeiten → Schritte kopieren…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd>) und **Schritte einfügen** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>V</kbd>), auch im Kontextmenü der Verlaufsleiste, kopieren Schritte aus dem Verlauf eines Bildes und wenden sie mit denselben Werten auf andere Bilder an, zum Beispiel um Luminanz- und Farbergebnis gleich zuzuschneiden. Ein **Widerrufen** nimmt das ganze Einfügen zurück. Siehe [Schritte auf ein anderes Bild übertragen](/de/guide/window#schritte-auf-ein-anderes-bild-ubertragen).
- **Nur Mac:** **Bild → Modul anwenden** (<kbd>⌘</kbd><kbd>Return</kbd>) wendet das in den [Moduleinstellungen](/de/guide/window) geöffnete Modul aus jedem Fenster an, auch wenn das Bildfenster den Fokus hat.

### Behoben

- Ein Filter, dessen Lights teilweise kein Aufnahmedatum haben oder in einer Session liegen, die du selbst angelegt hast, auch durch Zusammenführen einer Nacht in sie, behält ein zusammengelegtes Flat für alle seine Lights statt eines Flats pro Nacht; wer in eine Nacht-Session zusammenführt, bleibt in dieser Nacht. Flats ohne Filtername zählen für den Filter der Lights, wenn die Lights von einem Filter sind, und folgen derselben Regel; eine Nacht ohne eigenes Flat nimmt auch das Flat der nächsten Nacht, das keinen Filter nennt. Siehe [Sessions im Stack](/de/guide/stacking#sessions).
- **Nur Mac:** Die Art-[Badges](/de/guide/window#master-bibliothek) der Master (Bias, Dark, Flat) sind besser lesbar: Die Art steht in der normalen Textfarbe, auch in einer ausgewählten Zeile; die Farbe der Gruppe bleibt in Füllung und Rand des Badges.
- Ein Projekt-Master, den ein Stacking-Lauf unter demselben Namen neu baut, hat wieder die Standard-[Gültigkeit](/de/guide/window#gultigkeit-eines-masters) seiner Art, statt den Zeitraum der ersetzten Datei zu behalten.
- In der [Kanalverschiebung](/de/modules/channel-shift) im Modus Automatisch zeigen die Kanal-Vorschauen nicht mehr dauernd „Kanäle werden gemessen …“, wenn das Bild zu wenige Sterne zum Messen enthält; das Feld sagt, dass sich die Kanäle nicht zeigen lassen, und verweist auf die Meldung darüber.
- Der [Vorher-Nachher-Trenner](/de/guide/window#vorher-und-nachher) ist auch dann im Fenster, wenn du die Live-Vorschau einschaltest oder ein Modul öffnest, während du schon in eine Ecke des Bildes hineingezoomt hast; vorher konnte er außer Sicht bleiben, bis du gezoomt oder gescrollt hast.
- Auf einem Retina-Bildschirm erscheint die scharfe Zoom-Vorschau von [Hintergrund neutralisieren](/de/modules/background-neutralization) jetzt, sobald die verkleinerte Vorschau weicher aussähe als der Bildschirm, also bei einem kleineren Zoom als bisher.
- Wechselst du den [Ordner der Master-Bibliothek](/de/guide/settings#master-bibliothek) und verschiebst die Master, bleibt ein Master, dessen Name im neuen Ordner schon vorkommt, im alten Ordner, statt gelöscht zu werden; ein Ordner mit einer anderen Bibliothek oder eine Bibliothek aus einer neueren Version von Siderea Stack wird abgelehnt.
- **Master-Bibliothek → Bibliothek löschen …** löscht nur die Master, die die Bibliothek führt, andere FITS-Dateien im Ordner bleiben; es findet auch Master mit der Endung `.FITS` und ist nicht verfügbar, solange ein Stack läuft.
- Die Zusammenfassung unter einem **Master-Namen** im Schritt Stacken zeigt auch die Belichtungszeit von Flats, und ein Master aus FITS- und RAW-Frames zusammen nimmt sein Aufnahmedatum von dem Frame, der wirklich zuerst aufgenommen wurde.
- **Projekt sichern** behält die offenen Fenster auch, nachdem du auf einer Maske gemalt hast, und ein Ergebnis mit einem Doppelpunkt im Namen öffnet sich mit dem Projekt wieder.
- In der [Kanalverschiebung](/de/modules/channel-shift) verschiebt ein Hotpixel den Schnitt des Sternprofils nicht mehr, und die Kanalabstände zeigen kein −0,00 mehr und folgen der Sprache der App.
- Der Dialog **Zwischenstand sichern unter …** lässt sich in der Größe ändern. Siehe [Zwischenstände](/de/guide/file-formats#zwischenstande).
- Der [Frame-Bericht](/de/guide/window#der-frame-bericht) nennt die App in seinem Kopf.

## 0.8.1 — 2026-11-16

<Badge type="warning" text="Nur Windows" />

Diese Version betrifft nur die Windows-App.

### Behoben

- **Nur Windows:** Im hellen Erscheinungsbild waren die Schilder **Aktuell** und **Vorschau** des [Vorher-nachher-Vergleichs](/de/guide/window#vorher-und-nachher), die Zoomleiste und der Knopf **Auto-Stretch** auf dem Bild hell mit heller Schrift und nicht zu lesen. Sie sind wieder dunkel wie das Bild darunter.

## 0.8.0 — 2026-11-15

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Neu

- Ein Master aus der Liste **Projekt-Master** lässt sich mit einem Klick in die **Master-Bibliothek** verschieben (der Knopf **+** oder **In die Master-Bibliothek verschieben**): Er wird mit Namen und Gültigkeit kopiert und dann aus dem Ordner masters des Projekts gelöscht, und das Projekt nutzt den der Bibliothek. **Zur Master-Bibliothek hinzufügen** kopiert nur. Siehe [Einen Projekt-Master in die Bibliothek verschieben](/de/guide/window#einen-projekt-master-in-die-bibliothek-verschieben).
- Der Ordner der **Master-Bibliothek** lässt sich in den Einstellungen festlegen (**Master-Bibliothek → Ordner**), zum Beispiel auf einer externen Festplatte. Beim Ändern wählst du, ob die Master verschoben, kopiert werden oder du leer beginnst. Siehe [Einstellungen](/de/guide/settings#master-bibliothek).
- Jeder Master in der Master-Bibliothek und in den Projekt-Mastern hat ein **Badge** mit seiner Art (Bias, Dark, Flat) in der Farbe dieser Gruppe in der Frames-Liste.
- Master haben eine **Gültigkeit**: einen Zeitraum von Nächten, jedes Ende auch offen (**Unbegrenzt**), einzustellen in der Master-Bibliothek und in den Projekt-Mastern (auf die Zeile unter einem Master klicken oder **Gültigkeit …**). Darks und Bias sind standardmäßig unbegrenzt, ein Flat gilt ab der Nacht, in der es aufgenommen wurde. Ein Master wird nur für Sitzungen vorgeschlagen, deren Nächte in seinem Zeitraum liegen, du kannst also alte Darks, Bias und Flats beenden, wenn du neue machst oder die Optik änderst. Siehe [Gültigkeit eines Masters](/de/guide/window#gultigkeit-eines-masters).
- **Projekt sichern** speichert jetzt auch die Bilder, die du offen hast, mit Fenstern, Zoom, Schritten, Arbeitsflächen und Workflow-Schritt, und beim Öffnen des Projekts kommen sie genau so zurück, wie du sie gespeichert hast. Die Fenster werden auch von selbst gespeichert, kurz nachdem du sie änderst, und beim Beenden, du musst also nicht ans Speichern denken. Siehe [Projektordner](/de/guide/file-formats#projektordner).
- **Ablage → Zwischenstand sichern** speichert den aktuellen Stand eines Bildes als Kopie neben seiner Datei (`<Name>_v01`, `_v02`, …) im gleichen Format und öffnet sie als neues Fenster, sodass du damit weiterarbeiten kannst. Der Knopf in der Symbolleiste und **Zwischenstand sichern unter …** fragen nach Name, Ordner und danach, ob die Kopie gleich geöffnet werden soll. Siehe [Zwischenstände](/de/guide/file-formats#zwischenstande).
- Die Einstellungen eines Moduls in den Schritten Linear, Strecken und Feinschliff öffnen sich jetzt beim Anklicken in einem Fenster **Moduleinstellungen** neben dem Bild, mit Zurücksetzen, Live-Vorschau und Anwenden. Das Fenster blockiert das Bild nicht. Stretch und Kurven behalten ihre eigenen Fenster. Siehe [Das Fenster](/de/guide/window).
- Die [Kanalverschiebung](/de/modules/channel-shift) zeigt den roten, grünen und blauen Kanal eines Sterns als eigene Graubilder, wie das Bild jetzt ist und mit deinen Einstellungen, damit du siehst, ob die drei Kanäle übereinanderliegen. Ein Sternprofil mit einer Kurve pro Kanal und dem Abstand von Rot und Blau zu Grün in Pixeln macht auch eine Verschiebung um einen Bruchteil eines Pixels sichtbar.

### Verbessert

- **Flats werden pro Nacht gestackt.** Flats eines Filters, die du nicht zugewiesen hast und die in mehreren Nächten aufgenommen wurden, ergeben jetzt einen Master pro Nacht statt eines gemischten Masters. Die Lights einer Nacht nehmen das Flat ihrer Nacht, sonst das der nächsten früheren, sonst das der nächsten späteren Nacht. Was du selbst zuweist, gewinnt weiter. Siehe [Sessions im Stack](/de/guide/stacking#sessions).
- Die Listen **Projekt-Master** und **Master-Bibliothek** nutzen die ganze Breite der Seite, die langen Namens- und Detailzeilen werden also nicht mehr abgeschnitten. In den Einstellungen löscht **Master-Bibliothek → Bibliothek löschen …** nach einer Rückfrage alle Master der Bibliothek und ihren Index.
- Im Schritt Stacken steht unter jedem Feld **Master-Namen** jetzt eine Zusammenfassung (Zahl der Frames, Filter, Belichtungszeit eines Darks oder Flats, Nacht oder Nächte) und **Frames anzeigen** mit der Liste der Frames, die in diesen Master eingehen, damit sich der Name leichter wählen lässt.
- Der **Zuschnitt** hat keinen Modus **Automatisch** mehr: Er hat nichts Brauchbares geschnitten. Der Zuschnitt arbeitet mit den vier Rändern, die du als Rechteck auf das Bild ziehen kannst. Gespeicherte Schritte mit dem alten Modus schneiden nach ihren Rändern.
- Eine laufende Analyse im [Schritt Analysieren](/de/guide/analyze) lässt sich mit **Stoppen** in der Leiste oben anhalten; **Analyse fortsetzen** vermisst die noch fehlenden Frames.
- Wenn du in die Live-Vorschau von [Hintergrund neutralisieren](/de/modules/background-neutralization) hineinzoomst, wird der sichtbare Ausschnitt in voller Auflösung berechnet, statt die verkleinerte Vorschau zu vergrößern, vorher und nachher, mit demselben Trenner. Der [Vorher-Nachher-Trenner](/de/guide/window#vorher-und-nachher) bleibt beim Hineinzoomen im Fenster: Er folgt dem Fensterrand, statt aus dem Bild zu wandern.

### Behoben

- **Nur Windows:** Das Zuschnitt-Rechteck öffnet sich wieder, wenn **Zuschneiden** offen ist; in 0.7.1 bis 0.7.3 tat es das nicht.
- **Zuschneiden** stürzt nicht mehr ab, wenn du das Zuschneide-Rechteck aus dem sichtbaren Bereich zoomst.
- Das Kontextmenü eines Projekt-Masters in der Liste **Projekt-Master** öffnet sich von der ganzen Zeile aus, nicht nur von einem Teil davon.

## 0.7.3 — 2026-11-15

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Verbessert

- Die Apps heißen jetzt anders: Die Mac-App ist jetzt **Siderea Stack**, die App für iPhone und iPad **Siderea Viewer**, damit „Siderea“ die ganze Familie der Apps benennen kann. Die Symbole bleiben, und deine Projekte und Dateien bleiben lesbar. Weil die Mac-App jetzt eine eigene Kennung hat, startet sie mit frischen Einstellungen und einer leeren Liste der zuletzt geöffneten Projekte: Öffne jedes Projekt einmal mit **Projekt öffnen…** und stelle deine Einstellungen in den **Einstellungen** neu ein. Falls du Siderea schon installiert hattest, lösche die alte **Siderea.app** aus dem Ordner **Programme**. Auch Siderea Viewer bekommt eine neue Kennung, deshalb bleibt die alte **Siderea**-App auf iPhone und iPad daneben installiert: Lösche sie und installiere **Siderea Viewer**.
- Die Startseite zeigt unten die Version sowie Datum und Uhrzeit des Builds.
- **Nur Windows:** Auch die Windows-App heißt jetzt **Siderea Stack**. Anders als die Mac-App behält sie ihre Einstellungen und die Liste der zuletzt geöffneten Projekte, der Installer ersetzt den alten Startmenü-Eintrag, und die Programmdatei bleibt `Siderea.exe`. Siehe [Siderea Stack unter Windows](/de/guide/getting-started).

### Behoben

- **Nur Windows:** Texte der deutschen Oberfläche, die in 0.7.2 auf Englisch erschienen (**Einstellungen**, die Tooltips der Statusleiste, die Stack-Warteschlange, Overlay-Presets), sind wieder deutsch.

## 0.7.2 — 2026-11-14

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Neu

- Die **Farbkalibrierung** kann eine Filter- oder Sensorkurve von dir nutzen: **Kurve importieren…** liest eine CSV-Datei mit der Wellenlänge in nm und dem Wert, und die Modi Katalog und Automatisch rechnen sie in Kamera und Filter ein, siehe [Deine eigene Kurve](/de/modules/color-calibration#deine-eigene-kurve).

## 0.7.1 — 2026-11-14

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Neu

- Die **Farbkalibrierung** kann die Sternfarben für deine Kamera und deinen Filter voraussagen: Die neuen Auswahlen **Kamera** und **Filter** (Modi Katalog und Automatisch) bieten nominelle Kurven für einen Farbsensor, einen UV/IR-Sperrfilter und Schmalbandfilter, siehe [Kamera und Filter](/de/modules/color-calibration#kamera-und-filter). Die Standardwerte geben dasselbe Ergebnis wie bisher.

### Verbessert

- Die Sternfarben, die die **Farbkalibrierung** voraussagt, werden über schmale Durchlassbereiche wie H-alpha oder O III jetzt exakt integriert, statt alle 5 nm abgetastet zu werden.

- Die **Dekonvolution** folgt gezogenen Sternen: Streckt ein Nachführfehler oder ein verkippter Sensor alle Sterne gleich, misst das Modul, wie stark und in welche Richtung, und stellt mit einer Unschärfe dieser Form wieder her, sodass die Sterne rund werden, statt gestreckt zu bleiben. **Manuelle PSF** hat dafür **Elliptizität** und **Winkel in Grad** bekommen, um die Form von Hand einzustellen. Siehe [Dekonvolution](/de/modules/deconvolution).

### Behoben

- Overlay-Text verliert keine Teile von Buchstaben mehr, die links oder rechts über seinen Block hinausreichen, etwa ein *j* am Zeilenanfang oder das Ende eines kursiven *f*, und der Schatten von Text mit Kontur fällt jetzt hinter die Kontur, statt sie abzudunkeln. Siehe [Das Overlay](/de/guide/window#das-overlay).
- Ein Logo für das Overlay darf höchstens 16 Megapixel haben: Ein größeres Bild wird mit einer Meldung abgelehnt, die seine Größe nennt, und ein Logo über dieser Größe, das ein Projekt oder Preset schon enthält, wird weggelassen, damit die Vorschau schnell bleibt. Siehe [Das Overlay](/de/guide/window#das-overlay).
- Ein schon analysiertes Projekt zeigt den Schritt **Analysieren** beim Öffnen nicht mehr kurz als offen: Der Haken ist sofort da, während Siderea die gespeicherten Messungen noch liest. Siehe [Analysieren](/de/guide/analyze).
- Im Bereich **Fortschritt** des Schritts **Stack** lässt sich die Schrittliste nicht mehr so schmal ziehen, dass die Fortschrittsbalken der Schritte verschwinden: Sie bleibt breit genug für einen kurzen Namen und einen kurzen Balken. Siehe [Stacking](/de/guide/stacking).
- Der Bildbericht bricht nicht mehr, wenn eine Tabellenzeile oder ein Absatz höher als eine Seite ist: Er wird auf mehrere Seiten verteilt. Siehe [Der Bildbericht](/de/guide/window#der-frame-bericht).
- Eine Exportrand-Breite bleibt immer zwischen 0 und 50 % der Bildhöhe, sodass ein riesiger Wert den Export nicht mehr abstürzen lässt und die Leinwand nicht mehr aufbläht. Siehe [Das Overlay](/de/guide/window#das-overlay).
- Die **Overlay**-Platzhalter `{Brennweite}` und `{Gesamtzeit}` bleiben leer, wenn der Kopf einen Wert enthält, der für eine ganze Zahl zu groß ist, statt Unsinn zu zeigen. Siehe [Das Overlay](/de/guide/window#das-overlay).

## 0.7.0 — 2026-11-13

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Neu

- **Kanalverschiebung**, ein neues Modul im Schritt **Linear**: Es richtet den roten, grünen und blauen Kanal aufeinander aus und entfernt die Farbsäume, die atmosphärische Dispersion an Sternen hinterlässt. **Automatisch** misst die Verschiebungen an deinen Sternen, **Manuell** nimmt Werte, die du eingibst. Siehe [Kanalverschiebung](/de/modules/channel-shift).

### Verbessert

- Das **Stretch**-Fenster von **Histogram Stretch** und **Arcsinh Stretch** enthält jetzt alle Regler: Das Panel des Moduls links bleibt leer. Neu sind die Knöpfe **Zurücksetzen** und **Anwenden** unten: **Anwenden** übernimmt den Stretch und setzt das Fenster auf seine Standardwerte zurück, du kannst das Ergebnis also immer wieder strecken, wie in PixInsight. **Kurven** bekommt auf dieselbe Weise ein eigenes **Kurven**-Fenster. Siehe [Das Stretch-Fenster](/de/modules/histogram-stretch#die-einstellungen) und [Das Kurven-Fenster](/de/modules/curves#die-einstellungen).
- Im Bereich **Fortschritt** des Schritts **Stack** ziehst du die Linie zwischen den Schrittnamen und ihren Balken, um die Namen breiter zu machen, damit lange Namen wie *Lights kalibrieren · 21. Apr. 2025* nicht mehr abgeschnitten werden. Ein Doppelklick stellt die Standardbreite wieder her. Siehe [Stacking](/de/guide/stacking).

- **Nur Windows:** Das Fenster **Kurven** gehört wie das Fenster **Stretch** zum Hauptfenster: Es bleibt vor ihm und hat keinen eigenen Taskleistenknopf. **Anwenden** ist in beiden Fenstern <kbd>Strg</kbd><kbd>Eingabe</kbd>. Siehe [Das Kurven-Fenster](/de/modules/curves#die-einstellungen).

### Behoben

- **Neues Projekt…** funktioniert jetzt auch auf externen Laufwerken mit exFAT: Der Dialog fragt jetzt nach dem Ordner, in den das Projekt kommt, und nach seinem Namen, statt eines Sichern-Dialogs, aus dem der Mac den Ordner nicht anlegen ließ (*Du hast nicht die Zugriffsrechte, um die Datei „cache“ … zu sichern*).
- **Nur Windows:** Das Fenster **Stretch** schließt sich mit seinem Modul, statt mit einem leeren Hinweis offen zu bleiben.

## 0.6.4 — 2026-11-12

<Badge type="warning" text="Nur Mac" />

### Verbessert

- Beim Erstellen der **Master-Frames** läuft der Fortschritt durchgehend mit: Die Integration ist in kleine Blöcke geteilt, der Balken bewegt sich also, statt von 0 auf fertig zu springen, und die Prüfung aller Kalibrierframes vor einem Schritt läuft auf allen Kernen, ein Schritt startet also früher. Siehe [Stacking](/de/guide/stacking).

## 0.6.3 — 2026-11-12

<Badge type="warning" text="Nur Mac" />

### Verbessert

- Das **Ausrichten** und die übrigen Schritte eines Stacks nutzen alle CPU-Kerne: Die Sterne aller Frames werden gleichzeitig gesucht und beim Neuberechnen der Frames wiederverwendet, die Messungen des Schritts Analysieren sowie Statistik und Blöcke der Integration laufen auf jedem Kern, und jeder Schritt bearbeitet so viele Frames gleichzeitig, wie der Mac Kerne hat (soweit der Speicher reicht). Ein langes Ausrichten ist deutlich schneller. Siehe [Stacking](/de/guide/stacking).

## 0.6.2 — 2026-11-12

<Badge type="warning" text="Nur Mac" />

### Verbessert

- Ein Projekt, das schon analysiert wurde, zeigt den Schritt **Analysieren** gleich beim Öffnen als erledigt: Siderea liest die gespeicherten Messungen aller Lights gleichzeitig statt nacheinander, der Haken erscheint also nicht mehr erst nach Sekunden.

- Im Bereich **Fortschritt** des Stack-Schritts lässt sich auch die Linie zwischen Schrittliste und Protokoll ziehen, um die Liste breiter oder schmaler zu machen (mindestens 100 pt). Siehe [Stacking](/de/guide/stacking).

## 0.6.1 — 2026-11-12

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Verbessert

- Den Bereich **Fortschritt** im Stack-Schritt kannst du höher oder niedriger ziehen, an der Linie darüber (mindestens 100 pt). Siehe [Stacking](/de/guide/stacking).

- Der **CPU**-Wert in der Statusleiste ist der Anteil am ganzen Prozessor (0–100 %), nicht an einem Kern: sechs ausgelastete Kerne von zwölf zeigen jetzt 50 % statt 600 %, und die Beschriftung nennt die Zahl der Kerne, etwa **CPU (12)**. Siehe [Die Statusleiste](/de/guide/window#die-statusleiste).

- Die Startseite zeigt das App-Symbol und die Version, bei jedem zuletzt geöffneten Projekt das Datum der letzten Öffnung und, in einem ausreichend breiten Fenster, eine Spalte **Neu in** mit den Höhepunkten der aktuellen Version und einem Link **Alle Neuerungen ansehen** zu dieser Seite. Siehe [Der Startdialog](/de/guide/window#der-startdialog).

- **Nur Windows:** Auch die Linie zwischen Schrittliste und Protokoll und die Linie zwischen den Schrittnamen und ihren Balken im Bereich **Fortschritt** lassen sich schon ziehen; der Mac hat sie ab 0.6.2 und 0.7.0. Hat eine Linie den Fokus, ändern die Pfeiltasten sie um 20. Siehe [Stacken](/de/guide/stacking).

## 0.6.0 — 2026-11-12

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Neu

- **Stack-Varianten**: Stacke dieselben Lights in einem Lauf mit anderen Flats, Darks oder Bias, vergleiche die Ergebnisse nebeneinander und behalte das beste. Varianten legst du im Dialog **Stack-Varianten…** an (die Schaltfläche **Varianten…** im Schritt Stacken, **Stack → Stack-Varianten…** oder **Als Variante ausprobieren…** auf einer Zelle von Sessions und Kalibrierung); jedes Ergebnis öffnet sich mit dem Namen der Variante in einem eigenen Fenster, die Fenster eines Filters werden gekachelt und teilen Zoom, Ausschnitt und Stretch, **Blinken** (Taste <kbd>B</kbd>) blättert in einem Fenster durch sie, und **Diese Variante übernehmen** macht die Kalibrierung der Variante zu der des Projekts. Siehe [Stack-Varianten](/de/guide/stacking#stack-varianten) und [Die Varianten eines Stacks vergleichen](/de/guide/window#die-varianten-eines-stacks-vergleichen).

- Eine **Stack-Warteschlange**: Reihe mehrere Projekte ein und lass sie nacheinander stacken, zum Beispiel über Nacht, während du weiterarbeitest. Projekte fügst du über **Ablage → Zur Stack-Warteschlange hinzufügen …**, den Startdialog oder durch Ziehen von Ordnern auf das Fenster **Stack-Warteschlange** hinzu und verfolgst dort den Fortschritt jedes Projekts; die Statusleiste zeigt, wie viele in der Schlange stehen und, sobald ein Projekt gestackt wurde, etwa wie lange sie brauchen. Solange die Warteschlange arbeitet, hängt **Stacking starten** im Schritt Stack das offene Projekt an die Warteschlange an, und der Mac bleibt wach, solange ein Stack läuft. Siehe [Stack-Warteschlange](/de/guide/stacking#stack-warteschlange).

- Ein schwebendes **Stretch**-Fenster für **Histogram Stretch** und **Arcsinh Stretch**: das Histogramm der Live-Vorschau und deines Bildes mit der Stretch-Kurve darüber, Dreiecke zum Ziehen der Punkte **Tiefen**, **Mitteltöne** und **Lichter**, Zoom für das schwache Ende des Histogramms, **Autozero**, die Zahl der abgeschnittenen Werte und ein Schalter **Live-Vorschau** für langsamere Rechner. Eine neue Auswahl **Kanäle** (**Gekoppelt** oder **Getrennt**) gibt Rot, Grün und Blau eigene Pegel; **Arcsinh Stretch** trennt nur die Schwarzpunkte, damit die Sternfarben erhalten bleiben. Siehe [Das Stretch-Fenster](/de/modules/histogram-stretch#die-einstellungen).

- Der Modus **Katalog** der **Farbkalibrierung** funktioniert jetzt: Er nimmt die Farben der Sterne in deinem plattengelösten Bild aus dem Tycho-2-Katalog, den die App mitbringt (Sterne bis etwa Helligkeit 11), statt anzunehmen, dass der durchschnittliche Stern weiß ist, und braucht keinen Download. Es ist ein einfacheres Verfahren als eine Kalibrierung an Sternspektren und daher weniger genau. Siehe [Farbkalibrierung](/de/modules/color-calibration#katalogmodus).

- Die **Farbkalibrierung** startet im neuen Modus **Automatisch**: Sie nimmt die Katalogfarben, wenn dein Bild plattengelöst ist und genug Sterne passen, und misst sonst an den Sternen. Der Schritt im Verlauf sagt, welcher Modus lief, zum Beispiel **Automatisch → Katalog, 42 Sterne**. Siehe [Automatischer Modus](/de/modules/color-calibration#automatischer-modus).

- Das Modul **Dekonvolution** im Schritt Linear: Es stellt die Schärfe der Sterne und feinen Strukturen des linearen Bildes mit einem Klick wieder her und misst die Unschärfe an den Sternen deines eigenen Bildes (keine Einrichtung, keine künstliche Intelligenz). **Stärke**, **Rauschdämpfung** und **Sternschutz** formen das Ergebnis, **Manuelle PSF** stellt die Unschärfe von Hand ein, und die **Maske** des Schritts beschränkt es auf die Sterne oder auf alles andere. Die Live-Vorschau läuft in voller Auflösung am sichtbaren Teil des Bildes, und ein Hinweis erscheint, wenn das Bild schon gestreckt aussieht. Siehe [Dekonvolution](/de/modules/deconvolution).

- **Overlay-Presets** für den Schritt Export: ein Overlay als Preset sichern, in jedem Projekt wählen, aktualisieren oder zurücksetzen, wenn sich das Overlay eines Projekts geändert hat, und Presets als Dateien zwischen Mac und Windows teilen. Ein **Starter** liefert die App mit. Siehe [Overlay-Presets](/de/guide/window#overlay-presets).

- **Nur Windows:** Das Fenster **Stretch** gehört zum Hauptfenster: Es bleibt vor ihm und hat keinen eigenen Taskleistenknopf, statt über allen Apps zu schweben. **In die Warteschlange** im Schritt Stacken ist <kbd>Strg</kbd><kbd>Eingabe</kbd>.

### Behoben

- Ein neues Projekt beginnt im Schritt **Frames** statt im zuletzt benutzten Schritt.
- Widerrufen oder Wiederholen von **Zuschneiden**, **Drehen** oder **Skalieren** stellt eine gemalte **Maske** genau so wieder her, wie sie war; eine Maske, die nicht mehr zum Bild passt, wird verworfen statt verschoben.
- Overlay-Text schneidet keine Teile von Buchstaben mehr ab, die über oder unter die Zeile reichen, etwa Akzente und Unterlängen. Siehe [Das Overlay](/de/guide/window#das-overlay).
- Ein Logo im Overlay steht richtig herum, auch wenn die Bilddatei ihre Ausrichtung getrennt speichert (wie oft bei Kamera- und Handyfotos).
- Mit einem Export-Rand passen die Himmelskoordinaten in der exportierten Datei weiter zu den Sternen.
- Das Overlay nimmt kein Datum mehr an, das es nicht gibt (etwa 31. November), zeigt einen Apostroph aus einem FITS-Header einmal statt doppelt und lehnt ein Overlay aus einer neueren Siderea-Version mit einer Meldung ab, statt es halb zu laden.
- Der Hilfe-Knopf von **Sterne einsetzen** öffnet seine Hilfeseite.
- Der gewählte **GraXpert**-Austauschordner bleibt nach einem Neustart von Siderea nutzbar; erlaubt macOS ihn nicht mehr, bittet Siderea, ihn in **Einstellungen › Werkzeuge** neu zu wählen. Siehe [GraXpert](/de/guide/graxpert).
- **Nur Windows:** Siderea startet auch, wenn ein Virenscanner beim ersten Start nach einer Installation kurz seine Dateien festhält.

## 0.5.3 — 2026-11-11

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Neu

- Ein Abschnitt **Overlay** im Schritt Export: Text mit Platzhaltern wie `{Objekt}` und `{Zeitraum}` (Objekt, Nächte, Gesamtbelichtung, Kamera, Teleskop, Filter), ein Rand und Logos auf Exporten als JPEG, PNG und 16-Bit-TIFF, mit allen Einstellungen live in der Vorschau. Ziehe die Blöcke auf dem Bild oder bewege sie mit den Pfeiltasten; das Overlay wird mit dem Projekt gespeichert. Siehe [Das Overlay](/de/guide/window#das-overlay).

- Das Modul **Sterne einsetzen** im Schritt Feinschliff, der Rückweg von Sterne entfernen: Nachdem du das sternlose Bild und das Sternfenster getrennt bearbeitet hast, setzt es die Sterne wieder ins Bild ein. Wähle das **Sternbild** unter den offenen Bildern, die **Mischart** (**Aufhellen** für gestreckte Bilder, **Addieren** als genaue Umkehrung von Sterne entfernen an linearen) und die **Stärke**; ein Sternbild mit einem Kanal wird auf alle Kanäle eines Farbbildes angewendet. Siehe [Sterne einsetzen](/de/modules/star-recombine).

- Das Modul **Sterne entfernen** im Schritt Feinschliff: Das Bild, an dem du arbeitest, wird zum sternlosen Bild, und die Sterne öffnen sich als zweites Bildfenster mit dem Namen „&lt;Name&gt; – Sterne“, sodass du den Nebel ohne die Sterne bearbeiten kannst und die Sterne für sich. **Stärke**, **Maskenvergrößerung** und **Große Sterne einbeziehen** (helle gesättigte Sterne mit Hof) formen das Ergebnis; es funktioniert an linearen und gestreckten Daten, in Mono und Farbe. Siehe [Sterne entfernen](/de/modules/remove-stars).

- Eine **Maske** für jeden Schritt: Unter den Parametern eines Moduls in den Schritten Linear, Strecken und Feinschliff
  wählst du **Maske**: **Sterne** ändert nur die Sterne, **Ohne Sterne** alles andere. **Maskenwachstum** und **Weichheit**
  formen die Maske; Live-Vorschau, Vorher-Nachher-Vergleich, Verlauf und gespeicherte Bearbeitungsprojekte enthalten sie.
  **Maske zeigen** (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>) färbt auf dem Bild ein, was die Maske schützt, damit du prüfst, was ein
  Schritt trifft. Zuschneiden, Drehen, Binning und Skalieren sowie Debayer nehmen keine Maske. Mit **Gemalt** malst du die Maske selbst mit
  **Pinsel** und **Radierer** auf das Bild (**Größe**, **Weichheit**, **Deckkraft**; <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> startet das Malen),
  zum Beispiel um nur den Nebel zu schärfen; dazu **Maske leeren** und **Maske füllen**, Widerrufen für Striche, und die Maske wird mit dem
  Bearbeitungsprojekt gespeichert und folgt Zuschneiden, Drehen sowie Binning und Skalieren. Siehe [Masken](/de/guide/masks).

- **Nur Windows:** **Maske zeigen** ist <kbd>Strg</kbd><kbd>Alt</kbd><kbd>K</kbd>, **Maske malen** <kbd>Strg</kbd><kbd>Alt</kbd><kbd>B</kbd> und **Radierer** <kbd>Strg</kbd><kbd>Alt</kbd><kbd>E</kbd>; halte beim Malen die <kbd>Leertaste</kbd> und ziehe, um das Bild zu verschieben. Siehe [Barrierefreiheit](/de/guide/accessibility).

- Das Modul **Kurven** im Schritt Strecken: eine Tonwertkurve, die als sanfte S-Kurve beginnt und dem Objekt Kontrast gibt,
  ohne den Himmel absacken zu lassen. Sie wirkt auf die Helligkeit (die Farben bleiben), auf alle Kanäle gleich oder auf
  jeden Kanal einzeln. Du formst sie, indem du Punkte auf der Kurve klickst und ziehst, mit dem Histogramm dahinter. Siehe
  [Kurven](/de/modules/curves#der-kurveneditor).

### Behoben

- Die Vorschau im Schritt Analyse wird neu gezeichnet, wenn sich die Streckungs-Referenz irgendeines Lights ändert, nicht nur die des ersten; der Text in den Einstellungen zum Mosaik-Zwischenspeicher stimmt jetzt.
- Die Überschrift der Mosaik-Einstellungen im Schritt Stack ist übersetzt.

## 0.5.2 — 2026-11-09

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Neu

- Ein kleines **Kreuz** markiert die Mitte des Zuschnitt-Rechtecks, damit du ein Objekt genau mittig setzen kannst. Siehe
  [Zuschneiden](/de/modules/crop).
- Ein **3 × 3-Raster** (Drittelregel) teilt das Zuschnitt-Rechteck in neun gleiche Felder, damit du den Ausschnitt besser gestalten kannst. Siehe
  [Zuschneiden](/de/modules/crop).

### Behoben

- Der Trenner des Vorher-nachher-Vergleichs verschwindet nicht mehr am Bildrand: Er hält bei 10 % und 90 % der
  Bildbreite an, sodass du ihn immer wieder greifen kannst. Siehe [Vorher und nachher](/de/guide/window#vorher-und-nachher).

## 0.5.1 — 2026-11-09

<Badge type="warning" text="Nur Mac" />

### Neu

- Die Hilfe hat diese Seite **Was ist neu**.

## 0.5.0 — 2026-11-08

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Neu

- **Speicherplatz sparen** im Block **Cache** der Stack-Einstellungen löscht die Frames eines Schritts, sobald der nächste
  Schritt seine eigenen geschrieben hat. Ein Lauf braucht etwa ein Drittel des Speicherplatzes, das Ergebnis ist Pixel für
  Pixel dasselbe. Siehe [Speicherplatz](/de/guide/stacking#speicherplatz).
- **Nur Windows:** **Bild → In GraXpert öffnen** gibt es jetzt auch auf Windows (<kbd>Strg</kbd><kbd>Alt</kbd><kbd>G</kbd>).
  Siderea findet GraXpert selbst, oder du wählst das Programm unter **Einstellungen → Werkzeuge**. Siehe
  [In GraXpert öffnen](/de/guide/graxpert).
- Mosaike dürfen mehr Speicher belegen: **Größtes Mosaik** in den Einstellungen geht bis 32 GB, siehe
  [Einstellungen → Mosaik](/de/guide/settings#mosaik).
- **Kacheln neu bestimmen** im Kachel-Bereich eines Mosaiks schneidet die Kacheln neu aus den Himmelspositionen. Eine
  Kachel ohne Lights blockiert den Start nicht mehr. Siehe [Mosaik](/de/guide/stacking#mosaik).
- Der Frame-Bericht wird als getaggtes PDF (PDF/UA) geschrieben, das Screenreader in der richtigen Reihenfolge vorlesen,
  siehe [Der Frame-Bericht](/de/guide/window#der-frame-bericht).
- Die Vorschau im Schritt Analysieren wird je Filter und Belichtungszeit gestreckt, damit Frames verschiedener Filter
  gleich aussehen. Du kannst sie vergrößern, und **Zoom zurücksetzen** zeigt wieder das ganze Frame. Siehe
  [Die Vorschau](/de/guide/analyze#die-vorschau).

### Verbessert

- Das Einstellungsfenster hat eine Seitenleiste mit Kategorien, wie die Systemeinstellungen von macOS.
- Die Sternausrichtung findet bis zu 1500 Sterne und versucht es mit mehr Sternen, wenn sie wenige Treffer findet. So
  werden auch Frames eines anderen Filters auf die Referenz ausgerichtet.
- Das Zuschneide-Rechteck bleibt auch klein gut greifbar, und seine Größen-Plakette bleibt mit **Transparenz reduzieren**
  lesbar.
- Der Schritt Stacken nutzt neben den Einstellungen die volle Fensterbreite.
- **Sessions verwalten** und **Sessions und Kalibrierung** öffnen in derselben Größe, springen beim Öffnen nicht mehr und
  bleiben in der Größe veränderbar.

### Behoben

- Das Stacken einer großen Mosaik-Kachel füllt nicht mehr den Arbeitsspeicher.
- Die Vorschau im Schritt Frames zeigt kein altes Frame mehr, wenn du schnell ein anderes Frame oder Projekt wählst, und
  ein Frame, das sich nicht lesen ließ, wird beim erneuten Auswählen noch einmal versucht.
- <kbd>Esc</kbd> schließt die Lupe im Schritt Frames in jeder Fenstergröße.
- Die Grenzlinie im Nachtdiagramm springt bei **Sterne** um ganze Sterne und bleibt in einem engen Bereich nicht mehr
  hängen.
- Das Zurückholen eines Bildes aus GraXpert scheitert nicht mehr an einem früheren Fehler.
- Löschst du ein Ergebnis in der Viewer-App, werden Frame-Anzahl und Belichtung des Projekts neu berechnet.
- Ein Format für das kleinste Zuschneide-Rechteck hält beide Seiten auf der Mindestgröße.

## 0.4.1 — 2026-11-07

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Verbessert

- **Sessions verwalten** öffnet breiter, fast über die ganze Bildschirmbreite.

## 0.4.0 — 2026-11-07

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Neu

- **Mosaik-Modus:** mehrere Himmelsfelder zu einem Bild stacken. Siderea sortiert die Lights danach, wohin sie zeigen, in
  Kacheln; der Schritt Frames bekommt eine Spalte **Kachel**, ein Untermenü **Kachel** und einen Kachel-Filter, der
  Schritt Stacken eine Kachel-Tabelle, und das Ergebnis zeigt den Umriss jeder Kachel. Siehe
  [Mosaik](/de/guide/stacking#mosaik).
- [Zuschneiden](/de/modules/crop): das Rechteck auf dem Bild aufziehen und an Kanten und Ecken ziehen. Ein **Format**
  (1:1, 2:3, 3:4) hält es in Form.
- Eine Grenzlinie im Nachtdiagramm schattiert die Frames jenseits eines Mindestwerts, und
  **N jenseits der Grenze ausschließen** lässt sie aus dem Stack. Siehe [Das Nachtdiagramm](/de/guide/analyze#das-nachtdiagramm).
- **Ordner zum Projekt hinzufügen…** (und **Ordner hinzufügen…** im Schritt Frames) fügt mehrere Ordner auf einmal hinzu,
  siehe [Frames hinzufügen](/de/guide/window#frames-hinzufugen).
- Die Viewer-App zeigt den gelösten Referenz-Frame mit eingezeichneten Himmelsobjekten als Eintrag **Feld**. Siehe
  [iPhone und iPad](/de/guide/ios#was-gespiegelt-wird).

## 0.3.1 — 2026-11-06

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Neu

- Zieh einen Rahmen über das Nachtdiagramm, um jedes Frame darin auszuwählen. Halte <kbd>⇧</kbd> oder <kbd>⌘</kbd>, um
  sie zur Auswahl hinzuzufügen. Siehe [Das Nachtdiagramm](/de/guide/analyze#das-nachtdiagramm).
- **Nur Windows:** Halte <kbd>Umschalt</kbd> oder <kbd>Strg</kbd> statt <kbd>⇧</kbd> oder <kbd>⌘</kbd>, um die Frames eines
  Rahmens zur Auswahl hinzuzufügen.

### Behoben

- Frames, die die Tabelle nach der Wahl einer anderen Session oder Gruppe ausblendet, bleiben nicht mehr ausgewählt.

## 0.3.0 — 2026-11-06

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

Die erste Version mit Versionsnummer. Das kann Siderea zu diesem Stand:

- FITS-, XISF-, Kamera-RAW- und TIFF-Dateien öffnen und mit [Modulen](/de/modules/) in einer linearen 32-Bit-Pipeline
  bearbeiten, mit einem Verlauf, durch den du zurückgehen kannst. Siehe [Erste Schritte](/de/guide/getting-started) und
  [Das Fenster](/de/guide/window).
- Ein Projekt in vier Schritten stacken, Frames, Analysieren, Stacken und Export: Sessions, Kalibrierung mit Flats, Darks
  und Bias, Master aus dem Projekt und der Bibliothek, Entfernen von Satelliten- und Flugzeugspuren. Siehe
  [Stacking](/de/guide/stacking).
- Jedes Frame vermessen, schlechte im Nachtdiagramm finden und das Referenz-Frame per Plate Solving lösen, um die Objekte
  im Bild zu sehen. Siehe [Frames analysieren](/de/guide/analyze).
- Einen Frame-Bericht über das schreiben, was in einen Stack eingegangen ist, und
  [ein Bild in GraXpert öffnen](/de/guide/graxpert).
- Die Ergebnisse mit der Viewer-App auf [iPhone und iPad](/de/guide/ios) ansehen.
- Englisch und Deutsch, VoiceOver und die Anzeigeoptionen von macOS, siehe [Barrierefreiheit](/de/guide/accessibility).

## 0.2.1 — 2026-11-05

<Badge type="warning" text="Nur Windows" />

### Verbessert

- **Nur Windows:** Ein geöffnetes Bild braucht weniger Speicher: Es liegt für die Anzeige nur noch einmal im Speicher statt
  bis zu dreimal, und der Pixelwert unter dem Zeiger kopiert das Bild nicht mehr.

## 0.2.0 — 2026-11-05

<Badge type="warning" text="Nur Windows" />

Die erste Version der Windows-App. Die Mac-App hatte noch keine Versionsnummer.

### Neu

- **Nur Windows:** **Siderea für Windows**, die erste Version zum Weitergeben: derselbe Rechenkern wie in der Mac-App in
  einem Fenster im selben Design, mit allen sieben Arbeitsschritten (**Frames**, **Analysieren**, **Stacken**,
  **Linear**, **Strecken**, **Feinschliff**, **Export**), Stacking mit Kalibrier-Mastern und Sessions, Plate Solving,
  Nachtdiagramm und Frame-Bericht. Deutsch und Englisch, Offline-Hilfe, Kontrastdesigns und Unterstützung für
  Screenreader. Siehe [Siderea unter Windows](/de/guide/getting-started).
- **Nur Windows:** ein Installer und eine ZIP-Datei, beide ohne Administratorrechte. Der Installer fügt dem Explorer-Kontextmenü
  **Mit Siderea öffnen** für Sessions und Bearbeitungsprojekte hinzu. Siehe
  [Siderea unter Windows](/de/guide/getting-started).
- **Nur Windows:** Bekannte Lücken in dieser Version: Die App ist nicht signiert, deshalb warnt Windows SmartScreen bei einem
  Download (**Weitere Informationen**, dann **Trotzdem ausführen**), und **In GraXpert öffnen** fehlt bis 0.5.0.
