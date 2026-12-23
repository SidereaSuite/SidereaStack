# Barrierefreiheit

Siderea Stack lässt sich mit der Tastatur, mit VoiceOver und mit den Anzeigeeinstellungen von macOS bedienen. Diese Seite listet die Tastenkürzel,
sagt, was angesagt wird, welchen Einstellungen Siderea Stack folgt und wo heute die Grenzen liegen. Der Windows-Prototyp hat die Tastenkürzel in der Spalte
**Windows** der Tabellen unten und folgt einem Windows-Kontrastdesign, aber er hat keines der hier beschriebenen Screenreader-Extras.

## Tastatur

Auf dem Mac ist jeder Befehl der Menüleiste ohne Zeiger erreichbar. Die Kürzel unten sind die, die die Menüs zeigen. Um eines zu ändern, öffne
**Systemeinstellungen → Tastatur → Tastaturkurzbefehle → App-Kurzbefehle** und trage den Menüeintrag mit genau seinem Namen ein. Die
Einzeltasten unter [Tasten, die den Fokus brauchen](#tasten-die-den-fokus-brauchen) gehören zu einem Bedienelement und lassen sich nicht ändern.

Unter Windows sitzen die Menüs in einer Leiste unter der Titelleiste: **Datei**, **Bearbeiten**, **Ansicht**, **Bild**, **Frame**, **Stack**, **Fenster** und **Hilfe**, mit den
Befehlen der Mac-Menüs an denselben Stellen. Jeder Menüeintrag zeigt sein Kürzel, und die Kürzel wirken überall, wo der Tastaturfokus auch ist. Sie sind fest.
<kbd>Strg</kbd> ersetzt <kbd>⌘</kbd> und <kbd>Alt</kbd> ersetzt <kbd>⌥</kbd>. Wo der Mac eine dritte Sondertaste nimmt, braucht Windows mehr:
die Arbeitsschritte sind <kbd>Strg</kbd><kbd>Alt</kbd><kbd>1</kbd> bis <kbd>7</kbd>, die Desktops <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>1</kbd> bis <kbd>9</kbd>, das Verschieben eines Frames in eine Gruppe
<kbd>Strg</kbd><kbd>Alt</kbd><kbd>Umschalt</kbd><kbd>1</kbd> bis <kbd>4</kbd>, und ein Bildfenster verschiebst du mit <kbd>Strg</kbd><kbd>Umschalt</kbd> und einer Pfeiltaste und
änderst du mit <kbd>Strg</kbd><kbd>Alt</kbd><kbd>Umschalt</kbd> und einer Pfeiltaste (die Windows-Taste gehört dem System). Ein Strich in der Spalte **Windows** heißt, dass der Befehl
dort kein Kürzel hat; die Notiz sagt, wo du ihn findest.

Ist auf dem Mac die **Tastaturnavigation** (Systemeinstellungen → Tastatur) oder der **Vollständige Tastaturzugriff** (Systemeinstellungen → Bedienungshilfen → Tastatur) eingeschaltet, wechselst du mit <kbd>Tab</kbd> zwischen den Bedienelementen eines
Fensters. Öffnest du einen anderen Arbeitsschritt, wandert der Fokus in dessen Inhalt; du musst nicht noch einmal durch die Symbolleiste tabben. Unter Windows wechselt <kbd>Tab</kbd> immer zwischen den Bedienelementen.

### Menüs

**Ablage** (Windows: Menü **Datei**)

| Befehl | macOS | Windows |
|--------|-------|---------|
| **Bild öffnen…** | <kbd>⌘</kbd><kbd>O</kbd> | <kbd>Strg</kbd><kbd>O</kbd> (auch der Knopf in der Symbolleiste) |
| **Neuer Stack…** (öffnet Schritt 3) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>N</kbd> | <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>N</kbd> |
| **Frames sichten…** (öffnet Schritt 2) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>R</kbd> | <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>R</kbd> |
| **Neues Projekt…** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>N</kbd> | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>N</kbd> |
| **Projekt öffnen…** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>O</kbd> | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>O</kbd> |
| **Frames zum Projekt hinzufügen…** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>I</kbd> | <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>I</kbd> (auch der Button im Schritt Frames) |
| **Ordner zum Projekt hinzufügen…** | <kbd>⌥</kbd><kbd>⇧</kbd><kbd>⌘</kbd><kbd>I</kbd> | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>Umschalt</kbd><kbd>I</kbd> |
| **Zur Stack-Warteschlange hinzufügen …** (Projektordner für die [Stack-Warteschlange](/de/guide/stacking#stack-warteschlange) wählen) | – | – |
| **Datei-Header anzeigen…** (die FITS- oder XISF-Datei des aktiven Bildes) | – | – |
| **Bild schließen** (schließt das vorderste Bild; auf dem Mac schließt sich das Hilfe- oder Einstellungsfenster selbst; in Frames, Analysieren und Stacken, die die Bildfenster nicht zeigen, schließt sich auf dem Mac das Fenster selbst, nicht das Bild dahinter) | <kbd>⌘</kbd><kbd>W</kbd> | <kbd>Strg</kbd><kbd>W</kbd> |
| **Projekt sichern** | <kbd>⌘</kbd><kbd>S</kbd> | <kbd>Strg</kbd><kbd>S</kbd> (auch der Disketten-Knopf in der Symbolleiste) |
| **Projekt sichern unter…** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd> | <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>S</kbd> |
| **Exportieren…** (öffnet Schritt 7) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd> | <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>E</kbd> (auch der Knopf in der Symbolleiste) |
| **Beenden** (**Siderea Stack beenden** auf dem Mac; das Fenster fragt vorher nach ungesicherten Änderungen) | <kbd>⌘</kbd><kbd>Q</kbd> | <kbd>Alt</kbd><kbd>F4</kbd> |

**Bearbeiten**

| Befehl | macOS | Windows |
|--------|-------|---------|
| **Widerrufen** | <kbd>⌘</kbd><kbd>Z</kbd> | <kbd>Strg</kbd><kbd>Z</kbd> |
| **Wiederholen** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd> | <kbd>Strg</kbd><kbd>Y</kbd> und <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>Z</kbd> |
| **Schritte kopieren…** (die Schritte aus dem Verlauf des Bildes, siehe [Schritte auf ein anderes Bild übertragen](/de/guide/window#schritte-auf-ein-anderes-bild-ubertragen)) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>C</kbd> |
| **Schritte einfügen** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>V</kbd> | <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>V</kbd> |

In einem Textfeld machen die Tasten zuerst die Eingabe rückgängig. In den Schritten Frames, Analysieren und Stacken wirken sie auf das Projekt, in
den übrigen auf das Bild, siehe [Widerrufen im Projekt](/de/guide/window#widerrufen-im-projekt). Solange **Maske malen** an ist, nehmen sie stattdessen die Striche der Maske zurück und wiederholen sie, siehe [Widerrufen beim Malen](/de/guide/masks#widerrufen-beim-malen).

**Bild**

| Befehl | macOS | Windows |
|--------|-------|---------|
| **Modul anwenden** (das im Fenster Moduleinstellungen geöffnete Modul) | <kbd>⌘</kbd><kbd>Return</kbd> | <kbd>Strg</kbd><kbd>Eingabe</kbd> |
| **In GraXpert öffnen** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>G</kbd> |
| **GraXpert-Ergebnis laden …** | – | – |
| **Nicht mehr auf GraXpert warten** | – | – |

**Darstellung** (unter Windows **Ansicht**; die Zoom-Tasten wirken auf das aktive Bildfenster)

| Befehl | macOS | Windows |
|--------|-------|---------|
| Arbeitsschritt 1 bis 7 | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>1</kbd> bis <kbd>⌥</kbd><kbd>⌘</kbd><kbd>7</kbd> | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>1</kbd> bis <kbd>Strg</kbd><kbd>Alt</kbd><kbd>7</kbd> (auch die Schrittleiste) |
| **Verlauf** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> | <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>H</kbd> (auch der Knopf **Verlauf** in der Symbolleiste) |
| **Vergrößern** | <kbd>⌘</kbd><kbd>+</kbd> und <kbd>⌘</kbd><kbd>=</kbd> | <kbd>Strg</kbd><kbd>+</kbd> (die Taste, die auf einer US-Tastatur <kbd>=</kbd> ist; auch auf dem Ziffernblock) |
| **Verkleinern** | <kbd>⌘</kbd><kbd>−</kbd> | <kbd>Strg</kbd><kbd>−</kbd> (auch auf dem Ziffernblock) |
| **In Fenster einpassen** | <kbd>⌘</kbd><kbd>0</kbd> | <kbd>Strg</kbd><kbd>0</kbd> |
| **Tatsächliche Größe** | <kbd>⌘</kbd><kbd>1</kbd> | <kbd>Strg</kbd><kbd>1</kbd> |
| **Pixel-Fadenkreuz** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>P</kbd> | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>P</kbd> (<kbd>Alt</kbd> und eine Pfeiltaste auf dem Bild zeigen es auch) |
| **Maske zeigen** (die Maske des offenen Schritts als Einfärbung auf dem Bild, siehe [Masken](/de/guide/masks#die-maske-anzeigen)) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>K</kbd> |
| **Maske malen** (die Maske auf das Bild malen, siehe [Masken](/de/guide/masks#gemalte-maske)) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>B</kbd> |
| **Radierer** (der Pinsel wird beim Malen der Maske zum Radierer) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>E</kbd> | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>E</kbd> |
| **Lupe in der Mitte** (Schritt Analysieren) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>L</kbd> | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>L</kbd> |
| **Lupe verschieben** (Schritt Analysieren) | <kbd>⌥</kbd> und eine Pfeiltaste | <kbd>Alt</kbd> und eine Pfeiltaste |
| **Auto-Stretch** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>A</kbd> | <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>A</kbd> (auch **Auto** in der Titelleiste des Bildfensters) |

**Fenster** (die Bildfenster sind keine Systemfenster; über diese Befehle erreichst du sie)

| Befehl | macOS | Windows |
|--------|-------|---------|
| **Nächstes Bildfenster** / **Vorheriges Bildfenster** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>→</kbd> / <kbd>⌥</kbd><kbd>⌘</kbd><kbd>←</kbd> | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>→</kbd> / <kbd>Strg</kbd><kbd>Alt</kbd><kbd>←</kbd> |
| **Bild minimieren** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>M</kbd> | <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>M</kbd> |
| **Bildfenster verschieben** | <kbd>⌃</kbd><kbd>⌘</kbd> und eine Pfeiltaste | <kbd>Strg</kbd><kbd>Umschalt</kbd> und eine Pfeiltaste |
| **Bildfenstergröße ändern** | <kbd>⌃</kbd><kbd>⇧</kbd><kbd>⌘</kbd> und eine Pfeiltaste | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>Umschalt</kbd> und eine Pfeiltaste |
| **Bild auf Desktop verschieben** | das Untermenü listet die anderen Desktops | – (Menü **Fenster → Bild auf Desktop verschieben**) |
| **Verglichene Bilder blinken lassen** / **Blinken beenden** (die Bilder eines Vergleichs von [Stack-Varianten](/de/guide/window#die-varianten-eines-stacks-vergleichen)); im Bild auch <kbd>B</kbd>, und die <kbd>Leertaste</kbd> hält an | – | – |
| **Verglichene Fenster lösen** / **Verglichene Fenster koppeln** | – | – |
| **Stack-Warteschlange** (öffnet das Fenster der [Stack-Warteschlange](/de/guide/stacking#stack-warteschlange)) | – | – (Menü **Fenster → Stack-Warteschlange**) |
| **Warteschlange starten** (im Fenster Stack-Warteschlange) | <kbd>⌘</kbd><kbd>R</kbd> | <kbd>Strg</kbd><kbd>R</kbd> |
| Desktop 1 bis 9 zeigen | <kbd>⌃</kbd><kbd>⌥</kbd><kbd>1</kbd> bis <kbd>⌃</kbd><kbd>⌥</kbd><kbd>9</kbd> | <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>1</kbd> bis <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>9</kbd> |

**Frame** (das Menü folgt dem geöffneten Schritt; die Befehle des Schritts Frames stehen auch im Kontextmenü der Frames)

| Befehl | macOS | Windows |
|--------|-------|---------|
| Schritt Frames: **Verschieben nach** Lights, Darks, Flats, Bias | <kbd>⌃</kbd><kbd>⌘</kbd><kbd>1</kbd> bis <kbd>⌃</kbd><kbd>⌘</kbd><kbd>4</kbd> | <kbd>Strg</kbd><kbd>Alt</kbd><kbd>Umschalt</kbd><kbd>1</kbd> bis <kbd>Strg</kbd><kbd>Alt</kbd><kbd>Umschalt</kbd><kbd>4</kbd> |
| Schritt Frames: **Aus dem Stack nehmen** / **Wieder in den Stack** | <kbd>⌘</kbd><kbd>E</kbd> | <kbd>Strg</kbd><kbd>E</kbd> |
| Schritt Frames, Mosaik-Modus: **Kachel** (eine Kachel des Projekts oder **Automatisch**) | – | – |
| Schritt Frames: **Als Bild öffnen** | <kbd>⌘</kbd><kbd>↓</kbd> | <kbd>Strg</kbd><kbd>↓</kbd> |
| Schritt Frames: **Datei-Header anzeigen…** (ein FITS- oder XISF-Frame) | – | – |
| Schritt Frames: **Im Finder zeigen** | <kbd>⌘</kbd><kbd>R</kbd> | <kbd>Strg</kbd><kbd>R</kbd> (**Im Explorer zeigen**) |
| Schritt Frames: **Aus dem Projekt entfernen** | <kbd>⌘</kbd><kbd>⌫</kbd> | <kbd>Strg</kbd><kbd>Entf</kbd> |
| Schritt Analysieren: **Vorheriges Frame** / **Nächstes Frame** | <kbd>⌘</kbd><kbd>[</kbd> / <kbd>⌘</kbd><kbd>]</kbd> | <kbd>Strg</kbd><kbd>[</kbd> / <kbd>Strg</kbd><kbd>]</kbd>; <kbd>←</kbd> / <kbd>→</kbd>, solange die Tabelle oder die Vorschau den Fokus hat |
| Schritt Analysieren: **Abspielen** / **Pause** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>P</kbd> | <kbd>Strg</kbd><kbd>Umschalt</kbd><kbd>P</kbd>; <kbd>Leertaste</kbd>, solange die Tabelle oder die Vorschau den Fokus hat |
| Schritt Analysieren: **Aus dem Stack nehmen** / **Wieder in den Stack** | <kbd>⌘</kbd><kbd>E</kbd> | <kbd>Strg</kbd><kbd>E</kbd>; <kbd>X</kbd>, solange die Tabelle oder die Vorschau den Fokus hat |

**Fenster Datei-Header** (**Datei-Header anzeigen…**)

| Befehl | macOS | Windows |
|--------|-------|---------|
| Zum Suchfeld springen | <kbd>⌘</kbd><kbd>F</kbd> | <kbd>Strg</kbd><kbd>F</kbd> |
| **Kopieren** der ausgewählten Zeilen oder aller angezeigten (solange das Suchfeld nicht den Fokus hat) | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Strg</kbd><kbd>C</kbd> |
| Suche leeren; bei leerem Feld das Fenster schließen | <kbd>Esc</kbd> | <kbd>Esc</kbd> |

**Stack**

| Befehl | macOS | Windows |
|--------|-------|---------|
| **Stacking starten** / **Master bauen** (im Schritt Stacken) | <kbd>⌘</kbd><kbd>Return</kbd> | <kbd>Strg</kbd><kbd>Eingabe</kbd> |
| **Stack abbrechen** (wirkt aus jedem Schritt, solange ein Stack läuft) | <kbd>⌘</kbd><kbd>.</kbd> | <kbd>Strg</kbd><kbd>.</kbd> |
| **Stack-Varianten…** (öffnet den Dialog der [Stack-Varianten](/de/guide/stacking#stack-varianten)) | – | – |

**Hilfe** (die Kürzel des Macs gelten, solange das Hilfefenster vorn liegt)

| Befehl | macOS | Windows |
|--------|-------|---------|
| **Siderea Stack Hilfe** (aus jedem Fenster) | <kbd>⌘</kbd><kbd>?</kbd> | <kbd>F1</kbd> (auch der Info-Knopf in der Symbolleiste) |
| **Über Siderea Stack** (Version, die Quellen der Himmelskataloge und die Lizenz von LibRaw; auf dem Mac im Menü **Siderea Stack**) | – | – (Menü **Hilfe**) |
| **Zurück** | <kbd>⌘</kbd><kbd>[</kbd> | <kbd>Alt</kbd><kbd>←</kbd> (auch der Pfeilknopf des Hilfefensters) |
| **Vorwärts** | <kbd>⌘</kbd><kbd>]</kbd> | <kbd>Alt</kbd><kbd>→</kbd> (auch der Pfeilknopf des Hilfefensters) |
| **Suchen…** | <kbd>⌘</kbd><kbd>F</kbd> | <kbd>Strg</kbd><kbd>F</kbd> |

Auf dem Mac sind <kbd>⌘</kbd><kbd>[</kbd> und <kbd>⌘</kbd><kbd>]</kbd> im Hauptfenster **Vorheriges Frame** und **Nächstes Frame** und im Hilfefenster **Zurück**
und **Vorwärts**; das vorderste Fenster entscheidet. Im Hilfefenster zoomen <kbd>⌘</kbd><kbd>+</kbd> und <kbd>⌘</kbd><kbd>−</kbd> weiterhin das Bild des
Hauptfensters, nicht den Hilfetext; um den Text zu vergrößern, ziehe auf dem Trackpad zwei Finger auseinander, und mit einem Wischen nach links oder
rechts mit zwei Fingern gehst du zurück und vor.

**Einstellungen:** **Siderea Stack → Einstellungen…** auf dem Mac und **Datei → Einstellungen…** oder der Zahnrad-Knopf in der Symbolleiste unter Windows; das Kürzel ist <kbd>⌘</kbd><kbd>,</kbd> auf dem Mac und <kbd>Strg</kbd><kbd>,</kbd> unter Windows.

### Knöpfe

| Befehl | macOS | Windows |
|--------|-------|---------|
| **Anwenden** (die Parameter eines Moduls) | <kbd>⌘</kbd><kbd>Return</kbd> | <kbd>Strg</kbd><kbd>Eingabe</kbd> |
| **Stacking starten** / **Master bauen** | <kbd>⌘</kbd><kbd>Return</kbd> | <kbd>Strg</kbd><kbd>Eingabe</kbd> |

<kbd>Return</kbd> allein bestätigt nur den Wert in einem Feld, damit nie versehentlich ein Modul angewendet oder ein Stack gestartet wird.

Auf dem Mac (<kbd>⌘</kbd><kbd>Return</kbd>) und unter Windows (<kbd>Strg</kbd><kbd>Eingabe</kbd>) ist das Tastenkürzel für ein Modul, das im [Fenster Moduleinstellungen](/de/guide/window) geöffnet ist, das von **Bild → Modul anwenden**; es wirkt also auch, wenn das Hauptfenster den Fokus hat, zum Beispiel nachdem du ins Bild geklickt hast, um die Live-Vorschau zu beurteilen. Die Anwenden-Knöpfe der Fenster von Stretch und Kurven tragen es selbst.

### Tasten, die den Fokus brauchen

Diese Tasten gehören zu einer Ansicht und wirken, solange sie den Tastaturfokus hat (klicke sie an oder drücke <kbd>Tab</kbd>, bis sie den Ring hat).
Sie nehmen nie einem Textfeld, dem Regler **Tempo** oder einem Menü eine Taste weg.

| Wo | Tasten |
|----|--------|
| Tabelle oder Vorschau im [Schritt Analysieren](/de/guide/analyze#die-vorschau) | <kbd>←</kbd> / <kbd>→</kbd> voriges oder nächstes Frame, <kbd>Leertaste</kbd> abspielen und anhalten, <kbd>X</kbd> das gezeigte Frame aus dem Stack nehmen oder wieder aufnehmen |
| Lupe im Schritt Analysieren | <kbd>Esc</kbd> schließt sie |
| Bild des [Schritts Export](/de/guide/window#das-overlay) mit Overlay | <kbd>←</kbd> <kbd>→</kbd> <kbd>↑</kbd> <kbd>↓</kbd> bewegen den gewählten Overlay-Block um 0,1 % der Bildhöhe (<kbd>⇧</kbd> um 1 %), <kbd>Tab</kbd> / <kbd>⇧</kbd><kbd>Tab</kbd> wählen den nächsten oder vorigen Block und verlassen das Bild nach dem letzten; VoiceOver bekommt dasselbe als Aktionen |
| Bild beim Malen der Maske | Halte die <kbd>Leertaste</kbd> und ziehe, um zu verschieben; sonst malt die Maus (Malen braucht den Zeiger) |
| Bildfenster eines [Vergleichs von Stack-Varianten](/de/guide/window#die-varianten-eines-stacks-vergleichen) | <kbd>B</kbd> startet und beendet das Blinken durch die Bilder des Vergleichs, die <kbd>Leertaste</kbd> hält es an |
| Bild (vergrößert) | Pfeiltasten, <kbd>Bild ↑</kbd>, <kbd>Bild ↓</kbd>, <kbd>Pos1</kbd>, <kbd>Ende</kbd> verschieben den Ausschnitt |
| Bild mit Pixel-Fadenkreuz | <kbd>⌥</kbd> (Windows: <kbd>Alt</kbd>) und eine Pfeiltaste bewegen es um ein Pixel (<kbd>⇧</kbd><kbd>⌥</kbd> um zehn), <kbd>Esc</kbd> entfernt es |
| Ein Punkt der Kurve in [Kurven](/de/modules/curves#der-kurveneditor) | <kbd>Tab</kbd> springt von Punkt zu Punkt, Pfeiltasten bewegen den Punkt um 1 % (<kbd>⌥</kbd> und eine Pfeiltaste um 0,1 %; Windows: <kbd>Alt</kbd>), <kbd>⌫</kbd> löscht ihn (Windows: <kbd>Entf</kbd> oder <kbd>Rücktaste</kbd>) |
| Ein Dreieck im [Stretch-Fenster](/de/modules/histogram-stretch#das-stretch-fenster) | <kbd>Tab</kbd> springt von Dreieck zu Dreieck, <kbd>←</kbd> / <kbd>→</kbd> verschieben es um 0,0005 (<kbd>⇧</kbd> und eine Pfeiltaste um 0,01; Windows: <kbd>Umschalt</kbd>); mit VoiceOver ändert Wischen nach oben oder unten es um 0,005 |
| Frames-Tabelle | <kbd>↑</kbd> / <kbd>↓</kbd> wählen das vorige oder nächste Frame, <kbd>Return</kbd> öffnet das gewählte Frame als Bild. |
| Griff zwischen Werkzeugbereich und Bildfläche (**Breite des Werkzeugbereichs**) | <kbd>←</kbd> / <kbd>→</kbd> schmaler oder breiter |
| Trenner zwischen Diagramm, Tabelle und Vorschau des Schritts Analysieren (Windows) | <kbd>←</kbd> / <kbd>→</kbd> oder <kbd>↑</kbd> / <kbd>↓</kbd> bewegen den Trenner |
| **Vergleichstrenner** von vorher und nachher | <kbd>←</kbd> / <kbd>→</kbd> bewegen ihn um 1 % |
| Ein Eintrag der Master-Bibliothek (nur auf dem Mac) | <kbd>Leertaste</kbd> wählt, <kbd>Return</kbd> benennt um, <kbd>⌫</kbd> fragt, ob er gelöscht werden soll |
| Ein Desktop oder ein Master, solange du ihn umbenennst | <kbd>Return</kbd> übernimmt den Namen, <kbd>Esc</kbd> lässt ihn, wie er war |
| Die Notiz einer Session | <kbd>Tab</kbd> verlässt das Feld (<kbd>⇧</kbd><kbd>Tab</kbd> geht zurück) |

### Dialoge

<kbd>Return</kbd> drückt den hervorgehobenen Knopf, <kbd>Esc</kbd> bricht ab. Im Startdialog ist **Letztes Projekt fortführen** der Standardknopf,
und **Fertig** schließt **Sessions und Kalibrierung** und **Sessions verwalten**; <kbd>Esc</kbd> schließt beide ebenfalls. Eine Frage, bei der
etwas verloren ginge, hat diese Wahl nie als Standard: Entfernst du einen Desktop, bricht <kbd>Return</kbd> ab, solange **Verwerfen und entfernen**
gewählt ist.

## VoiceOver

Dieser Abschnitt beschreibt VoiceOver auf dem Mac. Der Windows-Prototyp gibt seinen Bedienelementen Namen, die ein Screenreader lesen kann, sagt an, wenn ein Stack-Lauf oder die Analyse endet und ein Bildfeld gelöst ist, hat aber sonst keine
Ansagen, keinen Audiografen und keine Tabellennavigation und wurde nicht mit der Windows-Sprachausgabe (Narrator) getestet.

- **Schrittleiste.** Jeder Schritt wird als „Schritt n von 7“ gelesen, mit *läuft* und seinem Fortschritt, solange er läuft, mit *fertig*, wenn er es ist, und mit
  *Stack beendet* oder *Stack fehlgeschlagen*, bis du es gesehen hast. Der geöffnete Schritt ist als gewählt markiert. Öffnest du einen
  anderen Schritt, sagt VoiceOver ihn an, und der Fokus wandert in seinen Inhalt.
- **Modulkacheln und Fenster Moduleinstellungen.** In Linear, Strecken und Feinschliff ist jedes Modul ein Knopf, den VoiceOver als Nummer und Name liest (zum Beispiel *3, Drehen*), mit dem Hinweis *Öffnet die Einstellungen in einem Fenster*; das geöffnete Modul markiert VoiceOver als gewählt. Das gilt auch für [Histogram Stretch](/de/modules/histogram-stretch), [Arcsinh Stretch](/de/modules/arcsinh-stretch) und [Kurven](/de/modules/curves): Sie öffnen ihre eigenen Fenster. Mit der Tastatur wandert <kbd>Tab</kbd> in die Kacheln, <kbd>←</kbd> / <kbd>→</kbd> springen zur vorigen oder nächsten Kachel, <kbd>↑</kbd> / <kbd>↓</kbd> eine Reihe nach oben oder unten, und <kbd>Leertaste</kbd> oder <kbd>Return</kbd> öffnet oder schließt das Modul; die Kachel mit dem Fokus hat einen Ring in der Akzentfarbe. Das Fenster Moduleinstellungen ist ein eigenes Fenster: Sind mehrere Bilder offen, ist sein erstes Bedienelement das Menü **Bild**, und **Anwenden** nennt in einem Hinweis den Grund, warum es nicht benutzt werden kann, solange es abgeblendet ist.
- **Ansagen.** Siderea Stack spricht, wenn etwas fertig wird, auf das du nicht gewartet hast: *Wird verarbeitet…* und *Bereit* in der Statusleiste, das Ende
  eines Stacks (fertig, fehlgeschlagen oder abgebrochen), *Analyse beendet*, *Cache geleert*, *Export beendet*, *Frame-Bericht exportiert*, das Ergebnis
  von **Fehlende Frames suchen…** und die Fehlerzeile unter den Reglern eines Moduls, wenn die Live-Vorschau scheitert.
- **Dock-Symbol.** Endet ein Stack, während Siderea Stack im Hintergrund ist, hüpft das Dock-Symbol einmal und zeigt eine Plakette (Häkchen oder
  Ausrufezeichen), bis du zurückkommst, siehe [Stacking](/de/guide/stacking). Unter Windows blinkt stattdessen die Schaltfläche von Siderea Stack in der Taskleiste. Eine Marke an der Nummer von Schritt 3 bleibt, bis du den Schritt
  Stacken öffnest.
- **Nachtdiagramm.** Das Diagramm wird als Ganzes gelesen (Zahl der Lights und wie viele markiert sind); jeder Punkt mit dem Namen des Frames, seinem
  Wert und *Markiert* oder *Ausgeschlossen*. Der **Audiograf** von VoiceOver und der Diagramm-Rotor spielen die Frames in der Reihenfolge ab, in der sie
  aufgenommen wurden, eine Reihe je Gruppe. Dieselben Frames zeigt die Tabelle im [Schritt Analysieren](/de/guide/analyze#das-nachtdiagramm).
- **Histogram.** Es wird mit den Werten jedes Kanals gelesen und mit seiner Skala (linear oder logarithmisch).
- **Kurven.** Jeder Punkt der Kurve wird gelesen als „Punkt 2 von 5, Eingang 34 %, Ausgang 41 %“; mit der Einstellen-Geste von VoiceOver (Auf und Ab) verschiebst du seinen Ausgang um 1 %.
- **Bild.** Der Schalter und der Menüeintrag **Maske zeigen** sagen *Maske wird gezeigt* und *Maske ausgeblendet* an; die Einfärbung selbst ist ein Bild und wird nicht gelesen. Das Pixel-Fadenkreuz liest die Position und die Werte des Pixels. Regler wie der Vergleichstrenner und die Breite des Werkzeugbereichs lassen
  sich mit der Einstellgeste von VoiceOver verstellen.
- **Listen und Raster.** Die Zellen der Session-Übersicht und der Kalibrierungsmatrix sowie die Einträge von **Sessions verwalten** werden mit Session,
  Spalte und Inhalt gelesen, mit *Warnung* davor, wo eine Warnmarke steht. Die Einträge der Master-Bibliothek und die Desktops bieten VoiceOver-Aktionen
  (**Umbenennen**, **Im Finder zeigen**, **Löschen…**, **Desktop entfernen…**). Im Mosaik-Modus ist jede Zeile der Kacheltabelle ein Satz (Kachel, Frames, Belichtung, Rückstand zur besten Kachel, Solve-Zustand) und lässt sich mit den Pfeiltasten wählen; die Karte daneben ist Dekoration und wird ausgelassen. Der Schalter **Kacheln** im Bildfenster eines Mosaiks nennt seinen Zustand, und seine Legende nennt jede Kachel.
- **Knöpfe, die nicht benutzbar sind,** nennen den Grund, wo es darauf ankommt: **Stacking starten**, **Anwenden** und **Letztes Projekt fortführen**
  geben ihn in der Kurzinfo und als VoiceOver-Hinweis an.

## Der Frame-Bericht

Das **PDF** des Frame-Berichts ist ein getaggtes PDF (PDF/UA, ISO 14289-1): Es hat eine Sprache und einen Titel, eine Struktur mit genau einer Überschrift 1 und den
Überschriften darunter in der richtigen Reihenfolge, für jede Tabelle des Berichts eine echte Tabelle mit Spaltenköpfen und Zeilenköpfen, eine Lesereihenfolge, die der
Seite folgt, und eingebettete Schriften; ein Screenreader liest es also als Dokument und nicht als lose Textstücke. Eine Tabelle, die über einen Seitenumbruch geht,
wiederholt ihren Kopf für das Auge auf der nächsten Seite; ein Screenreader liest den Kopf nur einmal. Die runde Warnmarke in der Kalibrierungstabelle wird als
Wort „Warnung“ gelesen. Schmuck (Linien, die Kästen hinter den Zahlen, die Fußzeile) ist als Schmuck gekennzeichnet. Der Bericht enthält keine Bilder, also gibt es
keinen Alternativtext zu schreiben. Der Bericht ist in jedem Farbschema weißes Papier, mit Textfarben von mindestens 4,5:1. Neben dem PDF schreibt **Bericht exportieren**
denselben Bericht als **HTML**-Seite, für den Bildschirm gesetzt (Hauptbereich-Landmarke, Überschriften, Tabellen, Text ab 16 px, Umbruch bis 320 px), und eine
**CSV**-Datei mit jeder Datei des Stacks, für alle, die diese Formen vorziehen. Siehe [Der Frame-Bericht](/de/guide/window#der-frame-bericht).

## Anzeigeeinstellungen

Auf dem Mac beachtet Siderea Stack **Kontrast erhöhen**, **Transparenz reduzieren** und **Unterscheiden ohne Farben** aus Systemeinstellungen → Bedienungshilfen → Anzeige.
Unter Windows beachtet es ein Kontrastdesign (die Farben des Fensters kommen aus dem Design); die anderen beiden haben dort noch keine Entsprechung.
Was jede Einstellung ändert, steht unter [Darstellung und Bedienungshilfen](/de/guide/window#darstellung-und-bedienungshilfen). Nebentext erreicht ein
Kontrastverhältnis von 4,5:1, die Rahmen von Bedienelementen 3:1 auf den Flächen, auf denen sie liegen, im hellen wie im dunklen Farbschema. Ein Zustand wird nie nur durch Farbe oder
Abdunkeln gezeigt: Die Gruppen des Nachtdiagramms unterscheiden sich auch durch die Form, und markierte Frames sind Rauten.

Unter **Siderea Stack → Einstellungen…** (Windows: der Zahnrad-Knopf in der Symbolleiste) stellst du das Aussehen selbst ein, siehe [Einstellungen](/de/guide/settings#erscheinungsbild):

- **Farbschema:** System, Hell oder Dunkel. Es gilt sofort.
- **Textgröße:** 100, 115, 130 oder 150 %. Text, Zeilen, Leisten, Schaltflächen und Spalten wachsen zusammen; sie gilt nach einem Neustart.
- **Sheets lassen sich in der Größe ändern.** **Sessions und Kalibrierung**, **Sessions verwalten** und der Dialog zum Entfernen eines Desktops lassen sich größer
  und kleiner ziehen; in einem kleinen Sheet scrollt der Inhalt, statt abgeschnitten zu werden.
- **Scrollbalken** (macOS) folgen **Scrollbalken einblenden** in den Systemeinstellungen → Erscheinungsbild (Automatisch, Beim Scrollen, Immer).

## Was noch nicht geht

- **Raster sind beschriftete Zellen, keine Tabellen.** Auf dem Mac sind die Tabellen der Schritte **Frames** und **Analysieren** macOS-Tabellen mit Sortierung und Auswahl.
  Die Session-Übersicht, die Kalibrierungsmatrix, die Listen von **Sessions verwalten** und der Bereich Fortschritt werden Zelle für Zelle und Zeile für
  Zeile mit einer Beschriftung gelesen, die die Spalte enthält; die Tabellennavigation von VoiceOver gibt es dort nicht.
- **Die Textgröße folgt nicht macOS.** macOS kennt keine systemweite Textgröße für Mac-Apps; Siderea Stack hat eine eigene Einstellung **Textgröße** (100 bis 150 %), die
  einen Neustart braucht. Sie skaliert das Hauptfenster; die Titelleiste der Bildfenster, die Hilfeseiten und das Einstellungsfenster behalten ihre Größe. Die Bilder
  lassen sich zoomen, die Hilfeseiten auch (zwei Finger auseinanderziehen). Auch Windows hat eine eigene Einstellung für die Textgröße, der Siderea Stack nicht folgt.
- **Die Hilfeseiten sind auf dem Mac dunkel.** Das Farbschema gilt für die App; das eingebaute Hilfefenster und die Website behalten ihren dunklen Look. Unter Windows folgt das Hilfefenster dem Farbschema.
- **Die Fläche hinter dem Bild ist in jedem Farbschema dunkel,** mit Absicht, damit schwache Nebel gegen Schwarz beurteilt werden. Der Frame-Bericht ist immer weißes Papier.
- **An wenigen Stellen zeigt der Zeiger mehr als die Tastatur.** Die Werte unter dem Zeiger sind die Pixelanzeige; für die Tastatur gibt es das
  [Pixel-Fadenkreuz](/de/guide/window#zoomen-und-verschieben). Einige Kürzel stehen nur in Kurzinfos, die den Zeiger brauchen; alle stehen in den Tabellen
  oben. Ein Punkt des Nachtdiagramms wird per Klick gewählt; mit der Tastatur nimmst du die Tabelle oder die Frame-Tasten des Schritts Analysieren.
- **Ziehen hat ein Menü als Zwilling.** Bildfenster verschiebst und skalierst du mit dem Menü **Fenster**, Frames verschiebst du mit dem Menü **Frame**
  in eine Gruppe oder Session, und Dateien öffnest und fügst du mit dem Menü **Ablage** hinzu; ein Ziehen ist nie nötig.
- **Bildfenster sind keine Systemfenster.** Die Fensterbefehle des Systems erreichen sie nicht. Nimm das Menü **Fenster** von Siderea Stack, siehe
  [Bildfenster](/de/guide/window#bildfenster).
- **Einzeltasten lassen sich nicht ändern.** <kbd>Leertaste</kbd>, <kbd>X</kbd> und die Pfeiltasten des Schritts Analysieren wirken nur mit dem Fokus in
  der Tabelle oder der Vorschau; das Menü **Frame** hat dieselben Befehle mit Sondertasten, die du auf dem Mac umbelegen kannst.
- **Das PDF des Frame-Berichts zeichnet manche Zeichen als Fragezeichen.** Die Schrift im PDF hat nicht für jedes Zeichen eine Glyphe, zum Beispiel für chinesische
  Zeichen in einem Dateinamen; sie werden als Fragezeichen gezeichnet. Ein Screenreader liest trotzdem die echten Zeichen, weil das PDF sie für diese Wörter als
  Ersatztext mitführt; beim Kopieren des Textes aus dem PDF können die Fragezeichen herauskommen. Die **HTML**-Seite und die **CSV** des Berichts zeigen jedes Zeichen.
- **Das PDF des Frame-Berichts hat keine Lesezeichen.** In der Seitenleiste des Readers gibt es keine Gliederung zum Anspringen; mit einem Screenreader gehst du stattdessen durch die Überschriften des Dokuments.
- **Windows hat weniger Tastaturwege.** Die Kürzel, die in den Tabellen oben einen Strich haben, gibt es noch nicht. Dafür brauchst du den Zeiger oder die Buttons.

Findest du etwas, das mit deinem Aufbau nicht funktioniert, sag uns bitte, welchen Schritt und welche Hilfstechnik du benutzt.
