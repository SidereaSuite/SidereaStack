# Catalog data: sources and licences

The catalog files in this folder are derived from the sources below. They are built with `scripts/build-catalog` (see the README there)
and carry their own attribution inside the file (`info` / `source`). The constellation files are copied and written by hand, see the
last section. The credit lines for the About panel are `CatalogCredits.text(languageCode:)`.

| File | Content | Source | Licence |
|---|---|---|---|
| `stars.sdrstars` | about 946 000 stars to V = 11.0, position and magnitude, epoch J2000 | Tycho-2 (CDS I/259), main catalogue and supplement 1 | free use with citation, see below |
| `deepsky.json` | about 12 600 deep-sky objects (Messier, NGC, IC, a few extras) with type, size, name; German names added | OpenNGC | CC BY-SA 4.0, see below |
| `namedstars.json` | about 450 stars with an official IAU name, Bayer or Flamsteed designation | IAU Catalog of Star Names (WGSN) | CC BY (IAU products), see below |
| `constellation-boundaries.dat` | the 357 rows of the IAU constellation boundaries (equinox B1875) | Delporte 1930, as tabulated by Roman 1987 (CDS VI/42) | published scientific data, cited, see below |
| `constellation-names.json` | the 88 IAU abbreviations with English and German names | the IAU list of constellations | names, no licence; the German ones are the common names |
| `tycho2-colors.sdrcolors` | about 945 000 stars to V = 11.0: position, V magnitude and the color BT-VT, epoch J2000 | Tycho-2 (CDS I/259), main catalogue and supplement 1 | free use with citation, see below |

## Tycho-2 (star positions and magnitudes)

- Catalogue: *The Tycho-2 catalogue of the 2.5 million brightest stars*, Høg, Fabricius, Makarov, Urban, Corbin, Wycoff, Bastian, Schwekendiek, Wicenec, 2000, A&A 355, L27.
- Obtained from CDS, Strasbourg, catalogue I/259: https://cdsarc.cds.unistra.fr/viz-bin/cat/I/259
- Based on observations by the ESA Hipparcos satellite's star mapper (Tycho experiment). CDS asks to cite the catalogue paper and the CDS service; ESA/Hipparcos data are free to use with that acknowledgement.
- What was changed: only positions and an approximate V magnitude (V = VT − 0.090·(BT − VT)) were kept; stars fainter than V = 11.0 were dropped; the Hipparcos rows of supplement 1 were moved from epoch 1991.25 to J2000 with their proper motion. No proper motions are stored.
- Not used: supplement 2 (Tycho-1 detections that Tycho-2 rejected as probably spurious).

### Star colors (`tycho2-colors.sdrcolors`)

The Catalog mode of Color Calibration needs the color of real stars. The file is made from the same Tycho-2 files, with the same positions and the same V magnitude, plus the color BT − VT for the stars that have both (about 3 700 rows of the 2.56 million lack one of them). Nothing else is added to the Tycho-2 data; the licence and the credit are those above. Format: `CATALOG-FORMAT-COLORS.md`.

- Colour to effective temperature (code, not data; `TychoColorTemperature`): the colour-temperature-metallicity relation of Casagrande, Ramírez, Meléndez, Bessell & Asplund 2010, "An absolute effective temperature scale from the infrared flux method: resolving different versions", A&A 512, A54 (arXiv:1001.3142), equation 3 with the coefficients of its Table 4, row (B − V)T, the Tycho2 system itself. A published relation implemented from the paper's equation and coefficients (checked against the paper's own numbers for the Sun and its ten solar twins); no library or program is a source. The paper is cited in the About text.

## OpenNGC (deep-sky objects)

- Data: OpenNGC, Mattia Verga, https://github.com/mattiaverga/OpenNGC (`database_files/NGC.csv`, `addendum.csv`).
- Licence: **Creative Commons Attribution-ShareAlike 4.0 International (CC BY-SA 4.0)**, https://creativecommons.org/licenses/by-sa/4.0/
- What was changed: duplicates, non-existent objects and plain stars were removed, the table was converted to JSON, designations were normalised ("NGC0224" to "NGC 224"), types were merged into nine classes, **German names were added** (`scripts/build-catalog/inputs/german-names.csv`).
- ShareAlike: `deepsky.json` is an adaptation of OpenNGC and is therefore shared under CC BY-SA 4.0 as well, with the attribution above. This applies to the data file; it does not change the licence of Siderea's program code, which only reads the file as data. Anyone who receives the app may extract the file and reuse it under CC BY-SA 4.0. The app's About text and the online help name the source and the licence.

## IAU Catalog of Star Names (named stars)

- Data: *IAU Catalog of Star Names (IAU-CSN)*, IAU Division C Working Group on Star Names (WGSN), https://www.pas.rochester.edu/~emamajek/WGSN/IAU-CSN.txt (official list: https://www.iau.org/public/themes/naming_stars/).
- Terms: IAU-produced products are released under Creative Commons Attribution (CC BY); the source must be mentioned.
- What was changed: converted to JSON; stars without an optical magnitude (two pulsars) were left out; a German name was added where a common one exists (`scripts/build-catalog/inputs/german-star-names.csv`).

## Constellation boundaries

- Boundaries: Delporte, E. 1930, *Délimitation scientifique des constellations (Tables et cartes)*, Cambridge University Press, the definition adopted by the IAU in 1928/1930.
- Table: Roman, N. G. 1987, "Identification of a constellation from a position", PASP 99, 695 (1987PASP...99..695R). Nancy Grace Roman rearranged the boundary table, which Barry Rappaport had put into electronic form, for a quick lookup.
- Obtained from CDS, Strasbourg, catalogue VI/42 (`data.dat`, last corrected 30-Dec-1999 by Roman), mirrored at https://vizier.cfa.harvard.edu/ftp/cats/VI/42/. The file `constellation-boundaries.dat` is that `data.dat` unchanged: lower right ascension (hours), upper right ascension (hours), lower declination (degrees), all equinox B1875.0, and the IAU abbreviation, 357 rows.
- The catalogue carries no licence text; it is data published with a refereed paper at a data centre. The credit names the paper and CDS. The lookup rule and the precession (`Precession`, IAU 1976 angles from Lieske et al. 1977) are implemented from the paper's description and the literature, not from its Fortran or C program.
- `constellation-names.json` is written by hand: the 88 abbreviations of the table, the English names of the IAU list and the common German names.

## Gaia (not bundled)

The build tool can also read Gaia archive CSV files (`gaia-csv` adapter). Nothing from Gaia is shipped. A catalog built from Gaia DR3 would need the acknowledgement: "This work has made use of data from the European Space Agency (ESA) mission Gaia (https://www.cosmos.esa.int/gaia), processed by the Gaia Data Processing and Analysis Consortium (DPAC, https://www.cosmos.esa.int/web/gaia/dpac/consortium)." ESA's general archive terms for Gaia are CC BY-NC 3.0 IGO (non-commercial), which is why the star colors do not come from Gaia.
