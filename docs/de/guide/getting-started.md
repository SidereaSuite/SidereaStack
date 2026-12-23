# Erste Schritte

Siderea Stack führt ein Bild des Nachthimmels durch Bearbeitungsschritte, einen nach dem anderen. Jeder Schritt
bleibt im Verlauf, du kannst also jederzeit zurück.

![Das Siderea-Stack-Fenster mit der Schrittleiste oben, dem Schritt Strecken und einer Vorher-Nachher-Vorschau](/images/window.jpg)

## Voraussetzungen

- **macOS:** ein Mac mit macOS 26 oder neuer.
- **Windows (Prototyp):** ein PC mit Windows 11 (64 Bit), siehe [Siderea Stack unter Windows](#siderea-unter-windows-prototyp).

## Dein erstes Bild

1. Klicke in der Symbolleiste auf **Öffnen** und wähle eine FITS-, XISF-, TIFF-, PNG-, JPEG- oder RAW-Datei oder ziehe die Datei aus dem Finder (Windows: Explorer) auf die Arbeitsfläche.
2. Wähle oben in der Schrittleiste einen Schritt, zum Beispiel **5 Strecken**.
3. Klicke im Werkzeugbereich ein Modul an, stelle seine Werte im Fenster **Moduleinstellungen** ein, das sich öffnet, und klicke auf **Anwenden**.
4. Mit **Widerrufen** nimmst du den letzten Schritt zurück, in der Verlaufsleiste (Knopf **Verlauf** in der Symbolleiste) siehst du alle Schritte.
5. Öffne den Schritt **7 Export** (oder klicke in der Symbolleiste auf **Exportieren**), wähle eine Voreinstellung wie **Teilen** oder **Archiv** oder stelle Format, Größe und Stretch selbst ein, prüfe die Vorschau und klicke auf **Exportieren**. Das Ergebnis ist eine JPEG-Datei, ein 16-Bit-PNG oder -TIFF oder ein 32-Bit-Float-TIFF, -FITS oder -XISF.

## Dein erster Stack

1. Öffne ein Projekt (**Neues Projekt…** im Startdialog) und bleibe im Schritt **1 Frames**. Klicke auf **Frames hinzufügen…** oder ziehe die Ordner mit deinen Lights, Darks, Flats und Bias aus dem Finder (Windows: Explorer) auf das Fenster.
2. Die Seitenleiste listet die Sessions und die Gruppen. Prüfe in der Tabelle, ob jedes Frame in der richtigen Gruppe und Session liegt, und klicke dann auf **Weiter: Analysieren**.
3. Siderea Stack vermisst die Lights und markiert die mit Wolken, verzogenen Sternen oder hellem Himmel samt Grund. Klicke ein Frame an, um es groß in der Vorschau zu sehen; mit der <kbd>Leertaste</kbd> spielst du die Lights ab, mit <kbd>←</kbd> und <kbd>→</kbd> blätterst du. Mit <kbd>X</kbd> nimmst du das angezeigte Frame aus dem Stack, mit **Alle Markierten ausschließen** alle markierten. Die Einzeltasten gelten, solange die Tabelle oder das Vorschaubild den Fokus hat; das Menü **Frame** hat dieselben Befehle mit Kurzbefehlen, die überall im Schritt gelten (<kbd>⌘</kbd><kbd>[</kbd>, <kbd>⌘</kbd><kbd>]</kbd>, <kbd>⇧</kbd><kbd>⌘</kbd><kbd>P</kbd>, <kbd>⌘</kbd><kbd>E</kbd>; unter Windows steht <kbd>Strg</kbd> für <kbd>⌘</kbd> und <kbd>Umschalt</kbd> für <kbd>⇧</kbd>). Ein Doppelklick auf ein Frame öffnet es als Bild, um genauer hinzusehen.
4. Klicke auf **Weiter: Stacken**, sieh dir Prüfungen und Master an und klicke auf **Stacking starten**. Das Ergebnis wird im Projekt gespeichert und öffnet sich als Bild; klicke auf **Weiter: Linear** und mach mit Schritt 4 weiter.

Die Einzelheiten stehen unter [Der Schritt Frames](/de/guide/window#der-schritt-frames), [Frames analysieren](/de/guide/analyze) und [Stacking](/de/guide/stacking).

Siderea Stack lässt sich mit der Tastatur und, auf dem Mac, mit VoiceOver bedienen; [Barrierefreiheit](/de/guide/accessibility) listet alle Tastenkürzel beider Systeme und die heutigen Grenzen auf.

::: tip Warum ist mein Bild so dunkel?
Astrobilder sind linear: Fast das ganze Signal liegt in den dunkelsten paar Prozent des Wertebereichs.
Siderea Stack streckt die Vorschau nur für die Anzeige. Die Pixeldaten bleiben linear, bis du sie selbst
streckst, zum Beispiel mit dem Modul [Histogram Stretch](/de/modules/histogram-stretch).
:::

## Siderea Stack unter Windows (Prototyp) {#siderea-unter-windows-prototyp}

Die Windows-Version ist ein Prototyp. Sie nutzt denselben Rechenkern wie die Mac-App in einem Fenster im selben Design, mit denselben Arbeitsschritten, Modulen und Dateiformaten. Sie ist weniger getestet als die Mac-App und nicht signiert.

Es gibt zwei Wege; keiner braucht etwas Zusätzliches:

- **Installer.** Starte `Siderea-Stack-<Version>-Win.exe`. Standardmäßig installiert er nur für dich (ohne Administratorrechte, nach `%LOCALAPPDATA%\Programs\Siderea`); ein Dialog am Anfang lässt dich auch für alle Benutzer wählen (`C:\Program Files\Siderea`). Er legt einen Eintrag im Startmenü an, auf Wunsch ein Desktop-Symbol, und unter **Einstellungen > Apps** einen Eintrag, der Siderea Stack wieder entfernt. Ein neueres Setup ersetzt die installierte Version. Das Deinstallieren entfernt das Programm, lässt aber deine Projekte und die Einstellungen, die Master-Bibliothek und das Absturzprotokoll in `%LOCALAPPDATA%\Siderea` stehen.
- **ZIP.** Entpacke `Siderea-Stack-<Version>-Win.zip` in einen Ordner, zum Beispiel `C:\Users\<du>\Siderea`, und starte `Siderea.exe` daraus. In diesen Ordner wird nichts geschrieben, er darf also schreibgeschützt sein.

Weil das Programm nicht signiert ist, zeigt Windows SmartScreen bei einem Download vielleicht **Der Computer wurde durch Windows geschützt** an. Wähle **Weitere Informationen** und dann **Trotzdem ausführen**.

Wenn du Siderea Stack mit Dateien startest, läuft nur ein Siderea Stack: `Siderea.exe <Pfad>` übergibt den Pfad an das schon offene Fenster und holt es nach vorn. Eine Sitzung oder ein Bearbeitungsprojekt ist ein Ordner namens `<Name>.sidereasession` oder `<Name>.sidereaedit`. Windows öffnet jeden Ordner mit einem Doppelklick im Explorer, wie er auch heißt; deshalb fügt der Installer dem Rechtsklick-Menü dieser beiden Ordnerarten **Mit Siderea Stack öffnen** hinzu (eine Aufgabe auf seiner Seite; unter Windows 11 bei **Weitere Optionen anzeigen**). Ein Frame-Projektordner hat diesen Eintrag nicht: nimm **Projekt öffnen…** oder ziehe ihn auf das Fenster.

Was anders ist als in der Mac-App:

- **Die Menüs sitzen unter der Titelleiste.** **Datei**, **Bearbeiten**, **Ansicht**, **Bild**, **Frame**, **Stack**, **Fenster** und **Hilfe** haben die Befehle der Mac-Menüleiste, und jeder Eintrag zeigt sein Kürzel. <kbd>Strg</kbd> ersetzt <kbd>⌘</kbd>; [Barrierefreiheit](/de/guide/accessibility#tastatur) listet die Kürzel beider Systeme, und einige Mac-Kürzel sind unter Windows anders. **Einstellungen…** steht im Menü **Datei**, **Über Siderea Stack** im Menü **Hilfe**. Das Fenster merkt sich Größe und Platz, den geöffneten Schritt, die Verlaufsleiste und die Breite des Werkzeugbereichs.
- **Explorer statt Finder.** Wo diese Seiten den Finder nennen, nimmt Windows den Explorer (**Im Explorer zeigen**).
- **Wo was liegt.** Die Einstellungen, die Master-Bibliothek und das Absturzprotokoll (`crash.log`, das sagt, warum Siderea Stack unerwartet geschlossen wurde) liegen in `%LOCALAPPDATA%\Siderea`.
- **Projekte merken sich nur Pfade.** Windows kennt keine Lesezeichen. Ein Frame, den du verschoben hast, findest du mit **Fehlende Frames suchen…** wieder, und ein zuletzt geöffnetes Projekt, dessen Ordner verschoben wurde, ist im Startdialog ausgegraut: öffne es mit **Projekt öffnen…**.
- **Kamera-RAW,** das du als Bild öffnest, entwickelt Siderea Stack selbst (LibRaw mit einem einfachen Weißabgleich) und nicht das System; die Farben können deshalb vom Mac abweichen. Das Stacken liest auf beiden Systemen die unentwickelten Sensordaten.
- **Noch nicht vorhanden:** einige der Screenreader-Extras aus [Barrierefreiheit](/de/guide/accessibility) und die Größen von Projekt und Frames in der Statusleiste.
