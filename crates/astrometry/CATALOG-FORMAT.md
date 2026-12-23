# Siderea catalog formats

The runtime knows these formats only, never the source a catalog was built from. Reader: `StarCatalog`, `DeepSkyCatalog`,
`NamedStarCatalog`; writers: `encode_star_catalog` and the JSON `encoded()` methods; build tool: the `build-catalog` binary (`scripts/build-catalog/README.md`). The star color catalog (`.sdrcolors`, bundled as
`tycho2-colors.sdrcolors`) has its own document, `CATALOG-FORMAT-COLORS.md`; it reuses the grid and the checksum of the star file.

## Star catalog (`stars.sdrstars`), format version 1

All integers are **little endian**. 6 bytes per star plus a small header; about 5.8 MB for 946 000 stars.

```
offset  size             field
0       8                magic "SDRSTARS"
8       4                formatVersion (u32) = 1
12      4                starCount N (u32)
16      4                metadataLength L (u32)
20      4                checksum (u32): CRC-32 (zlib polynomial) of every byte from offset 24 to the end of the file
24      L                metadata, UTF-8 JSON: sourceName, sourceURL, citation, license, epoch, magnitudeLimit
24+L    pad to 4         zero bytes
        180 × u16        cellsPerBand[b]: number of RA cells in declination band b
        (C+1) × u32      cellStart: index of the first star of each cell; cellStart[C] == N, C = sum of cellsPerBand
        N × u16, pad 4   dx   — RA offset inside the cell
        N × u16, pad 4   dy   — Dec offset inside the band
        N × i16, pad 4   mag  — magnitude in milli-magnitudes
```

**Grid.** Band `b` (0 ... 179) covers declination `b − 90` ≤ dec < `b − 89` degrees. It is cut into `cellsPerBand[b]` equal RA cells of
`360 / n` degrees; cells are numbered by increasing RA and laid out band after band (flat cell index = start of the band + cell).
The writer chooses `n = max(1, floor(360·cos(farthest dec)), ceil(200·cos(nearest dec)))`; the reader takes `n` from the file.

**Star.** For star `i` in cell `c` of band `b`: `ra = (c + (dx[i] + 0.5) / 65536) · 360/n`, `dec = (b − 90) + (dy[i] + 0.5) / 65536`,
`magnitude = mag[i] / 1000`. The quantisation error is at most 0.06 arcsecond. Positions are ICRS at the epoch in the metadata
(no proper motion is stored). Within a cell, stars are sorted by magnitude (brightest first), then by `dx`, `dy`, so a magnitude limit
ends the walk of a cell at the first star that is too faint, and the same set of stars always gives the same bytes.

**Checks on load.** Magic (`notACatalog`), version (`unsupportedVersion`), enough bytes for the header (`truncated`), checksum
(`checksumMismatch`), then the consistency of the tables (`malformed`). A reader never accepts a file with another version.
Change the layout, bump `formatVersion`, and keep or drop the old reader deliberately.

## Deep-sky catalog (`deepsky.json`) and named-star catalog (`namedstars.json`), format version 1

Compact UTF-8 JSON with sorted keys:

```json
{ "formatVersion": 1,
  "source": { "sourceName": "…", "sourceURL": "…", "citation": "…", "license": "…" },
  "items": [ … ] }
```

`DeepSkyObject`: `designation` ("NGC 1976"), `messier` (42), `type` (`galaxy`, `emissionNebula`, `reflectionNebula`, `darkNebula`,
`planetaryNebula`, `supernovaRemnant`, `openCluster`, `globularCluster`, `other`), `raDegrees`, `decDegrees` (J2000, five decimals),
`magnitude` (V, else B), `majorAxisArcmin`, `minorAxisArcmin`, `positionAngleDegrees`, `constellation`, `englishName`, `germanName`.
Absent values are left out.

`NamedStar`: `name` (IAU name), `designation` ("α CMa", "80 UMa"), `catalogID` ("HR 2491"), `constellation`, `hipparcos`,
`raDegrees`, `decDegrees` (J2000), `magnitude`, `germanName`.
