# Siderea Viewer auf iPhone und iPad {#siderea-auf-iphone-und-ipad}

Siderea Viewer für iPhone und iPad **zeigt** deine fertigen Ergebnisse, zum Beispiel am Teleskop oder auf dem
Sofa. Sie stackt nicht und bearbeitet nichts; die Projekte bleiben auf dem Mac.

## Einrichten

1. Melde dich auf dem Mac und auf dem iPhone oder iPad mit demselben Apple-Account an, **iCloud Drive** ist
   eingeschaltet.
2. Öffne auf dem Mac **Siderea Stack → Einstellungen…** und prüfe, dass **Ergebnisse in iCloud Drive spiegeln**
   eingeschaltet ist (standardmäßig der Fall).
3. Stacke ein Projekt. Sobald der Stack fertig ist, kopiert Siderea Stack ihn auf dem Mac nach **iCloud Drive →
   Siderea**.
4. Öffne die App auf dem iPhone oder iPad. Das Projekt erscheint in der Liste, sobald iCloud es synchronisiert hat.

## Was gespiegelt wird

Für jeden fertigen Stack eines Projekts, im Ordner **iCloud Drive/Siderea/\<Projekt\>/** (ein Projektname mit Zeichen, die ein Ordnername nicht enthalten kann, etwa `/`, bekommt einen kurzen Code dahinter, damit zwei Projekte nie einen Ordner teilen):

| Datei | Inhalt |
|-------|--------|
| `<Name>.fits` | Das Ergebnis selbst, 32-Bit-Float. Die App lädt es erst, wenn du das Bild öffnest. |
| `<Name>.jpg` | Eine Vorschau mit 2048 Pixeln an der langen Kante, so gestretcht wie am Mac (das Export-Preset **Teilen**). Die Ergebnisliste und im breiten Layout die Leiste über dem Bild nutzen sie. |
| `<Name>.report.html` | Der Frame-Report des Stacks. |
| `project.json` | Name, Objekt, Datum, Gesamtbelichtung und die Liste der Ergebnisse, je mit Frames, Belichtung und Sessions. |
| `field.jpg` | Der Referenz-Frame mit den eingezeichneten Objekten des Himmels, siehe unten. |

Das Bild, das du in Siderea Stack geöffnet und aktiv hast, wird ebenfalls gespiegelt, als Eintrag **Aktuelles Bild** (oder mit dem
Namen des Bildes): wenige Sekunden nach jedem Bearbeitungsschritt, nach Widerrufen und Wiederholen und wenn du ein anderes
Bild aktiv machst, wird er durch ein JPEG des Bildes ersetzt, so wie das Fenster es zeigt. Die App prüft bei geöffneter
App alle paar Sekunden auf Änderungen, du siehst den aktuellen Stand auf iPhone oder iPad also ohne etwas zu tun; iCloud selbst
braucht einen Moment, um die Datei zu liefern, von wenigen Sekunden bis zu einer Minute. Es zählen nur die festen Schritte, nicht
die Live-Vorschau, während du einen Regler ziehst. Es ist eine Datei pro Projekt, `current.jpg`, und sie bleibt nach dem Schließen
des Bildes als letzter Stand liegen. Ein Projekt, das nicht als Ordner geöffnet ist (ein einzeln geöffnetes Bild), wird nicht gespiegelt.

**Feld.** Ist der Referenz-Frame des Stacks [im Schritt Analysieren gelöst](./analyze#was-im-bild-ist), bekommt das Projekt ganz oben in seinen Ergebnissen den Eintrag **Feld**: der Referenz-Frame, gestretcht wie die anderen Vorschauen, mit den Objekten des Himmels darin, wie in Analysieren (Deep-Sky-Objekte als Umriss oder Kreuz, benannte Sterne als Ringe, jeweils mit Beschriftung in der Sprache der App). Das Bild entsteht am Mac, iPhone oder iPad brauchen also keine Kataloge; es öffnet sich im Betrachter wie jedes andere Bild, mit Zoom, aber ohne Datei in voller Auflösung. Beim Spiegeln wird nie gelöst: Es zählt nur eine gespeicherte, noch gültige Lösung des Referenz-Frames. Hat der Referenz-Frame keine (nicht gelöst, nicht gefunden, oder die Datei oder das Bayer-Muster hat sich seither geändert), gibt es kein **Feld**, und ein früher gespiegeltes wird entfernt, die App zeigt also nie das Feld eines Frames, der nicht mehr der Referenz-Frame ist. Der Mac zeichnet es nach jedem Stack neu, nachdem ein anderer Referenz-Frame gewählt wurde und nachdem eine Lösung in Analysieren fertig ist, und gar nicht, wenn sich am Frame und seiner Lösung nichts geändert hat. Das **Feld** lässt sich am iPhone nicht löschen; es kommt und geht mit dem Referenz-Frame.

Bilder, die du aus Siderea Stack in den Ordner `export` des Projekts exportierst, werden ebenfalls gespiegelt, aber nur als
JPEG-Vorschau mit dem Namen `export-<Name>.jpg` (ein JPEG-Export wird unverändert kopiert): Ein bearbeitetes Bild kommt
also nach dem Export aufs iPhone, nicht schon beim Bearbeiten. Die App zeigt sie im Projekt wie einen Stack, ohne **Volle
Auflösung laden**. Andere Dateien im Export-Ordner, etwa Frame-Report-PDFs, werden nicht kopiert.

Frames, Kalibrier-Master und der Cache werden **nicht** kopiert. Löschst du ein Ergebnis in Siderea Stack, verschwinden
seine Dateien beim nächsten Abgleich aus dem Ordner. Dateien, die du selbst in den Ordner legst, bleiben unberührt.

Gespiegelt wird nach jedem Stack, nach jedem Export, nach dem Löschen eines Ergebnisses und wenn sich der Referenz-Frame oder seine Lösung ändert. Für alle Projekte schaltest du es in
**Siderea Stack → Einstellungen… → iPhone und iPad** ab, für ein einzelnes Projekt mit **Ergebnisse in iCloud Drive
spiegeln** im Stack-Schritt. Ein Projekt, das nie gespiegelt wurde, erscheint nicht in der App.

## Ein Bild ansehen

- **Projekte:** alle gespiegelten Projekte mit Vorschau, Objektname, Datum und Gesamtbelichtung.
- **Rotlicht:** Der Mond-Knopf über der Projektliste zeigt die App in Rot auf fast Schwarz für die Nacht am Teleskop; tippe ihn erneut an für das dunkle Aussehen. Das Bild behält seine Farben.
- **Projekt:** die Ergebnisse als Liste (im breiten Layout als Leiste über dem Bild), das **Feld** zuerst, falls vorhanden, jedes mit Datum, Frames, Belichtung und Anzahl der Sessions. Tippe eines an, um es zu öffnen.
- **Ergebnis löschen:** wische ein Ergebnis in der Liste nach links und tippe auf **Löschen** (auf dem iPad: Vorschau gedrückt halten). Das Ergebnis verschwindet auf all deinen Geräten aus dem iCloud-Ordner; der Mac behält es im Projekt und kopiert es nicht erneut. Lösche es zusätzlich in Siderea Stack, um es auch dort loszuwerden.
- **Bild:** zum Zoomen spreizen, zum Verschieben ziehen, Doppeltippen für 1:1. Die Vorschau erscheint sofort; die
  volle FITS-Datei lädt im Hintergrund, mit Fortschritt, solange iCloud sie herunterlädt.
- **Auto-Stretch:** wechselt zwischen Auto-Stretch (wie am Mac) und den linearen Daten.
- **Histogramm:** blendet das Histogramm ein oder aus.
- **Bildübersicht:** eine Zeile oben im Bild mit Datum, Frames, Belichtungszeit und Anzahl der Sessions des Stacks.
- **Info:** Datum, Frames, Gesamtbelichtung, die Sessions mit ihren Frames und Stunden, Filter, Gain, Temperatur und, wenn das Bild gesolvt wurde, Bildfeld und Pixelskala.
- **Frame-Bericht:** öffnet den Frame-Report des Stacks.
- **Teilen:** sendet das Vorschau-JPEG.
- **Volle Auflösung laden:** lädt die volle FITS-Datei und zeigt sie anstelle der Vorschau. Beim Hineinzoomen zeigt die App den Ausschnitt, den du ansiehst, in voller Auflösung.

## Layouts

Die App richtet sich nach der Fensterbreite, die iOS meldet. Bei schmalem Fenster geht sie von der Liste ins Projekt
und von dort ins Bild. Bei breitem Fenster stehen die Projekte neben dem Inhalt. Meist heißt das: iPhone schmal, iPad
breit. Ein großes iPhone (Plus, Pro Max) im Querformat zeigt aber das breite Layout, und ein iPad in Split View oder
Slide Over das schmale. Das **iPhone Duo** zugeklappt verhält sich wie ein iPhone, aufgeklappt wie ein iPad, mit der
Info neben dem Bild. Beim Auf- und Zuklappen bleiben Bild, Zoom und Bildausschnitt erhalten.

::: warning Bekannte Einschränkung
Die App wählt ihr Layout nach der Fensterbreite, die iOS meldet, und erkennt das Scharnier eines faltbaren Geräts nicht. Inhalte werden nicht von der Falz weggerückt, ein Teil des Bildes oder eines Bedienelements kann also auf dem Scharnier liegen. Das breite Layout auf dem aufgeklappten Duo setzt voraus, dass iOS dort die breite Größenklasse meldet; am Gerät ist das noch nicht geprüft.
:::
