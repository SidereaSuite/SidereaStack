# Siderea Viewer auf iPhone und iPad {#siderea-auf-iphone-und-ipad}

Siderea Viewer für iPhone und iPad **zeigt** deine fertigen Ergebnisse, zum Beispiel am Teleskop oder auf dem
Sofa. Sie stackt nicht und bearbeitet nichts; die Projekte bleiben auf dem Mac.

::: warning Nur Mac
Siderea Viewer bekommt seine Projekte über iCloud Drive von deinem Mac. Siderea Stack unter Windows und Linux hat keine Übergabe an den Viewer: Dort gibt es weder den Befehl **An Siderea Viewer senden** noch die Einstellung **Ergebnisse in iCloud Drive spiegeln**.
:::

## Einrichten

1. Melde dich auf dem Mac und auf dem iPhone oder iPad mit demselben Apple-Account an, **iCloud Drive** ist
   eingeschaltet.
2. Öffne auf dem Mac **Siderea Stack → Einstellungen…** und prüfe, dass **Ergebnisse in iCloud Drive spiegeln**
   eingeschaltet ist (standardmäßig der Fall). Die Einstellung erscheint nur, solange iCloud Drive auf dem Mac eingerichtet ist.
3. Stacke ein Projekt. Sobald der Stack fertig ist, kopiert Siderea Stack ihn auf dem Mac nach **iCloud Drive →
   Siderea**.
4. Öffne die App auf dem iPhone oder iPad. Das Projekt erscheint in der Liste, sobald iCloud es synchronisiert hat.

## Was gespiegelt wird

Für jeden fertigen Stack eines Projekts, im Ordner **iCloud Drive/Siderea/\<Projekt\>/** (ein Projektname mit Zeichen, die ein Ordnername nicht enthalten kann, etwa `/`, bekommt einen kurzen Code dahinter, damit zwei Projekte nie einen Ordner teilen):

| Datei | Inhalt |
|-------|--------|
| `<Name>.fits` | Das Ergebnis selbst, 32-Bit-Float. Die App lädt es erst, wenn du das Bild öffnest. |
| `<Name>.jpg` | Eine Vorschau mit 2048 Pixeln an der langen Kante, so gestretcht wie am Mac (das Export-Preset **Teilen**). Die Ergebnisliste und im breiten Layout die Leiste über dem Bild nutzen sie. |
| `project.json` | Name, Objekt, Datum, Gesamtbelichtung und die Liste der Ergebnisse, je mit Frames, Belichtung und Sessions. |

Bilder, die du aus Siderea Stack in den Ordner `export` des Projekts exportierst, werden ebenfalls gespiegelt, aber nur als
JPEG-Vorschau mit dem Namen `export-<Name>.jpg` (ein JPEG-Export wird unverändert kopiert): Ein bearbeitetes Bild kommt
also aufs iPhone, nachdem du es exportiert hast und der nächste Stack-Lauf fertig ist. Die App zeigt sie im Projekt wie einen Stack, ohne **Volle
Auflösung laden**. Andere Dateien im Export-Ordner, etwa Frame-Report-PDFs, werden nicht kopiert.

Frames, Kalibrier-Master und der Cache werden **nicht** kopiert. Löschst du ein Ergebnis in Siderea Stack, verschwinden
seine Dateien beim nächsten Abgleich aus dem Ordner. Dateien, die du selbst in den Ordner legst, bleiben unberührt.

Gespiegelt wird, wenn ein Stack-Lauf zu Ende ist, auch ein Lauf aus der Stack-Warteschlange. Für alle Projekte schaltest du es in
**Siderea Stack → Einstellungen… → Stacking** ab, für ein einzelnes Projekt mit **Ergebnisse in iCloud Drive
spiegeln** im Stack-Schritt. Ein Projekt, das nie gespiegelt wurde, erscheint nicht in der App.

## Das offene Bild senden

Um ein Bild anzusehen, an dem du gerade arbeitest, wähle **Datei → An Siderea Viewer senden** (der Befehl ist abgeblendet, solange kein Bild offen oder iCloud Drive nicht eingerichtet ist). Siderea Stack sendet das Bild des aktiven Bildfensters, wie es auf dem Bildschirm aussieht, als JPEG mit 2048 Pixeln an der langen Kante in das Projekt, das du geöffnet hast (ohne Projekt in ein Projekt namens **Siderea**). Es erscheint in der Liste des Projekts als Eintrag mit dem Namen des Bildes, und erneutes Senden ersetzt ihn. Kopiert wird nur, was du sendest: Der Viewer folgt deinen Bearbeitungsschritten nicht von selbst.

## Ein Bild ansehen

- **Projekte:** alle gespiegelten Projekte mit Vorschau, Objektname, Datum und Gesamtbelichtung.
- **Rotlicht:** Der Mond-Knopf über der Projektliste zeigt die App in Rot auf fast Schwarz für die Nacht am Teleskop; tippe ihn erneut an für das dunkle Aussehen. Das Bild behält seine Farben.
- **Projekt:** die Ergebnisse als Liste (im breiten Layout als Leiste über dem Bild), jedes mit Datum, Frames, Belichtung und Anzahl der Sessions. Tippe eines an, um es zu öffnen.
- **Ergebnis löschen:** wische ein Ergebnis in der Liste nach links und tippe auf **Löschen** (auf dem iPad: Vorschau gedrückt halten). Das Ergebnis verschwindet auf all deinen Geräten aus dem iCloud-Ordner; der Mac behält es im Projekt und kopiert es nicht erneut. Lösche es zusätzlich in Siderea Stack, um es auch dort loszuwerden.
- **Bild:** zum Zoomen spreizen, zum Verschieben ziehen, Doppeltippen für 1:1. Die Vorschau erscheint sofort; die
  volle FITS-Datei lädt im Hintergrund, mit Fortschritt, solange iCloud sie herunterlädt.
- **Auto-Stretch:** wechselt zwischen Auto-Stretch (wie am Mac) und den linearen Daten.
- **Histogramm:** blendet das Histogramm ein oder aus.
- **Bildübersicht:** eine Zeile oben im Bild mit Datum, Frames, Belichtungszeit und Anzahl der Sessions des Stacks.
- **Info:** Datum, Frames, Gesamtbelichtung, die Sessions mit ihren Frames und Stunden, Filter, Gain, Temperatur und, wenn das Bild gesolvt wurde, Bildfeld und Pixelskala.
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
