// The coloured module icons (SIDEREA-226) as data: icon name -> its layers, bottom to top (Swift: `ModuleIconTable` in SidereaCore).
// A part names its SVG (`channels.r` is part `r` of `channels`, file `assets/module-icons/channels.r.svg`); the colours are tokens that
// `styles/icons.css` resolves per appearance, so every layer follows light, dark and Red Light. The meaning of the colours is in
// `DESIGN.md`. A module whose icon is not listed (Invert) stays monochrome and draws `assets/icons/<name>.svg`.

export type IconPaint = "neutral" | "color" | "gradient";

export interface IconLayer {
  part: string;
  paint: IconPaint;
  /** A colour token ("iconRed") or a gradient name ("skyToGlow"); empty for a neutral layer. */
  token: string;
  opacity: number;
}

export interface IconGradient {
  tokens: string[];
  /** Start and end on the 24-unit grid the icons were first drawn on. */
  start: [number, number];
  end: [number, number];
}

const plain = (part: string, opacity = 1): IconLayer => ({ part, paint: "neutral", token: "", opacity });
const tint = (part: string, token: string, opacity = 1): IconLayer => ({ part, paint: "color", token, opacity });
const fade = (part: string, gradient: string, opacity: number): IconLayer => ({ part, paint: "gradient", token: gradient, opacity });

export const COLOR_TOKENS: ReadonlySet<string> = new Set([
  "iconRed", "iconGreen", "iconBlue", "iconStar", "iconGeometry", "iconIntensity", "iconDetail", "iconOrange",
]);

/** Background runs blue (the sky's cold end) to orange (the glow); Color Calibration red, green, blue across its drop. */
export const GRADIENTS: Readonly<Record<string, IconGradient>> = {
  skyToGlow: { tokens: ["iconBlue", "iconOrange"], start: [4, 0], end: [20, 0] },
  rgbDrop: { tokens: ["iconRed", "iconGreen", "iconBlue"], start: [6, 3], end: [18, 20] },
};

export const MODULE_ICONS: Readonly<Record<string, readonly IconLayer[]>> = {
  grid: [tint("r-fill", "iconRed", 0.5), tint("g-fill", "iconGreen", 0.5), tint("b-fill", "iconBlue", 0.5), plain("base")],
  crop: [plain("base"), tint("ge", "iconGeometry")],
  rotate: [plain("base"), tint("ge", "iconGeometry")],
  resize: [plain("base"), tint("ge", "iconGeometry")],
  channels: [tint("r", "iconRed"), tint("g", "iconGreen"), tint("b", "iconBlue")],
  bg: [fade("fill", "skyToGlow", 0.75), plain("base"), tint("in", "iconIntensity")],
  pick: [tint("ge", "iconGeometry"), plain("base"), plain("tip-fill", 0.55)],
  color: [fade("fill", "rgbDrop", 0.8), plain("base")],
  fit: [tint("de-fill", "iconDetail", 0.3), plain("base"), tint("de", "iconDetail")],
  hist: [tint("b", "iconBlue"), tint("g", "iconGreen"), tint("r", "iconRed")],
  asinh: [plain("base"), tint("in", "iconIntensity")],
  curve: [plain("base", 0.45), tint("in", "iconIntensity")],
  layers: [plain("base-fill", 0.18), plain("base"), tint("b", "iconBlue")],
  sliders: [plain("base"), tint("r", "iconRed"), tint("g", "iconGreen"), tint("b", "iconBlue")],
  // Saturation: the green dot is a third as strong as the others, or it outshines them.
  sat: [plain("base"), tint("r-dot", "iconRed"), tint("g-dot", "iconGreen", 0.3), tint("b-dot", "iconBlue")],
  noise: [plain("base"), tint("de", "iconDetail")],
  eye: [tint("de-fill", "iconDetail", 0.3), plain("base"), tint("de", "iconDetail")],
  star: [tint("st-fill", "iconStar", 0.35), tint("st", "iconStar")],
  "star-off": [tint("st-fill", "iconStar", 0.35), tint("st", "iconStar"), tint("r", "iconRed")],
  "star-plus": [tint("st-fill", "iconStar", 0.35), tint("st", "iconStar"), tint("g", "iconGreen")],
};

/** The layers of a coloured icon, or `undefined` for a name that is a plain single-colour icon. */
export const layersOf = (name: string): readonly IconLayer[] | undefined => MODULE_ICONS[name];

/** The CSS variable of a colour token: `iconRed` is `--icon-red`. */
export const colorVariable = (token: string): string => `--${token.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`;

/** The stops of a gradient as SVG wants them: offsets spread evenly over the vector. */
export function gradientStops(gradient: IconGradient): { offset: number; variable: string }[] {
  const last = Math.max(gradient.tokens.length - 1, 1);
  return gradient.tokens.map((token, index) => ({ offset: index / last, variable: colorVariable(token) }));
}
