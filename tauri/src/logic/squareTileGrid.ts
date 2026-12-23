// The arithmetic of the square tiles of the tool panel (Swift: `SquareTileGrid` in SidereaSession): tile size for a width, width of
// the grid and where an arrow key moves the focus. The height of the grid is the CSS grid's business.

export interface SquareTileGrid {
  columns: number;
  spacing: number;
  maxSize: number;
}

/** A tile is as wide as `width` allows for `columns` tiles `spacing` apart, at most `maxSize`; 0 when nothing is left. */
export function tileSize(grid: SquareTileGrid, width: number): number {
  if (grid.columns < 1) return 0;
  const free = width - grid.spacing * (grid.columns - 1);
  return Math.max(0, Math.min(grid.maxSize, free / grid.columns));
}

/** The width of one row of tiles of side `tile`: exactly the tiles and the gaps. */
export const gridWidth = (grid: SquareTileGrid, tile: number): number =>
  grid.columns < 1 ? 0 : tile * grid.columns + grid.spacing * (grid.columns - 1);

/** Where an arrow key moves the focus: `offset` is +-1 (left/right) or +-columns (up/down). When `index + offset` is no tile the focus stays. */
export function focusTarget(index: number, offset: number, count: number): number {
  const target = index + offset;
  return target >= 0 && target < count ? target : index;
}

/** The module grid: three columns, tiles up to 96 px (Swift: `moduleTileColumns`, `moduleTileMaxSize`; the spacing is `--s-6`). */
export const MODULE_GRID: SquareTileGrid = { columns: 3, spacing: 6, maxSize: 96 };
/** The image action tiles: four in a row, the same tiles. */
export const IMAGE_GRID: SquareTileGrid = { columns: 4, spacing: 6, maxSize: 96 };
