# Einstellungen

Die Einstellungen öffnest du mit **Siderea Stack → Einstellungen…** (macOS), **Datei → Einstellungen…** oder dem Zahnrad-Knopf in der Symbolleiste (Windows) oder mit <kbd>⌘</kbd><kbd>,</kbd> / <kbd>Strg</kbd><kbd>,</kbd>. Es sind
Standardwerte: womit Siderea Stack startet, nicht, was gerade mit dem offenen Bild passiert.

Das Fenster hat links eine Seitenleiste mit Kategorien, wie die Systemeinstellungen von macOS: **Allgemein** (Sprache, Darstellung, Statusleiste), **Bild** (Anzeige, Live-Vorschau, Histogramm), **Stacking** (das Mosaik-Limit), **iPhone und iPad** und **Werkzeuge**.

## Sprache

| Option | Wirkung |
|--------|---------|
| **System** | Siderea Stack nutzt die Sprache deines Systems (macOS oder Windows), wenn sie übersetzt ist, sonst Englisch. |
| **English** | App und diese Hilfe sind auf Englisch. |
| **Deutsch** | App und diese Hilfe sind auf Deutsch. |

Eine neue Sprache gilt nach einem Neustart. Sobald du sie änderst, zeigen die Einstellungen **Wird nach
einem Neustart von Siderea Stack wirksam.** mit der Schaltfläche **Jetzt neu starten**. Die eingebaute Hilfe
folgt derselben Auswahl.

## Erscheinungsbild

| Einstellung | Standard | Wirkung |
|-------------|----------|---------|
| **Farbschema** | System | **System** folgt macOS oder Windows (hell oder dunkel, auf dem Mac auch automatisch bei Sonnenuntergang), **Hell** und **Dunkel** legen es fest. **Rotlicht** (Mac) ist für die Nacht am Teleskop: Jede Farbe der App wird zu einem Rot auf fast Schwarz, damit kein blaues oder grünes Licht deine Dunkeladaption stört; Frame-Arten und Modul-Icons unterscheidest du dann an Namen und Form, und das Bild behält seine Farben. Titelleiste und Menüs von macOS bleiben, wie das System sie zeichnet. Die Änderung gilt sofort für alle Fenster, Sheets und Menüs. Die Fläche hinter dem Bild bleibt in jedem Schema dunkel, damit du schwache Nebel gegen Schwarz beurteilst. |
| **Textgröße** | 100 % | Skaliert Text und Bedienelemente des Hauptfensters auf 100, 115, 130 oder 150 %: Schriften, Zeilen, Leisten, Schaltflächen, Spalten, Kacheln und die kleinste Fenstergröße wachsen mit. Das Hilfefenster und dieses Einstellungsfenster behalten ihre Größe. |

Eine neue Textgröße gilt nach einem Neustart. Sobald du sie änderst, zeigen die Einstellungen **Wird nach einem Neustart von Siderea Stack
wirksam.** mit der Schaltfläche **Jetzt neu starten**, wie bei der Sprache. Die Hilfeseiten zoomst du unabhängig davon mit zwei Fingern.
**Kontrast erhöhen** aus den Systemeinstellungen wirkt in beiden Farbschemata. Unter Windows ersetzt ein Kontrastdesign (Einstellungen → Barrierefreiheit → Kontrastdesigns) die Farben des Fensters.

Sheets wie **Sessions und Kalibrierung** und **Sessions verwalten** (unter Windows eigene Fenster) lassen sich an den Rändern aufziehen; in einem kleinen Sheet scrollt ihr Inhalt. Auf dem Mac folgen die Scrollbalken der macOS-Einstellung **Scrollbalken einblenden** (Systemeinstellungen → Erscheinungsbild).

## Anzeige

| Einstellung | Standard | Wirkung |
|-------------|----------|---------|
| **Neue Bilder automatisch strecken** | aus | Jedes Bild, das du öffnest, startet mit eingeschaltetem Auto-Stretch der Vorschau. Astrobilder sind linear und wirken ohne ihn fast schwarz; schalte ihn ein, wenn du sie gleich gestreckt sehen willst, oder nutze pro Bild die Pille **Auto** in der Titelleiste des Bildfensters. |
| **Kanäle koppeln** | an | Der Auto-Stretch nutzt für alle drei Farbkanäle eine gemeinsame Kurve und erhält so die Farbbalance. Aus streckt jeden Kanal einzeln. Nur verfügbar, solange der Auto-Stretch an ist. |

Der Menüpunkt **Auto-Stretch** im Menü Darstellung (Windows: Ansicht) und die Schaltfläche **Gekoppelte Kanäle** in der Symbolleiste
gelten nur für die aktuelle Sitzung und das aktive Bild. Die Pille **Auto** in der Titelleiste eines
[Bildfensters](/de/guide/window#bildfenster) schaltet nur dieses Fenster um. Beim Öffnen des nächsten Bildes gelten
wieder die Standardwerte aus den Einstellungen. Keine der beiden Einstellungen verändert die Pixeldaten, den Verlauf
oder den Export.

So arbeitet der Auto-Stretch: Pro Kanal (oder bei gekoppelten Kanälen einmal für alle) bestimmt er den Median
und den Median der absoluten Abweichungen vom Median (MAD) der Pixelwerte. Die MAD mal 1,4826 schätzt das Rauschen σ
(Hampel, 1974). Der Schwarzpunkt liegt 3 σ unter dem Median, die Mitteltöne werden so gewählt, dass der Median
auf dem Bildschirm bei 0,25 landet — mit derselben Mitteltonkurve wie [Histogram Stretch](/de/modules/histogram-stretch).

## Live-Vorschau

| Einstellung | Standard | Wirkung |
|-------------|----------|---------|
| **Live-Vorschau standardmäßig an** | an | Module zeigen ihr Ergebnis schon, während du einen Regler bewegst. Die Schaltfläche **Live-Vorschau** im Fenster Moduleinstellungen (bei Stretch und Kurven: im Werkzeugbereich) schaltet sie für die aktuelle Sitzung um. Ein geänderter Standard gilt ab dem nächsten Start von Siderea Stack. |
| **Vorschaugröße** | 2048 px | Die längste Seite der verkleinerten Kopie, auf der die Live-Vorschau rechnet: 1024, 2048 oder 4096 px. |

Kleinere Größen reagieren bei großen Bildern schneller, größere zeigen mehr Details. **Anwenden** verarbeitet
immer das ganze Bild, egal welche Vorschaugröße eingestellt ist.

## Histogram

**Logarithmische Skala** legt fest, ob das Histogramm eine logarithmische oder lineare y-Achse nutzt. Die
logarithmische Skala ist der Standard, weil das Histogramm eines linearen Astrobilds ein hoher Peak ganz links
ist. Die Schaltfläche **LOG** / **LIN** am Histogramm ändert diese Einstellung ebenfalls, Siderea Stack merkt sich
also die zuletzt benutzte Skala.

## Statusleiste

**Systemauslastung anzeigen** (standardmäßig an) zeigt die CPU-Last und den Arbeitsspeicher von Siderea Stack, den
Speicherplatz des geöffneten Projekts und den seiner verknüpften Frames in der Statusleiste, siehe [Die Statusleiste](/de/guide/window#die-statusleiste).
Ausgeschaltet werden CPU und Arbeitsspeicher auch nicht mehr gemessen; die Größe von Projekt und
Frames wird trotzdem ermittelt.

## iPhone und iPad

**Ergebnisse in iCloud Drive spiegeln** (standardmäßig an) kopiert jeden fertigen Stack, eine Vorschau und den
Frame-Report sowie den gelösten Referenz-Frame mit seinen Himmelsobjekten für Siderea Viewer auf iPhone und iPad nach iCloud Drive, siehe [Siderea Viewer auf iPhone und iPad](/de/guide/ios).
Ein Projekt kann es im Stack-Schritt auch für sich ausschalten.

## Mosaik

**Größtes Mosaik** (standardmäßig 2,4 GB, bis 32 GB) legt fest, wie viel Speicher die fertigen Mosaike aller Filter eines Laufs zusammen belegen dürfen. Die App
hält ein Ergebnis dreimal, solange du damit arbeitest; der Standard passt daher zu einem Mac mit 16 GB, bei mehr Arbeitsspeicher kannst du ihn anheben. Das
Pixellimit eines Mosaikbilds folgt daraus (200 Millionen Pixel bei 2,4 GB). Ein Mosaik über dem Limit wird vor dem Start abgelehnt, siehe
[Mosaik](/de/guide/stacking#mosaik). Die Prüfungen folgen einer Änderung des Limits sofort.

## Master-Bibliothek

| Einstellung | Standard | Wirkung |
|-------------|----------|---------|
| **Ordner** | Standard (im Ordner der App) | Der Ordner, in dem die [Master-Bibliothek](./window#master-bibliothek) liegt, die Master aller Projekte. Wähle einen Ordner auf einer externen Festplatte, um sie dort zu behalten. **Standard** geht zurück zum Ordner in der App. Die Master, die ein Projekt baut, bleiben im eigenen Ordner `masters` des Projekts. |

**Bibliothek löschen …** löscht nach einer Rückfrage alle Master, die die Bibliothek auflistet, und ihre `index.json`; alle anderen Dateien im Ordner bleiben, auch FITS-Dateien, die keine Master sind, und Projekte, die einen der Master nutzten, bauen ihn wieder aus ihren Frames. Das lässt sich nicht rückgängig machen. Solange ein Stack oder die Stack-Warteschlange läuft, ist die Schaltfläche deaktiviert. Lässt sich ein Master nicht löschen (gesperrte Datei, getrennte Festplatte), werden die übrigen gelöscht und der Index der Bibliothek bleibt, damit die verbliebenen Master ihre Namen behalten.

Änderst du den Ordner und die Bibliothek enthält Master, fragt Siderea Stack, was damit geschieht, wenn der neue Ordner noch keine Bibliothek hat: **Master verschieben** (der alte Ordner wird davon geleert; ein Master, dessen Dateiname im neuen Ordner schon mit anderem Inhalt vorkommt, bleibt im alten Ordner, nichts wird überschrieben oder gelöscht), **Master kopieren** (die alten bleiben) oder **Leer beginnen**. Ein Ordner, der schon eine Master-Bibliothek enthält (eine `index.json` aus früherer Nutzung), wird unverändert übernommen. Stammt die Bibliothek aus einer neueren Version von Siderea Stack, werden Verschieben und Kopieren abgelehnt; es geht nur **Leer beginnen**. Ist die Festplatte mit dem Ordner nicht angeschlossen, sagt die Liste Master-Bibliothek das, statt leer auszusehen; schließe sie wieder an oder wähle einen anderen Ordner.

## Werkzeuge

| Einstellung | Standard | Wirkung |
|-------------|----------|---------|
| **GraXpert** | Automatisch | Die App, die **In GraXpert öffnen** startet. Automatisch sucht auf dem Mac nach `GraXpert*.app` in `/Applications` und `~/Applications`, auf Windows nach `GraXpert*.exe` in `Program Files`, `Program Files (x86)` und `%LOCALAPPDATA%\Programs` (und einen Ordner darunter); **Auswählen …** wählt eine andere, **Automatisch** geht zurück. |
| **Austauschordner** | Projekt-Cache oder temporärer Ordner | Der Ordner, in dem das Bild ausgetauscht wird: Siderea Stack legt dort die Datei für GraXpert ab und beobachtet ihn auf das Ergebnis. Standardmäßig `cache/graxpert` im Projekt, ohne Projekt ein temporärer Ordner. |

Siehe [In GraXpert öffnen](/de/guide/graxpert).
