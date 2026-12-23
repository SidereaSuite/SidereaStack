# Third-party licenses

Siderea Stack is free software under the [GNU General Public License, version 3 or later](https://www.gnu.org/licenses/gpl-3.0.html). The source code is at [github.com/SidereaSuite/SidereaStack](https://github.com/SidereaSuite/SidereaStack).

Siderea Stack uses the following software that is not its own.

## LibRaw

Reads the undeveloped sensor data of camera RAW files.

- Version: 0.22.2
- Copyright: © LibRaw LLC
- License: [GNU Lesser General Public License (LGPL) 2.1](https://opensource.org/license/lgpl-2-1)
  (LibRaw is dual-licensed under the LGPL 2.1 and the CDDL 1.0; Siderea Stack uses it under the LGPL 2.1, which combines with Siderea's GPL 3.0)
- Website: [www.libraw.org](https://www.libraw.org)
- Source code: [github.com/LibRaw/LibRaw](https://github.com/LibRaw/LibRaw)

LibRaw is used unmodified. Its license and copyright files are included with the source code of Siderea Stack.

LibRaw itself contains code from dcraw by Dave Coffin, the DCB demosaic algorithm by Jacek Gozdz, the X3F library by
Roland Karlsson and parts of the Adobe DNG SDK; their notices are in LibRaw's `COPYRIGHT` file.

## IBM Plex Sans

The typeface of the frame report PDF and of the text overlay of exported images. In the PDF it is embedded, so the report looks the same on every computer.

- Version: 3.005 (Regular and Bold)
- Copyright: © 2017 IBM Corp. with Reserved Font Name "Plex"
- License: [SIL Open Font License 1.1](https://openfontlicense.org)
- Source: [github.com/IBM/plex](https://github.com/IBM/plex)

The font files are used unmodified; the license text is included with the source code of Siderea Stack next to the font files.

## Sky catalogs

Siderea Stack ships sky catalogs for plate solving and the object overlay. Their credits are also shown in the About window.

- **Star positions and colors:** the Tycho-2 catalogue (Høg et al. 2000, A&A 355, L27), including its supplement of Hipparcos and Tycho-1 stars, provided by CDS, Strasbourg, from the ESA Hipparcos and Tycho mission. Free to use with citation. The star colors come from the Tycho-2 magnitudes BT and VT, converted to effective temperatures with the relation of Casagrande, Ramírez, Meléndez, Bessell & Asplund 2010 (A&A 512, A54).
- **Deep-sky objects:** [OpenNGC](https://github.com/mattiaverga/OpenNGC) by Mattia Verga, licensed under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Siderea's deep-sky catalog, which adds German names, is shared under the same license; anyone who receives the app may take the file out and reuse it under CC BY-SA 4.0. This applies to the data file only, not to the license of the program.
- **Star names:** the [IAU Catalog of Star Names](https://www.iau.org/public/themes/naming_stars/) of the IAU Working Group on Star Names (WGSN), released under Creative Commons Attribution (CC BY).
- **Constellation boundaries:** the IAU boundaries by Delporte (1930, *Délimitation scientifique des constellations*), as tabulated by Roman (1987, PASP 99, 695), provided by CDS, Strasbourg, catalogue VI/42.

## Other libraries

Siderea Stack is built with the [Tauri](https://tauri.app) framework, the [Vue](https://vuejs.org) web framework and further open-source libraries for Rust and JavaScript. Their licenses (MIT, Apache 2.0, BSD and similar) are all compatible with Siderea's GPL 3.0.
