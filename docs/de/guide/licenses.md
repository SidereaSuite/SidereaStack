# Lizenzen von Drittanbietern

Siderea Stack ist freie Software unter der [GNU General Public License, Version 3 oder neuer](https://www.gnu.org/licenses/gpl-3.0.de.html). Der Quellcode liegt unter [github.com/SidereaSuite/SidereaStack](https://github.com/SidereaSuite/SidereaStack).

Siderea Stack nutzt die folgende Software, die nicht von Siderea Stack selbst stammt.

## LibRaw

Liest die unentwickelten Sensordaten von Kamera-RAW-Dateien.

- Version: 0.22.2
- Copyright: © LibRaw LLC
- Lizenz: [GNU Lesser General Public License (LGPL) 2.1](https://opensource.org/license/lgpl-2-1)
  (LibRaw steht unter der doppelten Lizenz LGPL 2.1 und CDDL 1.0; Siderea Stack nutzt es unter der LGPL 2.1, die zur GPL 3.0 von Siderea passt)
- Webseite: [www.libraw.org](https://www.libraw.org)
- Quellcode: [github.com/LibRaw/LibRaw](https://github.com/LibRaw/LibRaw)

LibRaw wird unverändert verwendet. Seine Lizenz- und Copyright-Dateien liegen dem Quellcode von Siderea Stack bei.

LibRaw selbst enthält Code aus dcraw von Dave Coffin, den DCB-Demosaic-Algorithmus von Jacek Gozdz, die X3F-Bibliothek
von Roland Karlsson und Teile des Adobe DNG SDK; ihre Hinweise stehen in LibRaws Datei `COPYRIGHT`.

## IBM Plex Sans

Die Schrift des Frame-Bericht-PDFs und der Textüberlagerung exportierter Bilder. Im PDF wird sie eingebettet, damit der Bericht auf jedem Rechner gleich aussieht.

- Version: 3.005 (Regular und Bold)
- Copyright: © 2017 IBM Corp. mit dem reservierten Schriftnamen „Plex“
- Lizenz: [SIL Open Font License 1.1](https://openfontlicense.org)
- Quelle: [github.com/IBM/plex](https://github.com/IBM/plex)

Die Schriftdateien werden unverändert verwendet; der Lizenztext liegt dem Quellcode von Siderea Stack neben den Schriftdateien bei.

## Himmelskataloge

Siderea Stack bringt Himmelskataloge für das Plate Solving und die Objekt-Einblendung mit. Ihre Quellenangaben stehen auch im Fenster „Über Siderea Stack“.

- **Sternpositionen und Sternfarben:** der Tycho-2-Katalog (Høg et al. 2000, A&A 355, L27), einschließlich seines Supplements mit Hipparcos- und Tycho-1-Sternen, bereitgestellt vom CDS, Straßburg, aus der ESA-Mission Hipparcos und Tycho. Frei nutzbar bei Nennung der Quelle. Die Sternfarben stammen aus den Tycho-2-Magnituden BT und VT, umgerechnet in Effektivtemperaturen mit der Relation von Casagrande, Ramírez, Meléndez, Bessell & Asplund 2010 (A&A 512, A54).
- **Deep-Sky-Objekte:** [OpenNGC](https://github.com/mattiaverga/OpenNGC) von Mattia Verga, lizenziert unter [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/deed.de). Sidereas Deep-Sky-Katalog, der deutsche Namen ergänzt, wird unter derselben Lizenz weitergegeben; wer die App erhält, darf die Datei herausnehmen und unter CC BY-SA 4.0 weiterverwenden. Das gilt nur für die Datendatei, nicht für die Lizenz des Programms.
- **Sternnamen:** der [IAU Catalog of Star Names](https://www.iau.org/public/themes/naming_stars/) der IAU Working Group on Star Names (WGSN), veröffentlicht unter Creative Commons Attribution (CC BY).
- **Sternbildgrenzen:** die IAU-Grenzen von Delporte (1930, *Délimitation scientifique des constellations*), tabelliert von Roman (1987, PASP 99, 695), bereitgestellt vom CDS, Straßburg, Katalog VI/42.

## Weitere Bibliotheken

Siderea Stack ist mit dem Framework [Tauri](https://tauri.app), dem Web-Framework [Vue](https://vuejs.org) und weiteren Open-Source-Bibliotheken für Rust und JavaScript gebaut. Ihre Lizenzen (MIT, Apache 2.0, BSD und ähnliche) sind alle mit der GPL 3.0 von Siderea vereinbar.
