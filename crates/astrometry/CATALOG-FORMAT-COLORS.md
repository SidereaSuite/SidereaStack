# Siderea star color catalog (`.sdrcolors`), format version 1

Reader: `StarColorCatalog`; writer: `encode_star_color_catalog`; build tool: `cargo run -p stack-astrometry --bin build-catalog -- colors` (source adapter: `Tycho2ColorSource`).
Bundled with the app as `catalogs/tycho2-colors.sdrcolors` (`AstrometryCatalogs::load_star_colors`). The star format (`CATALOG-FORMAT.md`) is
unchanged; this format reuses its grid and its checksum.

All integers are **little endian**. 8 bytes per star plus a small header; 7.7 MB for 945 104 stars (Tycho-2, V to 11.0).

```
offset  size             field
0       8                magic "SDRCOLOR"
8       4                formatVersion (u32) = 1
12      4                starCount N (u32)
16      4                metadataLength L (u32)
20      4                checksum (u32): CRC-32 (zlib polynomial) of every byte from offset 24 to the end of the file
24      L                metadata, UTF-8 JSON: sourceName, sourceURL, citation, license, epoch, selection, colorName, magnitudeLimit
24+L    pad to 4         zero bytes
        180 × u16        cellsPerBand[b]: number of RA cells in declination band b
        (C+1) × u32      cellStart: index of the first star of each cell; cellStart[C] == N, C = sum of cellsPerBand
        N × u16, pad 4   dx    — RA offset inside the cell
        N × u16, pad 4   dy    — Dec offset inside the band
        N × i16, pad 4   mag   — visual magnitude in milli-magnitudes
        N × i16, pad 4   color — the color named by `colorName` in milli-magnitudes
```

**Grid.** Exactly the one of the star catalog: band `b` (0 ... 179) covers declination `b − 90` ≤ dec < `b − 89` degrees and is cut into
`cellsPerBand[b]` equal RA cells of `360 / n` degrees, numbered by increasing RA and laid out band after band. The writer uses
`StarCatalogLayout.standard()`; the reader takes the counts from the file.

**Star.** For star `i` in cell `c` of band `b`: `ra = (c + (dx[i] + 0.5) / 65536) · 360/n`, `dec = (b − 90) + (dy[i] + 0.5) / 65536`,
`magnitude = mag[i] / 1000`, `color = color[i] / 1000`. Position error at most 0.06 arcsecond, magnitude and color error at most 0.0005. Positions
are ICRS at the epoch in the metadata (2000.0 for the Tycho-2 file); no proper motion is stored or applied. Within a cell stars are sorted by
magnitude (brightest first), then `dx`, `dy`, `color`, so the same set of stars always gives the same bytes.

**The color.** `colorName` in the header says what it is; the reader knows no source and does not interpret it. The shipped file holds `"BT-VT"`,
Tycho-2's blue minus visual magnitude, which `TychoColorTemperature` turns into an effective temperature (`StarColorCatalog.starColorProvider()`
expects exactly that color).

**Checks on load.** Magic (`notACatalog`; a star catalog is `notACatalog` here too), version (`unsupportedVersion`), enough bytes for the header and
the tables (`truncated`), then the checksum: a mismatch on a file shorter than its own tables say is `truncated`, any other mismatch is
`checksumMismatch` (a byte appended to the file is one too, since the checksum runs to the end of the file), then the consistency of the tables
(`malformed`). A reader never accepts a file with another version; change the layout, bump `formatVersion`.

**Data of the shipped file** (built by `scripts/build-catalog colors --input catalog/tycho2 --mag-limit 11.0`): Tycho-2 `catalog.dat` and
`suppl_1.dat` (CDS I/259), every star that has both BT and VT; position at J2000 (the Hipparcos rows of the supplement are moved from 1991.25 with their
proper motion, exactly as for the star catalog), magnitude V = VT − 0.090 (BT − VT) (the star catalog's magnitude), color BT − VT, V not fainter than
11.0. Of the 2 557 501 rows 3 667 have no BT or no VT (mostly the Hipparcos rows of the supplement) and give no color. The stars of this file are the
stars of `stars.sdrstars` that have both BT and VT, with identical positions and magnitudes (a test compares them).
