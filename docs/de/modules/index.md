# Module

Ein Modul ist eine Bearbeitungsfunktion. Jedes Modul nimmt das aktuelle Bild, wendet seine Parameter an
und liefert ein neues Bild, das zum nächsten Schritt im Verlauf wird.

| Schritt | Modul | Was es tut |
|---------|-------|------------|
| Linear | [Debayer](./debayer) | Macht aus dem Rohmosaik einer One-Shot-Color-Kamera ein Farbbild. |
| Linear | [Zuschneiden](./crop) | Schneidet Ränder ab oder entfernt Bildränder ohne Daten. |
| Linear | [Drehen und Spiegeln](./rotate) | Dreht das Bild um 90° oder 180° oder spiegelt es, ohne Qualitätsverlust. |
| Linear | [Binning und Skalieren](./resample) | Verkleinert das Bild durch Mitteln von Pixelblöcken oder skaliert es um einen Faktor. |
| Linear | [Kanalverschiebung](./channel-shift) | Richtet den roten, grünen und blauen Kanal aufeinander aus und entfernt Farbsäume an Sternen. |
| Linear | [Gradienten entfernen](./gradient-removal) | Entfernt einen weichen Hintergrundverlauf wie Lichtverschmutzung oder Vignettierung. |
| Linear | [Hintergrund neutralisieren](./background-neutralization) | Macht einen getönten Himmelshintergrund neutral grau, indem der Hintergrundpegel der Farbkanäle angeglichen wird. |
| Linear | [Farbkalibrierung](./color-calibration) | Weißabgleich an den Sternen: skaliert die Farbkanäle so, dass der durchschnittliche Stern neutral wird. |
| Linear | [Dekonvolution](./deconvolution) | Stellt die Schärfe wieder her, die Atmosphäre und Optik den Sternen genommen haben, mit einer an deinem eigenen Bild gemessenen Unschärfe. |
| Strecken | [Histogram Stretch](./histogram-stretch) | Hellt die schwachen Bereiche eines linearen Bildes auf. |
| Strecken | [Arcsinh Stretch](./arcsinh-stretch) | Hellt schwache Bereiche auf und erhält die Sternfarben. |
| Strecken | [Kurven](./curves) | Eine frei formbare Tonwertkurve, die als sanfte S-Kurve beginnt und dem Objekt Kontrast gibt, ohne den Himmel absacken zu lassen. |
| Strecken | [Invertieren](./invert) | Macht Helles dunkel und Dunkles hell. |
| Feinschliff | [Luminanz kombinieren](./luminance-combine) | Führt zwei offene Bilder gleicher Größe zusammen: die Helligkeit des einen mit der Farbe des anderen, oder eine einfache Überblendung. |
| Feinschliff | [Sättigung](./saturation) | Macht die Farben stärker oder schwächer und behält die Helligkeit, auf Wunsch mit Schonung des dunklen Hintergrunds. |
| Feinschliff | [Grünstich entfernen](./green-removal) | Entfernt einen Grünstich, indem Grün auf eine aus Rot und Blau gebildete neutrale Referenz begrenzt wird. |
| Feinschliff | [Rauschreduzierung](./noise-reduction) | Glättet Rauschen und lässt Sterne und Kanten scharf. |
| Feinschliff | [Unscharf maskieren](./unsharp-mask) | Schärft feine Details, indem der Unterschied zu einer weichgezeichneten Kopie wieder hinzugefügt wird. |
| Feinschliff | [Sterne verkleinern](./star-reduction) | Verkleinert Sterne, indem sie innerhalb einer weichen Sternmaske geschrumpft werden. |
| Feinschliff | [Sterne entfernen](./remove-stars) | Trennt die Sterne vom Rest: Das Bild wird sternlos, die Sterne öffnen sich als zweites Bild. |
| Feinschliff | [Sterne einsetzen](./star-recombine) | Setzt die Sterne wieder in das sternlose Bild ein, nachdem beide bearbeitet wurden. |
