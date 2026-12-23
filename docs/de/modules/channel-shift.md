# Kanalverschiebung

**Schritt:** Linear

Richtet den roten, grünen und blauen Kanal aufeinander aus. Atmosphärische Dispersion und die Linsen von Refraktor oder
Objektiv brechen die Farben unterschiedlich stark, deshalb liegen die drei Kanäle eines Sterns nicht genau übereinander:
Der Stern bekommt auf der einen Seite einen roten, auf der anderen einen blauen Saum. Das Modul verschiebt ganze Kanäle um
Bruchteile eines Pixels, bis die Sterne wieder zusammenpassen.

Es verschiebt nur (nach links, rechts, oben, unten). Es skaliert oder dreht keinen Kanal, behebt also Dispersion und einen
gleichbleibenden Versatz, nicht jede Art von chromatischer Aberration.

Das Modul braucht ein Farbbild. Ein Mono-Bild oder ein Bayer-Mosaik ohne Debayering wird abgelehnt.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Modus | Automatisch, Manuell | Automatisch | **Automatisch** misst die Verschiebungen an den Sternen deines Bildes. **Manuell** nimmt die Verschiebungen, die du eingibst. |
| Referenzkanal | Rot, Grün, Blau | Grün | Nur im Modus Automatisch. Dieser Kanal bleibt, wo er ist; die beiden anderen werden auf ihn geschoben. Grün ist die übliche Wahl: Eine Farbkamera hat doppelt so viele grüne Pixel, der Kanal ist also der schärfste. |
| Rot-X-Verschiebung, Rot-Y-Verschiebung, Grün …, Blau … | −10 … 10 px | 0 | Nur im Modus Manuell. Wie weit der Kanal nach rechts (X) und nach unten (Y) wandert, in Pixeln. Negative Werte schieben nach links und oben. |

## Kanalvorschau

Unter den Parametern zeigt das Feld die drei Kanäle einzeln: einen kleinen Ausschnitt um den hellsten Stern des sichtbaren Bildteils,
als je ein Graubild pro Kanal (**Rot**, **Grün**, **Blau**). Die Reihe **Aktuell** zeigt das Bild, wie es jetzt ist, die Reihe
**Vorschau** mit deinen Einstellungen. Alle sechs Bilder nutzen dieselbe Anzeigekurve, ein Bildpixel ist ein Block, sodass du siehst, ob
die drei Kanäle des Sterns übereinanderliegen. Die Ausschnitte folgen dem Bild beim Scrollen und Zoomen und brauchen die eingeschaltete
Live-Vorschau.
Änderst du eine Einstellung, bleiben die alten Bilder abgedunkelt stehen, bis die neuen fertig sind. Ein Mono-Bild oder ein Bayer-Mosaik, das noch nicht debayert ist,
hat keine Kanäle zum Zeigen; das Feld sagt es, statt zu warten. Dasselbe gilt, wenn das Modul nicht laufen kann, zum Beispiel im Modus **Automatisch** bei
zu wenigen Sternen zum Messen: das Feld sagt dann, dass sich die Kanäle nicht zeigen lassen, und verweist auf die Meldung darüber, die den Grund nennt.

Unter den Bildern schneidet das **Sternprofil** denselben Stern waagerecht und senkrecht an, als je eine Kurve pro Kanal (Rot, Grün,
Blau), wieder als **Aktuell** und **Vorschau**. Jede Kurve ist durch ihren eigenen Gipfel geteilt, weil der Blaukanal viel schwächer ist
als der grüne, verglichen werden also nur die Lagen der Gipfel. Eine Verschiebung zwischen den Kanälen zeigt sich als Gipfel, die
nebeneinanderliegen; passen die Kanäle, stehen die drei Gipfel übereinander. Unter jedem Paar nennt **Abstand zu Grün**, wie weit der
rote und der blaue Stern vom grünen entfernt liegen, waagerecht und senkrecht, in Pixeln. Eine Verschiebung um einen Bruchteil eines
Pixels, die die Graubilder kaum zeigen, sieht man hier leicht.

## Wann du es nutzt

Nutze es am linearen Bild, früh: nach [Debayer](./debayer) und vor [Gradienten entfernen](./gradient-removal),
[Hintergrund neutralisieren](./background-neutralization) und [Farbkalibrierung](./color-calibration), denn die arbeiten auf
jedem Kanal einzeln. Zoome in einen hellen Stern: ein roter und ein blauer Rand auf gegenüberliegenden Seiten ist, was dieses
Modul entfernt.

Lass den Modus zuerst auf **Automatisch**. Nach dem Anwenden zeigt der Verlauf, was gemessen wurde, zum Beispiel
`Automatisch: R +0.42 / −0.10 px, B −0.31 / +0.05 px`: Der rote Kanal wanderte 0,42 px nach rechts und 0,10 px nach oben.
Schlägt die automatische Messung fehl (siehe unten), wechsle zu **Manuell** und verschiebe die Werte, bis die Säume weg sind.

## So funktioniert es

Im Modus **Automatisch** findet das Modul die Sterne jedes Kanals und ordnet jedem Stern den nächsten Stern des
Referenzkanals zu, höchstens 10 px entfernt. Die Abstände der Paare sind im ganzen Bild fast gleich; das Modul nimmt ihren
Median, wirft die Paare weg, die um mehr als 1,5 px davon abweichen (falsche Partner), und mittelt den Rest. Pro Kanal müssen
mindestens 8 Paare übereinstimmen.

Jeder Kanal wird dann mit Lanczos-Resampling (6 × 6 Pixel) um diesen Abstand verschoben, das ist scharf und erhält das
Sternprofil. Ein Kanal, der sich nicht bewegt, wird bitgleich kopiert, der Referenzkanal bleibt also unberührt. Am Rand wird
das Randpixel wiederholt, es entsteht also kein schwarzer oder leerer Rand.

Das Ergebnis eines Bildausschnitts in der Live-Vorschau nutzt die Messung am ganzen Bild, du siehst also, was Anwenden
liefert. Eine Schrittmaske funktioniert wie bei jedem Modul.

## Fehler

- **Die Kanalverschiebung braucht ein Farbbild.** Das Bild hat einen Kanal. Ist es ein Mosaik einer One-Shot-Color-Kamera, wende zuerst Debayer an.
- **In allen drei Kanälen wurden zu wenige Sterne gefunden, um die Verschiebung zu messen.** Das Bild enthält zu wenige Sterne, sie sind zu schwach, oder die
  Kanäle liegen mehr als 10 px auseinander. Wähle **Manuell** und gib die Verschiebungen selbst ein.
