# Grünstich entfernen

**Schritt:** Feinschliff

Entfernt einen Grünstich. Bilder von Farbkameras (One-Shot-Color), besonders nach dem Debayern, zeigen oft einen
grünen Schleier im Rauschen und im schwachen Hintergrund: Eine Farbkamera hat doppelt so viele grüne wie rote
oder blaue Pixel, und Airglow fügt noch Grün hinzu. Echte astronomische Objekte sind fast nie grün, deshalb ist
Grün, das stärker ist als eine aus Rot und Blau gebildete neutrale Referenz, Rauschen oder Farbstich. Das Modul
zieht solche Grünwerte auf diese Referenz herunter und lässt alles andere unberührt.

Das Modul braucht ein Farbbild. Ein Mono-Bild oder ein Bayer-Mosaik, das noch nicht debayert wurde, wird
abgelehnt.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Methode | Mittelwert neutral, Maximum neutral | Mittelwert neutral | Die Referenz, auf die Grün begrenzt wird. **Mittelwert neutral** nimmt den Mittelwert aus Rot und Blau. **Maximum neutral** nimmt den größeren der beiden Werte und entfernt weniger. |
| Stärke | 0…1 | 1 | Wie viel von der Korrektur angewendet wird. 1 begrenzt Grün vollständig, 0,5 geht die halbe Strecke, 0 ändert nichts. |

## Wann es passt

Nutze es bei Bildern von Farbkameras nach [Debayer](./debayer) und nach [Farbkalibrierung](./color-calibration).
Einen Grünstich im Hintergrund, der überall gleich ist, behandelst du besser zuerst mit
[Hintergrund neutralisieren](./background-neutralization); dieses Modul ist für das Grün, das übrig bleibt,
meist im Rauschen und in den schwachen Bereichen.

Beginne mit **Mittelwert neutral** bei voller Stärke. Wirkt das Ergebnis zu magentafarben, oder verliert ein
Objekt, das wirklich grün ist (zum Beispiel ein Sauerstoffnebel), seine Farbe, wechsle auf **Maximum neutral**
oder senke die **Stärke**.

## So funktioniert es

Für jeden Pixel mit Rot *R*, Grün *G* und Blau *B* berechnet das Modul zuerst eine Referenz *m*:

```
Mittelwert neutral:   m = (R + B) / 2
Maximum neutral:      m = max(R, B)
```

Ist *G* nicht größer als *m*, bleibt der Pixel genau so, wie er ist. Andernfalls wird Grün begrenzt und mit dem
Original im Verhältnis der Stärke *s* gemischt:

```
G' = min(G, m)
Ergebnis G = G × (1 − s) + G' × s
```

Rot und Blau ändern sich nie. Pixel, die neutral, magenta, rot oder blau sind und bei denen Grün schon unter der
Referenz liegt, bleiben Bit für Bit gleich, und bei Stärke 0 kommt das Bild unverändert zurück.

Da nur Grün abgesenkt wird, wird der Pixel etwas dunkler. Das Modul gleicht das nicht aus.

Ein Pixel ohne Wert in Rot oder Blau hat keine Referenz und bleibt, wie er ist. Ein Pixel ohne Wert in Grün
bleibt ohne Wert. Die Dateiinformationen (Belichtungszeit, Filter und so weiter) bleiben erhalten.

Dieses neutrale Begrenzen ist ein verbreitetes Verfahren der astronomischen Bildbearbeitung. Eine
Veröffentlichung, die es beschreibt, gibt es nicht; die Formeln oben sind das ganze Verfahren.

## Fehler

- **Grünstich entfernen braucht ein Farbbild.** Das Bild hat einen Kanal. Ist es ein Mosaik einer
  Farbkamera, wende zuerst [Debayer](./debayer) an.
