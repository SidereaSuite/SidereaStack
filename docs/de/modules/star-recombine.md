# Sterne einsetzen

**Schritt:** Feinschliff

Setzt ein Sternbild wieder in das Bild ein, an dem du arbeitest. Es ist die zweite Hälfte des Kreislaufs, der mit
[Sterne entfernen](./remove-stars) beginnt: Dieses Modul lässt das sternlose Bild in deinem Bild und öffnet die Sterne als
zweites Bildfenster. Bearbeite den Nebel im einen Fenster und die Sterne im anderen, und füge die Sterne dann mit Sterne
einsetzen am sternlosen Bild wieder hinzu.

## Parameter

| Parameter | Bereich | Standard | Wirkung |
|-----------|---------|----------|---------|
| Sternbild | die anderen offenen Bilder | keines | Das Bild mit den Sternen, meist das Sternfenster von Sterne entfernen („&lt;Name&gt; – Sterne“), bearbeitet oder nicht. |
| Mischart | Aufhellen / Addieren | Aufhellen | Wie die Sterne über das Bild gelegt werden. Siehe unten. |
| Stärke | 0…1 | 1 | Wie viel vom Effekt ins Ergebnis geht. 1 ist der volle Effekt, 0,5 setzt die Hälfte des Sternlichts ein, 0 ändert nichts. |

### Mischarten

Mit `a` als Wert des Bildes und `b` als Wert des Sternbildes am selben Pixel:

- **Aufhellen** (englisch *Screen*): `1 − (1 − a)(1 − b)`. Die Sterne heben einen dunklen Hintergrund voll an und einen
  hellen weniger, und bei Werten in 0…1 bleibt das Ergebnis in 0…1. Nimm es an **gestreckten** Bildern: Ein Sternbild, das für sich
  gestreckt wurde, brennt den Nebel dahinter nicht aus.
- **Addieren**: `a + b`. Das Licht der Sterne wird so addiert, wie es ist. Das ist genau die Umkehrung von Sterne entfernen,
  dessen Sternbild `Original − sternlos` ist: Am linearen Paar ergibt sternlos plus Sterne wieder das Original. Werte über
  1 werden hier nicht abgeschnitten; erst Anzeige und Export begrenzen sie.

Bei einer Stärke unter 1 ist das Ergebnis `a + Stärke · (Mischung − a)`.

## Wann es passt

1. Führe [Sterne entfernen](./remove-stars) aus. Dein Bild ist jetzt sternlos, und daneben ist das Sternfenster offen.
2. Bearbeite beide, wie du magst, zum Beispiel den Nebel kräftiger strecken und die Sterne sanft.
3. Wähle das sternlose Bild, öffne **Sterne einsetzen**, wähle unter **Sternbild** das Sternfenster und drücke **Anwenden**.

Wie jeder Schritt hat es einen Verlauf, lässt sich rückgängig machen, zeigt Vorher und Nachher und wirkt durch eine
[Maske](../guide/masks). Das Sternbild bleibt offen und unverändert.

- Beide Bilder müssen **gleich groß** sein. Bearbeitungen, die die Größe behalten (Stretch, Farbe, Sättigung,
  Rauschreduzierung), sind in Ordnung; Zuschneiden oder Skalieren nur eines der beiden nicht.
- Ein Sternbild mit **einem Kanal** wird auf alle Kanäle eines Farbbildes angewendet, ein graues Sternbild ergibt also weiße
  Sterne. Ein farbiges Sternbild passt nur auf ein Farbbild.
- Ein Pixel ohne Daten im Bild bleibt ohne Daten. Wo das Sternbild keine Daten hat, behält das Bild seinen Wert.
- Das Ergebnis behält die Dateiangaben (Belichtungszeit, Filter und so weiter) des Bildes, an dem du gearbeitet hast, nicht
  die des Sternbildes.

## Fehlermeldungen

- **Wähle das offene Bild, das die Sterne enthält.** Es ist kein Sternbild gewählt, oder das gewählte wurde geschlossen.
- **Das Sternbild hat eine andere Größe.** Beide Bilder müssen gleich breit und hoch sein; das Modul skaliert nicht.
- **Das Sternbild ist ein Farbbild, dieses Bild aber nicht.** Ein farbiges Sternbild passt nicht auf ein Bild mit einem Kanal.
