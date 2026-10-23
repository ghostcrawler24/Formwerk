/**
 * The supplied textures (mitgelieferte Texturen) a Surface names as `builtin:<name>`: one
 * small picture per name, drawn here in code so that the app ships no image files. Each is
 * light and nearly grey, so that the colour of the Surface tints it, and it tiles
 * seamlessly: one picture covers the texture size of the Surface once. Which names there
 * are is up to the Project Kernel (`BUILTIN_TEXTURES`): it offers them in the parameter list
 * of a Surface, and a Surface with another name is a Validation Error there. The UI keeps no
 * list of its own; a name without a picture here renders without texture. Most pictures are
 * opaque; those of a perforated plate (`lochblech`) and a grating (`gitterrost`) have
 * transparent holes, which a Surface with `textureAlpha` cuts out (#188).
 */

/** Width and height of each picture, in pixels; a power of two for mipmaps. */
export const BUILTIN_TEXTURE_PIXELS = 128;

/**
 * Brightness 0–1 of the pixel at `u`, `v` (each 0–1) of a picture, or brightness and alpha
 * 0–1 for a picture with transparent pixels; `random` is seeded.
 */
type Painter = (
  u: number,
  v: number,
  random: () => number,
) => number | readonly [brightness: number, alpha: number];

const PAINTERS: Readonly<Record<string, Painter>> = {
  // Concrete: even grain with a few darker pores.
  beton: (_u, _v, random) => 0.86 + random() * 0.1 - (random() < 0.02 ? 0.2 : 0),
  // Bricks of a quarter of the height in a running bond, with light joints between them.
  ziegel: (u, v, random) => {
    const row = Math.floor(v * 4);
    const along = (u * 2 + (row % 2) * 0.5) % 1;
    const joint = v * 4 - row < 0.08 || along < 0.04;
    return joint ? 1 : 0.72 + random() * 0.12;
  },
  // Plaster: fine, light grain.
  putz: (_u, _v, random) => 0.9 + random() * 0.1,
  // Wood: wavy grain along the width.
  holz: (u, v, random) => {
    const grain = Math.sin((v * 12 + Math.sin(u * Math.PI * 2) * 0.6) * Math.PI * 2);
    return 0.8 + grain * 0.08 + random() * 0.04;
  },
  // Insulation: the waves of a soft insulation layer.
  daemmung: (u, v, random) => {
    const wave = Math.abs(Math.sin((v * 2 + Math.abs(((u * 4) % 1) - 0.5)) * Math.PI * 2));
    return 0.82 + wave * 0.14 + random() * 0.04;
  },
  // Metal: brushed streaks along the width.
  metall: (_u, v, random) => 0.85 + Math.sin(v * Math.PI * 2 * 24) * 0.03 + random() * 0.06,
  // Perforated plate: a sheet of metal with round holes in a square grid of 4 × 4, the
  // holes transparent and dark behind.
  lochblech: (u, v, random) => {
    const across = ((u * 4) % 1) - 0.5;
    const along = ((v * 4) % 1) - 0.5;
    return Math.hypot(across, along) < 0.3 ? [0.3, 0] : 0.84 + random() * 0.06;
  },
  // Grating: four load bars along the height, crossed by eight thinner bars along the
  // width, open between them.
  gitterrost: (u, v, random) => {
    const bar = (u * 4) % 1 < 0.1 || (v * 8) % 1 < 0.12;
    return bar ? 0.78 + random() * 0.08 : [0.3, 0];
  },
};

/**
 * The name of the supplied texture `texture` (`builtin:<name>`) if this view has a picture
 * for it; `null` for none, another form or an unknown name.
 */
export function builtinTextureName(texture: string | null | undefined): string | null {
  const name = texture?.startsWith("builtin:") ? texture.slice("builtin:".length) : null;
  return name !== null && Object.hasOwn(PAINTERS, name) ? name : null;
}

/**
 * The picture of the supplied texture `name` as RGBA bytes, row by row from the bottom,
 * {@link BUILTIN_TEXTURE_PIXELS} square; `undefined` for an unknown name. An alpha below 255
 * marks a transparent pixel.
 */
export function builtinTexturePixels(name: string): Uint8Array | undefined {
  const paint = Object.hasOwn(PAINTERS, name) ? PAINTERS[name] : undefined;
  if (paint === undefined) {
    return undefined;
  }
  const size = BUILTIN_TEXTURE_PIXELS;
  const pixels = new Uint8Array(size * size * 4);
  const random = seededRandom(name);
  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      const painted = paint(x / size, y / size, random);
      const [brightness, alpha] = typeof painted === "number" ? [painted, 1] : painted;
      const value = Math.round(Math.min(1, Math.max(0, brightness)) * 255);
      const at = (y * size + x) * 4;
      pixels.set([value, value, value, Math.round(Math.min(1, Math.max(0, alpha)) * 255)], at);
    }
  }
  return pixels;
}

/** Numbers in [0, 1), the same for the same `seed` on every start. */
function seededRandom(seed: string): () => number {
  let state = 2166136261;
  for (const char of seed) {
    state = Math.imul(state ^ char.charCodeAt(0), 16777619) >>> 0;
  }
  return () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return state / 2 ** 32;
  };
}
