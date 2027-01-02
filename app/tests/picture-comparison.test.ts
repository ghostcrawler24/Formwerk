import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterEach, beforeEach, expect, test } from "vitest";

import {
  comparePictures,
  compareSeries,
  pictureFromPng,
  pngOf,
  type Picture,
} from "../../tools/performance/pictures";

/*
 * Der Bildvergleich vor und nach einem Umbau am Zeichnen (#658): höchstens 0,5 % der Pixel dürfen
 * um mehr als 8 von 255 in einem Farbkanal abweichen. Geprüft an echten PNG-Dateien.
 */

const WIDTH = 200;
const HEIGHT = 150;

let folder = "";

beforeEach(() => {
  folder = mkdtempSync(path.join(tmpdir(), "formwerk-bilder-"));
});

afterEach(() => {
  rmSync(folder, { recursive: true, force: true });
});

/** A picture of `width` × `height` px in the grey `greyAt` gives for each pixel. */
function picture(
  greyAt: (x: number, y: number) => number,
  width = WIDTH,
  height = HEIGHT,
): Picture {
  const pixels = new Uint8Array(width * height * 4);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      pixels.set([greyAt(x, y), greyAt(x, y), greyAt(x, y), 255], (y * width + x) * 4);
    }
  }
  return { width, height, pixels };
}

/** A black line from top to bottom, `wide` px wide from `at` on, on white. */
const lineAt = (at: number, wide = 1) => picture((x) => (x >= at && x < at + wide ? 0 : 255));

/** A folder `name` with `pictures` as PNG files. */
function series(name: string, pictures: Readonly<Record<string, Picture>>): string {
  const to = path.join(folder, name);
  mkdirSync(to);
  for (const [file, shown] of Object.entries(pictures)) {
    writeFileSync(path.join(to, file), pngOf(shown));
  }
  return to;
}

test("a PNG of another encoder is read, with every filter and its data in two parts", () => {
  // 4 × 5 px without alpha, row n in filter n, written by a script; Pillow reads the same colours.
  const png = Uint8Array.from(
    atob(
      "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAFCAIAAADtz9qMAAAAFElEQVR4nGNgOMGgocQbUGNSca2Ukf2EkWeb9IgAAAApSURBVEYUr0aUukaUIxM7gxEcMfOlpEisVZDQ1ZXQtWIBi/GyM6gDGQC9zAsteEzdOAAAAABJRU5ErkJggg==",
    ),
    (character) => character.charCodeAt(0),
  );
  const { width, height, pixels } = pictureFromPng(png);
  expect([width, height]).toEqual([4, 5]);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      expect(Array.from(pixels.slice((y * width + x) * 4, (y * width + x + 1) * 4))).toEqual([
        x * 40 + y * 7,
        (x * 90 + 200) % 256,
        y * 50 + x * x * 13 > 255 ? y * 50 + x * x * 13 - 256 : y * 50 + x * x * 13,
        255,
      ]);
    }
  }
});

test("what is no picture is refused with the reason", () => {
  expect(() => pictureFromPng(new TextEncoder().encode("kein Bild"))).toThrow("kein PNG");
});

test("equal pictures pass", () => {
  const before = series("vorher", { "a.png": lineAt(20), "b.png": lineAt(60, 5) });
  const after = series("nachher", { "a.png": lineAt(20), "b.png": lineAt(60, 5) });

  expect(compareSeries(before, after)).toEqual([
    { name: "a.png", share: 0, failure: null },
    { name: "b.png", share: 0, failure: null },
  ]);
});

test("a line that moved is found", () => {
  const before = series("vorher", { "a.png": lineAt(20), "b.png": lineAt(60) });
  const after = series("nachher", { "a.png": lineAt(20), "b.png": lineAt(61) });

  const [same, moved] = compareSeries(before, after);
  expect(same.failure).toBeNull();
  // One column went, another came: 2 of 200.
  expect(moved.share).toBeCloseTo(0.01, 9);
  expect(moved.failure).toContain("über der Grenze");
});

test("a pixel deviates by more than 8 of 255 in one channel, not by 8", () => {
  const grey = picture(() => 100);
  expect(comparePictures(grey, picture(() => 108)).share).toBe(0);
  expect(comparePictures(grey, picture(() => 91)).share).toBe(1);

  const red = picture(() => 100);
  red.pixels[0] = 109;
  expect(comparePictures(grey, red).share).toBeCloseTo(1 / (WIDTH * HEIGHT), 12);
});

test("half a percent of the pixels passes, one pixel more does not", () => {
  const white = () => picture(() => 255);
  // 0.5 % of 30 000 pixels.
  const dots = (count: number) => picture((x, y) => (y * WIDTH + x < count ? 0 : 255));
  const before = series("vorher", { "a.png": white(), "b.png": white() });
  const after = series("nachher", { "a.png": dots(150), "b.png": dots(151) });

  const [at, above] = compareSeries(before, after);
  expect(at).toMatchObject({ share: 0.005, failure: null });
  expect(above.failure).not.toBeNull();
});

test("another size, a picture missing on either side and a file that is none fail by name", () => {
  const before = series("vorher", {
    "a.png": lineAt(20),
    "b.png": lineAt(20),
    "d.png": lineAt(20),
  });
  const after = series("nachher", {
    "a.png": picture(() => 255, WIDTH, HEIGHT + 1),
    "c.png": lineAt(20),
  });
  writeFileSync(path.join(after, "d.png"), "kein Bild");

  expect(compareSeries(before, after)).toEqual([
    { name: "a.png", share: null, failure: "andere Bildgröße: 200 × 150 px, danach 200 × 151 px" },
    { name: "b.png", share: null, failure: "fehlt nachher" },
    { name: "c.png", share: null, failure: "fehlt vorher" },
    { name: "d.png", share: null, failure: expect.stringContaining("kein PNG") },
  ]);
});

test("two files are compared like two folders; folders without a picture are an error", () => {
  const files = series("bilder", { "vorher.png": lineAt(20), "nachher.png": lineAt(30) });
  expect(compareSeries(path.join(files, "vorher.png"), path.join(files, "nachher.png"))).toEqual([
    { name: "nachher.png", share: expect.closeTo(0.01, 9), failure: expect.any(String) },
  ]);

  expect(() => compareSeries(series("leer-1", {}), series("leer-2", {}))).toThrow("kein Bild");
});

test("the picture of the differences shows the pixels that deviate in red", () => {
  const before = series("vorher", { "a.png": lineAt(20), "b.png": lineAt(60) });
  const after = series("nachher", { "a.png": lineAt(20), "b.png": lineAt(61) });
  const differences = path.join(folder, "unterschiede");

  compareSeries(before, after, differences);

  // Only of what deviates.
  expect(readdirSync(differences)).toEqual(["b.png"]);
  const { width, height, pixels } = pictureFromPng(readFileSync(path.join(differences, "b.png")));
  expect([width, height]).toEqual([WIDTH, HEIGHT]);
  const red = Array.from({ length: WIDTH }, (_, x) => x).filter(
    (x) => pixels[x * 4] === 255 && pixels[x * 4 + 1] === 0 && pixels[x * 4 + 2] === 0,
  );
  expect(red).toEqual([60, 61]);
});
