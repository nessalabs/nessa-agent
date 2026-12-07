type Rgb = readonly [number, number, number]

/** A sign-in card's light: the two shades it drifts between, and its tile's halo. */
export type Light = { readonly tint: Rgb; readonly tint2: Rgb; readonly halo: string }

/** The light of an agent that has none of its own. */
export const PLAIN_LIGHT: Light = {
  tint: [0.86, 0.87, 0.9],
  tint2: [0.52, 0.56, 0.66],
  halo: "#DCDEE614",
}

/** Each light by the sign-in art id a description names. */
export const SIGN_IN_LIGHT: Readonly<Record<string, Light>> = {
  claude: { tint: [0.851, 0.467, 0.341], tint2: [0.91, 0.64, 0.42], halo: "#D9775714" },
  codex: { tint: [0.478, 0.616, 1], tint2: [0.694, 0.655, 1], halo: "#7A9DFF14" },
  opencode: { tint: [0.86, 0.87, 0.9], tint2: [0.52, 0.56, 0.66], halo: "#DCDEE614" },
  kiro: { tint: [0.565, 0.275, 1], tint2: [0.76, 0.56, 1], halo: "#9046FF14" },
  antigravity: { tint: [0.192, 0.525, 1], tint2: [0.455, 0.608, 1], halo: "#3186FF14" },
}
