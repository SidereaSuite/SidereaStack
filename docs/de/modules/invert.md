# Invertieren

**Schritt:** Strecken

Dreht jeden Pixelwert um: Schwarz wird Weiß, Weiß wird Schwarz. Bei RGB-Bildern wird jeder Farbkanal für
sich invertiert, Farben werden also zu ihren Komplementärfarben.

## Parameter

Dieses Modul hat keine Parameter.

## So funktioniert es

Jeder Wert `v` wird zu `1 − v`. Werte außerhalb von 0…1, die mitten in der Bearbeitung vorkommen können,
werden genauso gespiegelt und nicht abgeschnitten.

## Wann einsetzen

- Um schwache Strukturen dunkel auf hell zu betrachten, was manche leichter beurteilen können.
- Als Zwischenschritt in Techniken, die ein Negativ brauchen, etwa bei manchen Verfahren zur Sternreduktion.
