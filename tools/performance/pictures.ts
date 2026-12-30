/**
 * Compares pictures of the floor plan before and after a change of how it is drawn (#658,
 * decision 2 of #575): at most {@link SHARE_LIMIT} of the pixels may differ by more than
 * {@link CHANNEL_LIMIT}. The call is described in app/README.md, „Bilder vergleichen“.
 *
 * It reads and writes PNG itself, as `node:zlib` does the larger part of it: the screenshots of
 * WebDriver have 8 bits per channel and no interlacing, anything else is refused.
 */

import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";
import { crc32, deflateSync, inflateSync } from "node:zlib";

/** By how much a channel of a pixel may differ, of 255. */
export const CHANNEL_LIMIT = 8;
/** The share of the pixels that may differ by more. */
export const SHARE_LIMIT = 0.005;

/** A picture; `pixels` has red, green, blue and alpha of each pixel, row by row from the top. */
export interface Picture {
  readonly width: number;
  readonly height: number;
  readonly pixels: Uint8Array;
}

/** What the comparison of one picture of a series gives. */
export interface ComparedPicture {
  /** The name of its file. */
  readonly name: string;
  /** The share of the pixels that differ by more than allowed; `null` if not comparable. */
  readonly share: number | null;
  /** Why it does not pass; `null` if it does. */
  readonly failure: string | null;
}

/**
 * The share of the pixels in which `before` and `after`, of the same size, differ by more than
 * {@link CHANNEL_LIMIT} in a channel, and a picture of them: those in red on a pale `before`.
 */
export function comparePictures(
  before: Picture,
  after: Picture,
): { share: number; differences: Picture } {
  const { width, height } = before;
  if (after.width !== width || after.height !== height) {
    throw new Error(
      `andere Bildgröße: ${width} × ${height} px, danach ${after.width} × ${after.height} px`,
    );
  }
  const pixels = new Uint8Array(before.pixels.length);
  let deviating = 0;
  for (let at = 0; at < pixels.length; at += 4) {
    let largest = 0;
    let bright = 0;
    for (let channel = at; channel < at + 4; channel += 1) {
      largest = Math.max(largest, Math.abs(before.pixels[channel]! - after.pixels[channel]!));
      bright += channel < at + 3 ? before.pixels[channel]! / 3 : 0;
    }
    if (largest > CHANNEL_LIMIT) {
      deviating += 1;
      pixels.set([255, 0, 0, 255], at);
    } else {
      const pale = 191 + Math.round(bright / 4);
      pixels.set([pale, pale, pale, 255], at);
    }
  }
  return { share: deviating / (width * height), differences: { width, height, pixels } };
}

/**
 * Compares the PNG files of the folder `before` with those of the same name in `after`, or two
 * PNG files, in the order of their names. For each that differs at all it leaves a picture of the
 * differences in the folder `differences`, if given.
 */
export function compareSeries(
  before: string,
  after: string,
  differences?: string,
): ComparedPicture[] {
  return pairsOf(before, after).map(({ name, files: [one, other] }) => {
    if (!existsSync(one) || !existsSync(other)) {
      return { name, share: null, failure: existsSync(one) ? "fehlt nachher" : "fehlt vorher" };
    }
    try {
      const { share, differences: shown } = comparePictures(
        pictureFromPng(readFileSync(one)),
        pictureFromPng(readFileSync(other)),
      );
      if (differences !== undefined && share > 0) {
        mkdirSync(differences, { recursive: true });
        writeFileSync(path.join(differences, name), pngOf(shown));
      }
      return { name, share, failure: share > SHARE_LIMIT ? "über der Grenze" : null };
    } catch (error) {
      return { name, share: null, failure: error instanceof Error ? error.message : String(error) };
    }
  });
}

/** The files to compare, by name; those of two folders also where one of the two is missing. */
function pairsOf(before: string, after: string): { name: string; files: [string, string] }[] {
  const folders = [before, after].map((place) => statSync(place).isDirectory());
  if (folders[0] !== folders[1]) {
    throw new Error("Verglichen werden zwei Bilder oder zwei Ordner, nicht ein Bild mit einem Ordner.");
  }
  if (!folders[0]) {
    return [{ name: path.basename(after), files: [before, after] }];
  }
  const names = new Set(
    [before, after].flatMap((folder) =>
      readdirSync(folder).filter((name) => name.toLowerCase().endsWith(".png")),
    ),
  );
  if (names.size === 0) {
    throw new Error(`Es gibt kein Bild (*.png) in ${before} und ${after}.`);
  }
  return [...names]
    .sort()
    .map((name) => ({ name, files: [path.join(before, name), path.join(after, name)] }));
}

const SIGNATURE = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
/** The channels of the colour types of PNG it reads: grey, RGB, grey and RGB with alpha. */
const CHANNELS: Readonly<Record<number, number>> = { 0: 1, 2: 3, 4: 2, 6: 4 };

/** The picture in the PNG file `bytes`. */
export function pictureFromPng(bytes: Uint8Array): Picture {
  if (SIGNATURE.some((byte, index) => bytes[index] !== byte)) {
    throw new Error("kein PNG");
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let header: { width: number; height: number; channels: number } | undefined;
  const data: Uint8Array[] = [];
  for (let at = SIGNATURE.length; at + 12 <= bytes.length; ) {
    const length = view.getUint32(at);
    const type = String.fromCharCode(...bytes.subarray(at + 4, at + 8));
    const start = at + 8;
    if (type === "IHDR") {
      const [depth, colour, , , interlaced] = bytes.subarray(start + 8, start + 13);
      const channels = CHANNELS[colour!];
      if (depth !== 8 || channels === undefined || interlaced !== 0) {
        throw new Error(
          `PNG nicht unterstützt (${depth} Bit, Farbtyp ${colour}, Interlacing ${interlaced})`,
        );
      }
      header = { width: view.getUint32(start), height: view.getUint32(start + 4), channels };
    } else if (type === "IDAT") {
      data.push(bytes.subarray(start, start + length));
    }
    at = start + length + 4;
  }
  if (header === undefined) {
    throw new Error("PNG ohne Kopf");
  }
  const { width, height, channels } = header;
  const rows = inflateSync(Buffer.concat(data));
  if (rows.length !== (width * channels + 1) * height) {
    throw new Error("PNG unvollständig");
  }
  return { width, height, pixels: rgbaOf(unfiltered(rows, width * channels, height, channels), channels) };
}

/** The bytes of `rows` without the filter each row of `stride` bytes names in the byte before it. */
function unfiltered(rows: Uint8Array, stride: number, height: number, channels: number): Uint8Array {
  const bytes = new Uint8Array(stride * height);
  for (let y = 0; y < height; y += 1) {
    const filter = rows[y * (stride + 1)]!;
    for (let x = 0; x < stride; x += 1) {
      const at = y * stride + x;
      const left = x >= channels ? bytes[at - channels]! : 0;
      const above = y > 0 ? bytes[at - stride]! : 0;
      const corner = x >= channels && y > 0 ? bytes[at - stride - channels]! : 0;
      // An array of bytes keeps the sum modulo 256, as PNG wants it.
      bytes[at] = rows[y * (stride + 1) + 1 + x]! + predicted(filter, left, above, corner);
    }
  }
  return bytes;
}

function predicted(filter: number, left: number, above: number, corner: number): number {
  switch (filter) {
    case 0:
      return 0;
    case 1:
      return left;
    case 2:
      return above;
    case 3:
      return (left + above) >> 1;
    case 4: {
      const toLeft = Math.abs(above - corner);
      const toAbove = Math.abs(left - corner);
      const toCorner = Math.abs(left + above - 2 * corner);
      return toLeft <= toAbove && toLeft <= toCorner ? left : toAbove <= toCorner ? above : corner;
    }
    default:
      throw new Error(`PNG mit unbekanntem Filter ${filter}`);
  }
}

/** `bytes` with `channels` per pixel as red, green, blue and alpha. */
function rgbaOf(bytes: Uint8Array, channels: number): Uint8Array {
  const pixels = new Uint8Array((bytes.length / channels) * 4);
  for (let from = 0, to = 0; from < bytes.length; from += channels, to += 4) {
    const grey = channels < 3;
    pixels[to] = bytes[from]!;
    pixels[to + 1] = bytes[grey ? from : from + 1]!;
    pixels[to + 2] = bytes[grey ? from : from + 2]!;
    pixels[to + 3] = channels % 2 === 0 ? bytes[from + channels - 1]! : 255;
  }
  return pixels;
}

/** `picture` as a PNG file. */
export function pngOf({ width, height, pixels }: Picture): Uint8Array {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  // 8 bits per channel, RGB with alpha.
  header.set([8, 6], 8);
  // Each row in the filter 0, none.
  const rows = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y += 1) {
    rows.set(pixels.subarray(y * width * 4, (y + 1) * width * 4), y * (width * 4 + 1) + 1);
  }
  const chunk = (type: string, data: Uint8Array) => {
    const body = Buffer.concat([Buffer.from(type, "latin1"), data]);
    const ends = Buffer.alloc(8);
    ends.writeUInt32BE(data.length, 0);
    ends.writeUInt32BE(crc32(body), 4);
    return Buffer.concat([ends.subarray(0, 4), body, ends.subarray(4)]);
  };
  return Buffer.concat([
    Buffer.from(SIGNATURE),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(rows)),
    chunk("IEND", new Uint8Array()),
  ]);
}
