# build-catalog

Builds the catalog resources of `stack-astrometry` (`crates/astrometry/catalogs/`):
`stars.sdrstars`, `tycho2-colors.sdrcolors`, `deepsky.json`, `namedstars.json`. The app never sees the source of a catalog, only the binary format
described in `crates/astrometry/CATALOG-FORMAT.md`. To change a source, rebuild the file; no Rust code changes.

The tool is the binary `build-catalog` of `stack-astrometry` (`crates/astrometry/src/bin/build-catalog.rs`); it uses the very writer the
tests check. The Swift tool it replaced (`main.swift`, `build.sh`) is in the tag `v0.9.1` (SIDEREA-245, SIDEREA-260).

```bash
tool="cargo run -q -p stack-astrometry --bin build-catalog --"
```

## Stars

```bash
$tool stars --source tycho2 --input catalog/tycho2 --mag-limit 11.0 \
  --output crates/astrometry/catalogs/stars.sdrstars
```

**Tycho-2 is the default source** and the one the shipped file is built from (about two seconds). `--input` is the folder with the
original CDS files `catalog.dat` and `suppl_1.dat` (CDS catalog I/259; `index.dat` and `suppl_2.dat` are not read). The repository's
`catalog/` folder is where they live on the maintainer's machine; it is ignored by git (500 MB) and must never be committed. The
adapter's column positions, the magnitude formula and the epoch handling are documented at `Tycho2Source` in `crates/astrometry/src/importers/star_sources.rs`.

`--mag-limit` is the faintest V magnitude kept. Tycho-2 is complete to about V = 11, so 11.0 gives 945 957 stars (5.8 MB). Limit 11.5
gives about 1.5 million stars, 12 about 2.1 million (12.7 MB); the load time and the memory (6 bytes per star) grow with the count.

Other sources (`--source`):

| Adapter | Input | Notes |
|---|---|---|
| `tycho2` | folder with `catalog.dat`, `suppl_1.dat` | default, epoch J2000, the Hipparcos rows of the supplement are moved from 1991.25 to J2000 |
| `gaia-csv` | CSV with columns `ra`, `dec`, `phot_g_mean_mag` (Gaia archive TAP, `FORMAT=csv`) | epoch 2016.0; G is not V, and Gaia lacks many of the brightest stars, so combine it with a Hipparcos list |
| `neutral-csv` | CSV with header `ra_deg,dec_deg,mag`, `#` comment lines | any other source converted to this; set `--source-name --source-url --citation --license --epoch` so the file carries its credit |

Example for a source without an adapter, say a Hipparcos extract converted by `awk` to the neutral CSV:

```bash
$tool stars --source neutral-csv --input hip.csv --mag-limit 9 --source-name Hipparcos --epoch 1991.25 \
  --source-url https://www.cosmos.esa.int/web/hipparcos --citation "ESA 1997, The Hipparcos and Tycho Catalogues, ESA SP-1200" \
  --license "free to use with the ESA credit" --output /tmp/stars.sdrstars
```

A new adapter is one `case` in `StarSource` plus a small parser in `Import/` returning `StarImportResult`.

## Deep-sky objects and star names

```bash
$tool deepsky --openngc <folder with NGC.csv and addendum.csv> --german-names scripts/build-catalog/inputs/german-names.csv \
  --output crates/astrometry/catalogs/deepsky.json
$tool names --iau <IAU-CSN.txt> --german-names scripts/build-catalog/inputs/german-star-names.csv \
  --output crates/astrometry/catalogs/namedstars.json
```

Downloads (all reachable without a login):

- OpenNGC: `https://raw.githubusercontent.com/mattiaverga/OpenNGC/master/database_files/NGC.csv` and `addendum.csv`
- IAU star names: `https://www.pas.rochester.edu/~emamajek/WGSN/IAU-CSN.txt`

**German names** are edited in `inputs/german-names.csv` (deep-sky) and `inputs/german-star-names.csv` (stars): one `designation;name`
per line, `M 31` or `NGC 7000` style for deep-sky. The tool warns about a line that matches no object. Rebuild the JSON after an edit.

## Star colors (SIDEREA-198)

The Catalog mode of Color Calibration needs the color of real stars. The file `tycho2-colors.sdrcolors` is **bundled** (`crates/astrometry/catalogs/`, next to
`stars.sdrstars`) and is made from the same Tycho-2 folder as the star catalog, so there is nothing to download. Format: `crates/astrometry/CATALOG-FORMAT-COLORS.md`.

```bash
$tool colors --input catalog/tycho2 --mag-limit 11.0 \
  --output crates/astrometry/catalogs/tycho2-colors.sdrcolors      # 1.5 seconds, 7.7 MB, 945 104 stars
```

`colors` reads `catalog.dat` and `suppl_1.dat` like the `tycho2` star source (same columns, same epoch and proper-motion handling, same V
magnitude, `Tycho2ColorSource` in `crates/astrometry/src/importers/tycho2_colors.rs`) and keeps the stars that have both BT and VT, with V not fainter than `--mag-limit`,
and BT − VT as the color. It prints the rows read, kept, too faint, without a color and without a position, writes the file with the same writer
the tests check and reads it back. The file's CRC-32 is in its header (`StarColorCatalog`). Rebuild it whenever `stars.sdrstars` is
rebuilt with another limit or source, and update the star count in `crates/astrometry/catalogs/CATALOG-LICENSES.md` and `.claude/architecture/astrometry.md`.

The temperature a color stands for is not in the file: `star_colors.rs` (Casagrande et al. 2010, Table 4, row (B − V)T) applies it at run time, so a better
relation needs no rebuild.

## After a rebuild

Update the star count in `crates/astrometry/catalogs/CATALOG-LICENSES.md`, `docs/guide/analyze.md` and `docs/de/guide/analyze.md`, and run
`cargo test -p stack-astrometry` (the bundled-data tests check star count range, magnitude limit and the positions of
Sirius, Betelgeuse and Vega).
