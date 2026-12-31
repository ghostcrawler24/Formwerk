import { expect, test } from "vitest";

// Every module of the UI and every test, as text, by its path relative to this file.
const sources = import.meta.glob<string>(["../src/**/*.{ts,tsx}", "./**/*.{ts,tsx}"], {
  query: "?raw",
  import: "default",
  eager: true,
});

/** Whether `source` imports the npm package three or one of its entries ("three/…"). */
function importsThree(source: string): boolean {
  const specifier = String.raw`["']three(?:/[^"']*)?["']`;
  return new RegExp(
    String.raw`(?:\bfrom\s*|\bimport\s*\(?\s*|\brequire\s*\(\s*)${specifier}`,
  ).test(source);
}

test("outside the viewport no module imports three.js", () => {
  const importing = Object.entries(sources)
    .filter(([, source]) => importsThree(source))
    .map(([path]) => path);

  expect(importing.length).toBeGreaterThan(0);
  // The tests of the viewport's drawing table, its scene and the AI preview (#596) build or read
  // three.js objects.
  const tests = ["./preview-drawers.test.ts", "./proposed.test.ts", "./viewport.test.ts"];
  const allowed = (path: string) => path.startsWith("../src/viewport/") || tests.includes(path);
  expect(importing.filter((path) => !allowed(path))).toEqual([]);
});
