# In GraXpert öffnen

[GraXpert](https://graxpert.com) entfernt Gradienten und Rauschen und ist für viele der übliche Schritt nach dem Stacking.
**In GraXpert öffnen** übergibt das vorderste Bild an GraXpert und holt das Ergebnis als neues Bild zurück: ein Klick hin, ein Klick zurück.
GraXpert bedienst du selbst; Siderea Stack gibt nur das Bild weiter und übernimmt, was GraXpert speichert.

GraXpert ist ein eigenes Programm mit eigener Lizenz. Siderea Stack enthält es nicht; installiere es von der eigenen Webseite.

## So läuft es ab

1. Öffne das Bild und wähle **Bild → In GraXpert öffnen** (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>G</kbd> / <kbd>Strg</kbd><kbd>Alt</kbd><kbd>G</kbd>) oder die Kachel **GraXpert**
   unter **Bild** (Tooltip **In GraXpert öffnen**) im Werkzeugpanel der Schritte Linear, Stretch und Finish. Siderea Stack schreibt das Bild als lineare
   32-Bit-Float-FITS-Datei, so wie es an dieser Stelle der History ist und ohne Anzeige-Stretch, in den Austauschordner und
   startet GraXpert mit dieser Datei. Die Statusleiste meldet **In GraXpert geöffnet, warte auf das Ergebnis …**.
2. Arbeite in GraXpert und speichere das Ergebnis **in denselben Ordner**, als FITS- oder XISF-Datei. GraXpert nennt es meist wie die übergebene Datei
   mit angehängtem `_GraXpert`; jede neuere Bilddatei im Ordner zählt, die so benannten zuerst.
3. Ist die Datei vollständig, öffnet Siderea Stack sie ohne Rückfrage als neues Bild in einem eigenen Fenster; das gesendete Bild bleibt mit seiner History, wie es ist.
4. Lehnt Siderea Stack das Ergebnis ab (andere Größe oder Kanalzahl oder eine Datei, die sich nicht lesen lässt), sagt es in der Statusleiste warum
   und hört auf zu warten: Speichere ein korrigiertes Ergebnis und sende das Bild erneut. Eine TIFF-Datei im Austauschordner wird bemerkt, lässt sich aber nicht lesen: Speichere FITS oder XISF.

Um das Warten zu beenden, etwa weil du GraXpert ohne Speichern geschlossen hast, wähle **Bild → Nicht mehr auf GraXpert warten**. Solange ein Bild wartet, sagt das der Tooltip der Kachel, und das erneute Senden desselben Bildes ersetzt das erste Warten.

## Was erhalten bleibt

- Das Ergebnis muss **dieselbe Größe und Zahl an Farbkanälen** haben wie das gesendete Bild. Sonst öffnet Siderea Stack es nicht und sagt,
  warum.
- Header und Weltkoordinaten (WCS) des gesendeten Bildes bleiben erhalten; nur die Pixel kommen aus dem Ergebnis. Die Geometrie
  ändert sich nicht, die Koordinaten bleiben gültig.
- Das Ergebnis ist ein neues Bild ohne eigene History und nicht an die Ergebnisdatei im Austauschordner gebunden.
- Ein Bearbeitungsprojekt, das einen Schritt **GraXpert** aus einer älteren Version enthält, hat kein Modul mit Werten: Beim Öffnen hält es an diesem
  Schritt mit einer Meldung an, weil sich GraXpert von Siderea Stack aus nicht noch einmal ausführen lässt.

## Einstellungen

In den Einstellungen hat die Gruppe **GraXpert** das **GraXpert-Programm** (**Automatisch** sucht an den üblichen Stellen deines Systems, siehe unten) und den **Austauschordner** (**Automatisch** ist `cache/graxpert` im Projekt, ohne Projekt ein temporärer Ordner).
**Auswählen …** nimmt ein anderes Programm oder einen anderen Ordner, **Automatisch verwenden** geht zurück. Siehe [Einstellungen](/de/guide/settings#werkzeuge).

Wo Siderea Stack nach GraXpert sucht:

| System | Orte |
|--------|------|
| macOS | eine App, deren Name mit `GraXpert` beginnt, in `/Applications`, dann in `~/Applications` |
| Windows | `GraXpert.exe`, in einem Ordner `GraXpert` oder direkt in `%LOCALAPPDATA%\Programs` und `%ProgramFiles%` |
| Linux | `graxpert` in den Ordnern von `PATH`, dann `~/.local/bin/graxpert`, `/opt/GraXpert/GraXpert`, `/usr/local/bin/graxpert`, dann ein AppImage, dessen Name mit `GraXpert` beginnt, in `~/Applications` oder `~/Downloads` |

Wird GraXpert nicht gefunden, sagt Siderea Stack **GraXpert wurde nicht gefunden.** und zeigt die Adresse der Download-Seite, die du mit **Link kopieren** kopieren kannst; die App öffnet selbst keine Webseiten.
