# Einstellungen

Die Einstellungen öffnest du mit **Siderea Stack → Einstellungen…** (macOS), **Bearbeiten → Einstellungen…** (Windows und Linux) oder mit <kbd>⌘</kbd><kbd>,</kbd> / <kbd>Strg</kbd><kbd>,</kbd>. Es sind
Standardwerte: womit Siderea Stack startet, nicht, was gerade mit dem offenen Bild passiert.

Die Einstellungen öffnen sich in einem eigenen Fenster, deine Bildfenster bleiben also, wie sie sind. Es gibt keine Schaltfläche **OK**: Jede Änderung wird in dem Moment gespeichert, in dem du sie machst, und gilt sofort für alle Fenster. <kbd>Esc</kbd> schließt das Fenster. Die Bedienelemente stehen in vier Gruppen: **Erscheinungsbild**, **Bilder**, **Stacking** und **GraXpert**.

## Wo die Einstellungen liegen

Siderea Stack speichert sie in der Datei `settings.json` im Ordner der App (`…/de.kuhlmay.siderea.stack/`): unter macOS in `~/Library/Application Support/`, unter Windows in `%APPDATA%\`, unter Linux in `~/.config/`. Die Liste der zuletzt geöffneten Projekte und die Stack-Warteschlange liegen daneben. Die [Master-Bibliothek](./window#master-bibliothek) liegt im Datenordner der App (unter Linux `~/.local/share/` statt `~/.config/`), solange du unten keinen anderen Ordner wählst.

Auf dem Mac übernimmt der erste Start dieser App die Einstellungen und die zuletzt geöffneten Projekte des früheren Siderea Stack für den Mac. Danach teilen die beiden nichts mehr.

## Sprache

| Option | Wirkung |
|--------|---------|
| **System** | Siderea Stack nutzt die Sprache deines Systems, wenn sie übersetzt ist, sonst Englisch. |
| **English** | App und diese Hilfe sind auf Englisch. |
| **Deutsch** | App und diese Hilfe sind auf Deutsch. |

Eine neue Sprache gilt sofort, ein Neustart ist nicht nötig. Die eingebaute Hilfe folgt derselben Auswahl.

## Erscheinungsbild

| Einstellung | Standard | Wirkung |
|-------------|----------|---------|
| **Erscheinungsbild** | System | **System** folgt deinem System (hell oder dunkel), **Hell** und **Dunkel** legen es fest. **Rotlicht** ist für die Nacht am Teleskop: Jede Farbe der App wird zu einem Rot auf fast Schwarz, damit kein blaues oder grünes Licht deine Dunkeladaption stört; das Bild behält seine Farben. Die Änderung gilt sofort für alle Fenster. Die Fläche hinter den Bildern bleibt bei jeder Wahl dunkel, damit du schwache Nebel gegen Schwarz beurteilst. |
| **Textgröße** | 100 % | Skaliert Text und Bedienelemente des Hauptfensters auf 100, 115, 130 oder 150 %. |

Beide Auswahlen stehen auch in der Titelleiste des Hauptfensters, rechts neben der Schrittleiste, und ändern dieselbe Einstellung. Eine neue Textgröße gilt sofort, ein Neustart ist nicht nötig.

## Anzeige

Bilder werden mit einer automatischen Streckung angezeigt, nur für die Anzeige: Sie verändert nie die Pixeldaten, den Verlauf oder den Export. Astrobilder sind linear und wirken ohne sie fast schwarz.

So arbeitet der Auto-Stretch: Pro Kanal bestimmt er den Median
und den Median der absoluten Abweichungen vom Median (MAD) der Pixelwerte. Bei einem Farbbild teilen sich die drei Kanäle eine Kurve (die Mittelwerte ihrer Mediane und MADs), das erhält die Farbbalance. Die MAD mal 1,4826 schätzt das Rauschen σ
(Hampel, 1974). Der Schwarzpunkt liegt 3 σ unter dem Median, die Mitteltöne werden so gewählt, dass der Median
auf dem Bildschirm bei 0,25 landet — mit derselben Mitteltonkurve wie [Histogram Stretch](/de/modules/histogram-stretch).

## Live-Vorschau

Während du einen Regler bewegst, zeigt das Modul sein Ergebnis auf einer verkleinerten Kopie des Bildes (1600 Pixel an der längeren Seite), damit auch große Bilder schnell reagieren. **Anwenden** verarbeitet immer das ganze Bild.

## Histogram

**Logarithmische Skala** legt fest, ob das Histogramm in den Einstellungen eines Moduls (zum Beispiel Histogram Stretch) eine logarithmische oder lineare y-Achse nutzt. Die
logarithmische Skala ist der Standard, weil das Histogramm eines linearen Astrobilds ein hoher Peak ganz links
ist.

## Statusleiste

**Systemauslastung anzeigen** (standardmäßig an) zeigt die CPU-Last und den Arbeitsspeicher von Siderea Stack in der Statusleiste, siehe [Die Statusleiste](/de/guide/window#die-statusleiste). Ausgeschaltet werden sie auch nicht mehr gemessen.

## iPhone und iPad

Auf einem Mac mit iCloud Drive kopiert **Ergebnisse in iCloud Drive spiegeln** (standardmäßig an, in der Gruppe **Stacking**) jeden fertigen Stack und seine Vorschau
für Siderea Viewer auf iPhone und iPad nach iCloud Drive, siehe [Siderea Viewer auf iPhone und iPad](/de/guide/ios).
Ein Projekt kann es im Stack-Schritt auch für sich ausschalten. Die Einstellung erscheint nur auf einem Mac, auf dem iCloud Drive eingerichtet ist; unter Windows und Linux gibt es weder Siderea Viewer noch diese Einstellung.

## Rechen-Threads

**Rechen-Threads** (in der Gruppe **Stacking**, standardmäßig **Automatisch**) begrenzt, wie viele Prozessor-Threads Siderea Stack für seine Berechnungen nutzen darf, beim Stacken wie beim Bearbeiten. **Automatisch** nutzt jeden Kern; die anderen Werte gehen von 1 bis zur Anzahl der Kerne deines Computers. Senke den Wert, wenn du während eines Stacks Leistung für andere Programme behalten willst. Eine Änderung wirkt vollständig nach einem Neustart; das Fenster sagt es dazu.

## Mosaik

**Größtes Mosaik** (standardmäßig 2,4 GB, bis 32 GB) legt fest, wie viel Speicher die fertigen Mosaike aller Filter eines Laufs zusammen belegen dürfen. Die App
hält ein Ergebnis dreimal, solange du damit arbeitest; der Standard passt daher zu einem Computer mit 16 GB, bei mehr Arbeitsspeicher kannst du ihn anheben. Das
Pixellimit eines Mosaikbilds folgt daraus (200 Millionen Pixel bei 2,4 GB). Ein Mosaik über dem Limit wird vor dem Start abgelehnt, siehe
[Mosaik](/de/guide/stacking#mosaik). Die Prüfungen folgen einer Änderung des Limits sofort.

## Master-Bibliothek

| Einstellung | Standard | Wirkung |
|-------------|----------|---------|
| **Ordner der Master-Bibliothek** | Automatisch (im Datenordner der App) | Der Ordner, in dem die [Master-Bibliothek](./window#master-bibliothek) liegt, die Master aller Projekte. **Auswählen …** wählt einen Ordner, zum Beispiel auf einer externen Festplatte, um sie dort zu behalten. **Automatisch verwenden** geht zurück zum Ordner im Datenordner der App. Die Master, die ein Projekt baut, bleiben im eigenen Ordner `masters` des Projekts. |

**Bibliothek löschen …** löscht nach einer Rückfrage alle Master, die die Bibliothek auflistet, und ihre `index.json`; alle anderen Dateien im Ordner bleiben, auch FITS-Dateien, die keine Master sind, und Projekte, die einen der Master nutzten, bauen ihn wieder aus ihren Frames. Das lässt sich nicht rückgängig machen. Lässt sich ein Master nicht löschen (gesperrte Datei, getrennte Festplatte), werden die übrigen gelöscht und der Index der Bibliothek bleibt, damit die verbliebenen Master ihre Namen behalten.

Änderst du den Ordner und die Bibliothek enthält Master, fragt Siderea Stack, was damit geschieht, wenn der neue Ordner noch keine Bibliothek hat: **Master verschieben** (der alte Ordner wird davon geleert; ein Master, dessen Dateiname im neuen Ordner schon mit anderem Inhalt vorkommt, bleibt im alten Ordner, nichts wird überschrieben oder gelöscht), **Master kopieren** (die alten bleiben) oder **Leer beginnen**. Ein Ordner, der schon eine Master-Bibliothek enthält (eine `index.json` aus früherer Nutzung), wird unverändert übernommen. Stammt die Bibliothek aus einer neueren Version von Siderea Stack, werden Verschieben und Kopieren abgelehnt; es geht nur **Leer beginnen**. Ist die Festplatte mit dem Ordner nicht angeschlossen, sagt die Liste Master-Bibliothek das, statt leer auszusehen; schließe sie wieder an oder wähle einen anderen Ordner.

## Werkzeuge

| Einstellung | Standard | Wirkung |
|-------------|----------|---------|
| **GraXpert-Programm** | Automatisch | Das Programm, das **In GraXpert öffnen** startet. Automatisch sucht auf dem Mac nach `GraXpert*.app` in `/Applications` und `~/Applications`; unter Windows nach `GraXpert.exe` im Ordner `Programs` deines Benutzers, in `Program Files` und `Program Files (x86)`; unter Linux nach `graxpert` im `PATH`, in ein paar üblichen Ordnern und nach einem `GraXpert*.AppImage` in `~/Applications` und `~/Downloads`. **Auswählen …** wählt ein anderes Programm, **Automatisch verwenden** geht zurück. |
| **Austauschordner** | Automatisch (Projekt-Cache oder temporärer Ordner) | Der Ordner, in dem das Bild ausgetauscht wird: Siderea Stack legt dort die Datei für GraXpert ab und beobachtet ihn auf das Ergebnis. Standardmäßig `cache/graxpert` im Projekt, ohne Projekt ein temporärer Ordner. |

Siehe [In GraXpert öffnen](/de/guide/graxpert).
