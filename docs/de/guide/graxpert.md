# In GraXpert öffnen

[GraXpert](https://graxpert.com) entfernt Gradienten und Rauschen und ist für viele der übliche Schritt nach dem Stacking.
**In GraXpert öffnen** übergibt das vorderste Bild an GraXpert und holt das Ergebnis als neues Bild zurück (auf Windows als Schritt
der History): ein Klick hin, ein Klick zurück. GraXpert bedienst du selbst; Siderea Stack gibt nur das Bild weiter und übernimmt, was GraXpert speichert.

GraXpert ist ein eigenes Programm mit eigener Lizenz. Siderea Stack enthält es nicht; installiere es von der eigenen Webseite.

## So läuft es ab

1. Öffne das Bild und wähle **Bild → In GraXpert öffnen** (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>G</kbd>, auf Windows <kbd>Strg</kbd><kbd>Alt</kbd><kbd>G</kbd>) oder die Kachel **GraXpert**
   unter **Bild** (Tooltip **In GraXpert öffnen**) im Panel der Schritte Linear, Strecken und Feinschliff. Siderea Stack schreibt das Bild als lineare
   32-Bit-Float-FITS-Datei, so wie es an dieser Stelle der History ist und ohne Anzeige-Stretch, in den Austauschordner und
   startet GraXpert mit dieser Datei.
2. Die Statusleiste zeigt **In GraXpert geöffnet, warte auf das Ergebnis …** mit **Ergebnis laden …** und **Abbrechen**.
3. Arbeite in GraXpert und speichere das Ergebnis **in denselben Ordner**. GraXpert nennt es meist wie die übergebene Datei
   mit angehängtem `_GraXpert`. Jede neue Bilddatei im Ordner zählt.
4. Ist die Datei vollständig, fragt Siderea Stack **Ergebnis aus GraXpert öffnen?**. **Ergebnis öffnen** öffnet es als neues Bild in
   einem eigenen Fenster; das gesendete Bild bleibt mit seiner History, wie es ist. Auf Windows heißt die Frage **Ergebnis aus
   GraXpert übernehmen?**, und **Ergebnis übernehmen** legt einen neuen History-Schritt **GraXpert** an. **Jetzt nicht**
   beendet das Warten; **Ergebnis laden …** geht weiterhin. Lehnt Siderea Stack das Ergebnis ab (andere Größe oder Kanalzahl),
   endet das Warten ebenfalls: Speichere ein korrigiertes Ergebnis und hol es mit **Ergebnis laden …**.

Speichert GraXpert woanders oder unter anderem Namen, nimm **Bild → GraXpert-Ergebnis laden …** (oder **Ergebnis laden …** in der
Statusleiste): Der Dateidialog öffnet im Austauschordner und liest FITS, XISF und TIFF (auf Windows FITS und XISF).

## Was erhalten bleibt

- Das Ergebnis muss **dieselbe Größe und Zahl an Farbkanälen** haben wie das gesendete Bild. Sonst öffnet Siderea Stack es nicht und sagt,
  warum.
- Header und Weltkoordinaten (WCS) des gesendeten Bildes bleiben erhalten; nur die Pixel kommen aus dem Ergebnis. Die Geometrie
  ändert sich nicht, die Koordinaten bleiben gültig.
- Das neue Bild hat die Ergebnisdatei im Austauschordner hinter sich: Ein Schnappschuss landet daneben.
- Der Schritt **GraXpert** (Windows und ältere Bearbeitungsprojekte) ist kein Modul mit Werten. Ein Bearbeitungsprojekt kann ihn speichern, beim Öffnen hält es aber an diesem
  Schritt mit einer Meldung an: GraXpert lässt sich von Siderea Stack aus nicht noch einmal ausführen.

## Einstellungen

Unter **Einstellungen → Werkzeuge** wählst du die GraXpert-App (standardmäßig sucht Siderea Stack in `/Applications` und
`~/Applications`, auf Windows nach `GraXpert*.exe` in `Program Files` und `%LOCALAPPDATA%\Programs`) und den Austauschordner (standardmäßig `cache/graxpert` im Projekt, ohne Projekt ein temporärer Ordner).
Siehe [Einstellungen](/de/guide/settings#werkzeuge).

Wird GraXpert nicht gefunden, sagt Siderea Stack das und bietet **GraXpert auswählen …** und einen Link zur Download-Seite an.
