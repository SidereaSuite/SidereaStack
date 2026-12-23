# Erste Schritte

Siderea Stack führt ein Bild des Nachthimmels durch Bearbeitungsschritte, einen nach dem anderen. Jeder Schritt
bleibt im Verlauf, du kannst also jederzeit zurück.

![Das Siderea-Stack-Fenster mit der Schrittleiste oben, dem Schritt Stretch mit dem Werkzeugbereich und den Einstellungen eines Moduls links und dem Bild in einem eigenen Fenster](/images/window.jpg)

## Installieren

Siderea Stack ist eine App für macOS, Windows und Linux. Den Installer für dein System bekommst du auf der Download-Seite.

- **macOS:** Öffne das Disk-Image und ziehe **Siderea Stack** in deinen Ordner **Programme**. Öffnet macOS die App beim ersten Start nicht, weil sie nicht notarisiert ist, klicke sie mit der rechten Maustaste an, wähle **Öffnen** und bestätige.
- **Windows:** Starte den Installer. Er installiert die WebView2-Laufzeit von Microsoft mit, falls dein PC sie noch nicht hat. Warnt Windows SmartScreen vor einem nicht signierten Build, wähle **Weitere Informationen** und dann **Trotzdem ausführen**.
- **Linux:** Installiere das Paket `.deb` oder `.rpm` mit deiner Paketverwaltung, oder nimm das AppImage: Mach die Datei ausführbar und starte sie. Die App braucht WebKitGTK 4.1 auf deinem System.

## Dein erstes Bild

1. Öffne ein Bild: Klicke im Startdialog auf **Bild öffnen…**, wähle **Datei ▸ Bild öffnen…** (<kbd>⌘</kbd><kbd>O</kbd> / <kbd>Strg</kbd><kbd>O</kbd>) oder ziehe eine FITS- oder XISF-Datei aus dem Finder (Windows: Explorer, Linux: dein Dateimanager) auf das Fenster. Das Bild öffnet sich in einem Bildfenster auf der dunklen Fläche in der Mitte.
2. Wähle oben in der Schrittleiste einen Schritt, zum Beispiel **5 Stretch** (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>5</kbd> / <kbd>Strg</kbd><kbd>Alt</kbd><kbd>5</kbd>). Der Werkzeugbereich links zeigt jetzt die Module dieses Schritts als Kacheln.
3. Klicke im Werkzeugbereich ein Modul an. Seine Einstellungen erscheinen darunter, in derselben Spalte. Bewegst du einen Regler, zeigt das Bild das Ergebnis sofort als Live-Vorschau; **Vorher** und **Nachher** über den Einstellungen schalten zwischen dem Bild, wie es ist, und der Vorschau um. Mit **Anwenden** (<kbd>⌘</kbd><kbd>↩</kbd> / <kbd>Strg</kbd><kbd>Eingabe</kbd>) behältst du das Ergebnis, mit **Zurücksetzen** fängst du von vorn an. Der Info-Knopf in der Kopfzeile der Einstellungen öffnet die Hilfeseite des Moduls.
4. Jeder angewendete Schritt ist ein Eintrag in der Verlaufsleiste unter dem Bild. Klicke einen Eintrag an, um zu diesem Stand zurückzugehen, oder nimm **Widerrufen** und **Wiederholen** links in der Leiste (<kbd>⌘</kbd><kbd>Z</kbd> / <kbd>Strg</kbd><kbd>Z</kbd>).
5. Öffne den Schritt **7 Exportieren**, wähle eine Voreinstellung wie **Teilen** oder **Archiv** oder stelle Format, Größe und Stretch selbst ein, prüfe die Vorschau und klicke auf **Exportieren…**. Das Ergebnis ist eine JPEG-Datei, ein 16-Bit-PNG oder -TIFF oder ein 32-Bit-Float-TIFF, -FITS oder -XISF.

## Dein erster Stack

1. Klicke im Startdialog auf **Neues Projekt…**, wähle Namen und Ort für den Projektordner und öffne in der Schrittleiste den Schritt **1 Frames** (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>1</kbd> / <kbd>Strg</kbd><kbd>Alt</kbd><kbd>1</kbd>). Klicke auf **Frames hinzufügen…** oder **Ordner hinzufügen…**, oder ziehe die Ordner mit deinen Lights, Darks, Flats und Bias aus dem Finder (Windows: Explorer, Linux: dein Dateimanager) auf das Fenster.
2. Die Seitenleiste listet die Sessions und die Gruppen. Prüfe in der Tabelle, ob jedes Frame in der richtigen Gruppe und Session liegt, und klicke dann auf **Weiter: Analysieren**.
3. Siderea Stack vermisst die Lights und markiert die mit Wolken, verzogenen Sternen oder hellem Himmel samt Grund. Klicke ein Frame an, um es in der Vorschau zu sehen, und bewege dich mit <kbd>↑</kbd> und <kbd>↓</kbd> durch die Tabelle. Klicke ein Frame mit der rechten Maustaste an und wähle **Aus dem Stack nehmen**, um es auszuschließen, oder klicke auf **Alle Markierten ausschließen**. Mit einem Doppelklick oder mit <kbd>Eingabe</kbd> öffnest du ein Frame als Bild, um genauer hinzusehen.
4. Klicke auf **Weiter: Stacken**, sieh dir Prüfungen und Master an und klicke auf **Stacking starten**. Das Ergebnis wird im Projekt gespeichert und öffnet sich als Bild; klicke auf **Weiter: Linear** und mach mit Schritt 4 weiter.

Die Einzelheiten stehen unter [Der Schritt Frames](/de/guide/window#der-schritt-frames), [Frames analysieren](/de/guide/analyze) und [Stacking](/de/guide/stacking).

Siderea Stack lässt sich mit der Tastatur bedienen; [Barrierefreiheit](/de/guide/accessibility) listet alle Tastenkürzel für jedes System und die heutigen Grenzen auf. Jeder Schritt und jedes Modul hat einen Info-Knopf, der seine Seite dieser Dokumentation im Hilfefenster öffnet, auch offline.

::: tip Warum ist mein Bild so dunkel?
Astrobilder sind linear: Fast das ganze Signal liegt in den dunkelsten paar Prozent des Wertebereichs.
Siderea Stack streckt die Vorschau nur für die Anzeige. Die Pixeldaten bleiben linear, bis du sie selbst
streckst, zum Beispiel mit dem Modul [Histogram Stretch](/de/modules/histogram-stretch).
:::
