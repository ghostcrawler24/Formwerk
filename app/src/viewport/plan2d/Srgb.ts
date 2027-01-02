import { Color } from "three";

/** Red, green and blue of the CSS colour `colour`, 0 to 255: in sRGB, as the shaders hand them out. */
export function srgbBytesOf(colour: string): [red: number, green: number, blue: number] {
  const hex = new Color(colour).getHex();
  return [(hex >> 16) & 255, (hex >> 8) & 255, hex & 255];
}
