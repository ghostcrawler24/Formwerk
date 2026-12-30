/**
 * Compares two series of pictures of the floor plan, or two pictures, on the command line and
 * ends with 1 if one does not pass, see `pictures.ts` and app/README.md, „Bilder vergleichen“.
 */

import { parseArgs } from "node:util";

import { CHANNEL_LIMIT, compareSeries, SHARE_LIMIT } from "./pictures.ts";

const percent = (share: number, digits: number) =>
  `${(share * 100).toFixed(digits).replace(".", ",")} %`;

try {
  const { positionals, values } = parseArgs({
    allowPositionals: true,
    options: { differences: { type: "string" } },
  });
  const [before, after, ...more] = positionals;
  if (before === undefined || after === undefined || more.length > 0) {
    throw new Error("Aufruf: compare-pictures.ts <vorher> <nachher> [--differences <Ordner>]");
  }
  const compared = compareSeries(before, after, values.differences);
  console.log("| Bild | Abweichung | Ergebnis |\n| --- | --- | --- |");
  for (const { name, share, failure } of compared) {
    console.log(`| ${name} | ${share === null ? "–" : percent(share, 3)} | ${failure ?? "in der Grenze"} |`);
  }
  const failed = compared.filter(({ failure }) => failure !== null).length;
  console.log(
    `\n${compared.length - failed} von ${compared.length} Bildern bestehen ` +
      `(höchstens ${percent(SHARE_LIMIT, 1)} der Pixel weichen um mehr als ${CHANNEL_LIMIT}/255 ab).`,
  );
  process.exitCode = failed > 0 ? 1 : 0;
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = 1;
}
