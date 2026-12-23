# Masken

Eine **Maske** begrenzt einen Schritt auf einen Teil des Bildes. Mit der Maske **Sterne** ändert ein Schritt nur die Sterne;
mit **Ohne Sterne** ändert er alles außer den Sternen; mit **Gemalt** nur das, was du von Hand gemalt hast. Typische Anwendungen: die
Sättigung des Nebels anheben, ohne die Sterne zu bunten Punkten zu machen, die Sterne schärfen, ohne das Rauschen des Himmels
hervorzuheben, oder nur den Nebel schärfen, indem du ihn übermalst.

## Eine Maske verwenden

Öffne ein Modul im Schritt Linear, Strecken oder Feinschliff. Unter seinen Parametern steht die Auswahl **Maske**:

| Maske | Was der Schritt ändert |
|-------|------------------------|
| **Keine** | Das ganze Bild. Das ist die Voreinstellung. |
| **Sterne** | Nur die Sterne. |
| **Ohne Sterne** | Alles außer den Sternen. |
| **Gemalt** | Nur dort, wo du die Maske von Hand gemalt hast, siehe [Gemalte Maske](#gemalte-maske). |
| **Gemalt umgekehrt** | Alles außer dem, was du gemalt hast. |

Bei **Sterne** und **Ohne Sterne** erscheinen zwei Regler:

| Einstellung | Bereich | Standard | Wirkung |
|-------------|---------|----------|---------|
| **Maskenwachstum** | 0…20 Pixel | 2 | Zusätzliche Pixel um jeden Stern. Erhöhe es, wenn Halos oder der schwache Rand der Sterne außerhalb der Maske bleiben. |
| **Weichheit** | 0…1 | 0,5 | Wie weich der Rand der Maske ausläuft. 0 ist ein harter Rand, 1 ein breiter, sanfter Übergang. |

Die Live-Vorschau und der Vorher-Nachher-Vergleich zeigen das maskierte Ergebnis. **Anwenden** legt den Schritt mit seiner
Maske im Verlauf ab; **Widerrufen** und **Wiederholen** behandeln ihn wie jeden anderen Schritt. **Zurücksetzen** schaltet die
Maske wieder aus. Wie du vor dem Anwenden prüfst, was sie trifft, steht unter [Die Maske anzeigen](#die-maske-anzeigen).

Die Maske gehört zum Schritt: Ein anderes Modul beginnt ohne Maske, und ein angewendeter Schritt behält die Maske, mit der er
angewendet wurde. Ein gespeichertes Bearbeitungsprojekt legt die Maske beim Schritt ab und stellt sie beim Öffnen wieder her.

## Gemalte Maske

Mit **Gemalt** oder **Gemalt umgekehrt** zeichnest du die Maske selbst auf das Bild, zum Beispiel über den Nebel, um nur ihn zu
schärfen. Schalte unter der Auswahl **Auf dem Bild malen** ein (oder **Darstellung → Maske malen**, <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd>).
Solange er an ist, malt die Maus auf dem Bild, statt es zu verschieben, und die Maske erscheint als rote Einfärbung von
[Maske zeigen](#die-maske-anzeigen): Der Schritt wirkt dort, wo du gemalt hast (keine Einfärbung), und lässt die eingefärbten Teile
in Ruhe. Bei **Gemalt umgekehrt** ist es umgekehrt.

| Werkzeug | Was es tut |
|----------|------------|
| **Pinsel** | Malt die Maske Richtung 1. |
| **Radierer** | Senkt die Maske Richtung 0. <kbd>⌥</kbd><kbd>⌘</kbd><kbd>E</kbd> (**Darstellung → Radierer**) wechselt zwischen Pinsel und Radierer. |

| Einstellung | Bereich | Standard | Wirkung |
|-------------|---------|----------|---------|
| **Größe** | 1…1000 Pixel | 80 | Der Durchmesser des Pinsels in Pixeln des Bildes. Ein Kreis dieser Größe folgt dem Zeiger, bei jedem Zoom. |
| **Weichheit** | 0…1 | 0,5 | Wie weit der Rand des Pinsels von der Mitte aus ausläuft. 0 ist ein harter Rand, 1 läuft von der Mitte bis zum Rand aus. |
| **Deckkraft** | 0,01…1 | 1 | Wie weit ein Strich einen Pixel Richtung gemalt (oder radiert) bringt. 0,3 bringt einen Pixel 30 % des Weges, egal wie oft der Pinsel im selben Strich darüber fährt; für mehr beginne einen neuen Strich. |

**Maske leeren** entfernt alle Farbe, **Maske füllen** malt das ganze Bild voll; mit dem **Radierer** schneidest du dann Teile heraus.

**Zoomen und Verschieben** bleiben beim Malen möglich: Scrolle, zoome mit zwei Fingern oder nimm <kbd>⌘</kbd><kbd>+</kbd> und
<kbd>⌘</kbd><kbd>−</kbd> wie gewohnt, und halte beim Ziehen die <kbd>Leertaste</kbd> gedrückt, um das Bild zu verschieben. Die
Live-Vorschau zeigt den Schritt nach jedem Strich durch die Maske.

### Widerrufen beim Malen

Ein Strich, **Maske leeren** und **Maske füllen** sind je ein Widerrufsschritt der Maske, getrennt von den Schritten im Verlauf des
Bildes. Solange **Auf dem Bild malen** an ist, wirken **Widerrufen** und **Wiederholen** (<kbd>⌘</kbd><kbd>Z</kbd>,
<kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd>, die Buttons der Symbolleiste) nur auf die Maske, und das Menü Bearbeiten sagt **Maskenänderung
widerrufen**; schalte **Auf dem Bild malen** aus, um wieder Bildschritte zu widerrufen. Siderea Stack hält dafür bis zu 512 MB an Änderungen
vor und vergisst die ältesten zuerst.

### Die Maske gehört zum Bild

Die gemalte Maske gehört zum Bild, nicht zu einem Schritt: Du kannst ein Modul verlassen, ein anderes öffnen und dort **Gemalt**
wählen, und dieselbe Maske gilt. Ein angewendeter Schritt behält die Maske, wie sie beim Anwenden war; weiteres Malen ändert ihn
nicht, und ein gespeichertes Bearbeitungsprojekt wiederholt ihn genau so.

- **Mit dem Bild gespeichert.** Ein gespeichertes [Bearbeitungsprojekt](/de/guide/window) enthält die Maske als eigene Datei,
  `masks/mask-1.sdmask` und so weiter im Projektpaket neben `project.json`, die sie nennt. Sie wird mit 256 Stufen gespeichert, genug für
  eine von Hand gemalte Maske. Ein Bild mit gemalter Maske zu schließen fragt nach ungesicherten Änderungen wie bei jeder anderen
  Bearbeitung.
- **Geometrie-Schritte nehmen sie mit.** [Zuschneiden](/de/modules/crop), [Drehen und Spiegeln](/de/modules/rotate) und
  [Binning und Skalieren](/de/modules/resample) schneiden, drehen oder skalieren die Maske mit dem Bild, sodass sie denselben Teil des
  Bildes bedeckt (der automatische Zuschnitt schneidet sie mit demselben Rechteck). Das Widerrufen der Striche endet dort, weil die
  Maske ihre Größe geändert hat. **Widerrufen** eines solchen Schrittes bringt die Maske zurück, wie sie vor dem Schritt war (keine
  Maske, wenn es vorher keine gab); Striche nach dem Schritt gehen damit verloren. Wenn du ein gespeichertes Bearbeitungsprojekt wieder
  öffnest, weiß Siderea Stack nicht mehr, wie die Maske vor einem Zuschneiden-, Dreh- oder Skalierschritt aussah; **Widerrufen** dieses
  Schrittes entfernt dann die gemalte Maske: Male sie neu.
- **Eine Maske anderer Größe** als das Bild (ein altes Projekt, ein Schritt, der die Größe ändert) wird auf das Bild skaliert, wenn ein
  Schritt sie nutzt: beim Verkleinern gemittelt, beim Vergrößern interpoliert. Sie hält nie einen Schritt auf.

## Die Maske anzeigen

Sobald eine Maske gewählt ist, legt der Schalter **Maske zeigen** unter der Auswahl (oder **Darstellung → Maske zeigen**,
<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>) eine rote Einfärbung über das Bild, und zwar auf die Teile, die die Maske **schützt**: die Teile,
die der Schritt so lässt, wie sie sind. Wo die Maske 1 ist, wirkt der Schritt voll und das Bild zeigt sich unverändert; wo sie 0 ist,
bleibt der Pixel, wie er war, und trägt die volle Einfärbung; der weiche Rand der Maske erscheint dazwischen als Abstufung. Bei
**Sterne** ist der Himmel eingefärbt und die Sterne sind frei, bei **Ohne Sterne** umgekehrt. Das Bild bleibt unter der Einfärbung
sichtbar.

Die Einfärbung folgt **Maskenwachstum**, **Weichheit** und der Auswahl der Maske, während du sie änderst, und bei einer gemalten Maske jedem Strich. Sie verschwindet, wenn du
sie ausschaltest, **Keine** wählst, **Zurücksetzen** drückst oder ein anderes Modul öffnest. Sie ist nur eine Anzeigehilfe: Sie ändert
weder das Ergebnis noch einen Export, und der Verlauf hält sie nicht fest. VoiceOver sagt an, wenn die Maske gezeigt und wenn sie
ausgeblendet wird.

Die Maske wird aus derselben verkleinerten Kopie des Bildes gezeichnet wie die Live-Vorschau (**Vorschaugröße** in den
[Einstellungen](/de/guide/settings)), deshalb sind die feinsten Kanten etwas gröber als in der Maske, die **Anwenden** auf dem ganzen
Bild benutzt.

## Welche Module eine Maske nehmen

Jedes Modul in den Schritten Linear, Strecken und Feinschliff, außer denen, die die Größe oder die Kanäle des Bildes ändern:
[Zuschneiden](/de/modules/crop), [Drehen und Spiegeln](/de/modules/rotate), [Binning und Skalieren](/de/modules/resample)
und [Debayer](/de/modules/debayer) haben keine Auswahl **Maske**.

[Sterne verkleinern](/de/modules/star-reduction) hat eine eigene, eingebaute Sternmaske. Sein **Maskenwachstum** wirkt auf
die Sterne, die es verkleinert; du musst dafür keine Maske hinzufügen.

## So funktioniert es

Siderea Stack sucht die Sterne im Bild **so, wie es vor dem Schritt ist**, und legt über jeden eine Scheibe, so breit wie der Stern
plus **Maskenwachstum**. Der Rand der Scheiben wird mit der **Weichheit** verwischt; das Ergebnis ist die Maske, für jedes Pixel ein
Wert zwischen 0 und 1: 1 auf einem Stern, 0 abseits davon, dazwischen ein Verlauf. **Ohne Sterne** ist 1 minus diese Maske.

Dann läuft der Schritt wie gewohnt, und sein Ergebnis wird mit der Maske in das Original eingemischt:

```
Ergebnis = Original + Maske × (Bearbeitet − Original)
```

Wo die Maske 0 ist, bleibt das Pixel genau wie es war; wo sie 1 ist, gilt das Ergebnis des Schritts voll. Pixel ohne Daten
bleiben ohne Daten.

## Tipps

- Nur Sterne, die Siderea Stack findet, sind in der Maske. **Gesättigte Sterne** mit flacher Spitze, mit einem Nachbarn **verschmolzene**
  Sterne und Sterne am **Rand** des Bildes werden nicht gefunden: Ein Schritt mit **Sterne** lässt sie unverändert, ein Schritt
  mit **Ohne Sterne** behandelt sie wie Hintergrund.
- In den linearen Daten sind die Sterne klein; dort hilft ein größeres **Maskenwachstum**. Im gestreckten Bild passt der
  Standard meist.
- Bei einer **Weichheit** von 0 kann ein dünner Rand um die Sterne sichtbar werden. Erhöhe sie dann etwas.
