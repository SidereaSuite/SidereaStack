# Luminanz kombinieren

**Schritt:** Feinschliff

Führt zwei offene Bilder zu einem zusammen. Ein Stack mit mehreren Filtern, zum Beispiel CL und DB, liefert pro
Filter ein eigenes Ergebnisfenster, alle auf dieselbe Referenz ausgerichtet, sie liegen also deckungsgleich
übereinander. Dieses Modul nimmt das aktive Bild und ein zweites offenes Bild und kombiniert sie: entweder die
Helligkeit des zweiten Bildes mit der Farbe des aktiven (**Luminanz + Farbe**) oder eine einfache Überblendung
beider (**Mischen**). Das Ergebnis ist ein neuer Schritt im Verlauf des aktiven Bildes; das zweite Bild bleibt
unverändert, und das Exportieren der einzelnen Filterergebnisse funktioniert wie bisher.

Das Modul wird nur angeboten, solange mehr als ein Bild offen ist. Beide Bilder müssen gleich groß sein und gleich
viele Kanäle haben, sonst lehnt das Modul mit einer Meldung ab; es skaliert nichts.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Zweites Bild | offene Bilder | das erste andere offene Bild | Das Bild, mit dem das aktive kombiniert wird. Das aktive Bild selbst wird nicht angeboten. |
| Methode | Luminanz + Farbe, Mischen | Luminanz + Farbe | **Luminanz + Farbe**: Das zweite Bild liefert die Helligkeit, das aktive Bild behält seine Farbe. **Mischen**: eine Überblendung der beiden Bilder. |
| Stärke | 0…1 | 1 | Wie viel vom zweiten Bild ins Ergebnis eingeht. 0 ändert nichts. Bei **Luminanz + Farbe** übernimmt 1 die Helligkeit vollständig vom zweiten Bild; bei **Mischen** ist 1 allein das zweite Bild und 0,5 eine gleichmäßige Mischung. |

## Wann es passt

Nutze es im Schritt Feinschliff, nachdem beide Bilder gleich gestreckt wurden: Die Luminanz wird aus den Werten so
genommen, wie sie sind. Ein gestrecktes Farbbild und ein gestrecktes Luminanzbild passen also zusammen, ein
lineares und ein gestrecktes nicht. Ein typischer Fall ist eine One-Shot-Color-Kamera mit Dualband-Filter (DB) für
die Farbe und einem Klar- oder Luminanzfilter (CL) für den feinen Detailreichtum: Beide stacken, beide strecken,
dann das DB-Ergebnis öffnen, das CL-Ergebnis als **Zweites Bild** wählen und **Luminanz + Farbe** anwenden.
[Sättigung](./saturation), [Rauschreduzierung](./noise-reduction) und Schärfen kommen danach, am kombinierten Bild.

Verringere **Stärke**, wenn das kombinierte Bild verwaschen oder im Nebel zu hell wirkt: Die Helligkeit wandert dann
nur ein Stück in Richtung des zweiten Bildes.

## So funktioniert es

**Luminanz + Farbe.** Die Helligkeit eines Pixels ist die Rec.-709-Luminanz seiner drei Kanäle:

```
L = 0,2126 R + 0,7152 G + 0,0722 B
```

Mit *L_c* des aktiven und *L_s* des zweiten Bildes ist die Zielhelligkeit

```
L_t = L_c + Stärke × (L_s − L_c)
```

und die drei Kanäle des Pixels werden mit einem gemeinsamen Faktor *L_t* / *L_c* multipliziert. Die Luminanz des
Pixels wird zu *L_t*, während die Verhältnisse zwischen Rot, Grün und Blau, und damit die Farbe, bleiben, wie sie
waren. Wo das aktive Bild praktisch schwarz ist (*L_c* höchstens 0,0001), gibt es keine Farbe zu erhalten; der
Pixel wird stattdessen zum Grau *L_t*.

**Mischen.** Jeder Wert wird für sich überblendet:

```
Ergebnis = (1 − Stärke) × aktiv + Stärke × zweites
```

Mischen funktioniert auch bei Bildern mit einem Kanal, solange beide gleich viele Kanäle haben.

Das Ergebnis wird nicht begrenzt; Anzeige und Export begrenzen es. Ein Pixel ohne Wert in einem seiner Kanäle, in
einem der beiden Bilder, bleibt wie im aktiven Bild. Die Dateiinformationen (Belichtungszeit, Filter und so weiter)
des aktiven Bildes bleiben erhalten.

## Bearbeitungsprojekte und Sitzungen

Ein Bearbeitungsprojekt speichert das zweite Bild über Name und Datei, nicht über seine Pixel. Beim Öffnen sucht
Siderea Stack zuerst ein offenes Bild mit dieser Datei, dann mit diesem Namen. Ist es nicht offen, werden die Schritte
davor angewendet, der Ablauf bricht mit einer Meldung ab, die das fehlende Bild nennt, und du kannst das Bild und
das Projekt erneut öffnen. Passt mehr als ein offenes Bild (zwei Fenster mit derselben Datei oder mehrere Bilder mit
demselben Namen), rät Siderea Stack nicht: Der Ablauf bricht mit einer Meldung ab, die das Bild als nicht eindeutig
nennt, und du schließt die anderen und öffnest das Projekt erneut. Öffnest du eine gespeicherte Sitzung, stellt
Siderea Stack das Bild, mit dem ein Fenster kombiniert, vor diesem Fenster wieder her, egal in welcher Reihenfolge die
Fenster gespeichert wurden.

## Quellen

- International Telecommunication Union, *Recommendation ITU-R BT.709* (die Luminanz-Gewichte).

## Fehler

- **Wähle das geöffnete Bild, mit dem dieses kombiniert werden soll.** Es ist kein zweites Bild gewählt, oder das
  gewählte wurde geschlossen.
- **Die Bilder haben unterschiedliche Größen.** Beide Bilder müssen in Breite und Höhe gleich viele Pixel haben,
  zum Beispiel weil sie aus demselben Stack stammen.
- **Ein Bild ist ein Farbbild, das andere nicht.** Beide brauchen dieselbe Anzahl Kanäle.
- **Luminanz + Farbe braucht zwei Farbbilder.** Nutze **Mischen** für Bilder mit einem Kanal oder wende bei einem
  Mosaik zuerst [Debayer](./debayer) an.
