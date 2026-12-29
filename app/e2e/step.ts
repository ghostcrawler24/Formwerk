import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

/** Where a failed step leaves what the window showed; `target/` is not in the repository. */
const FAILURES = fileURLToPath(new URL("../../target/e2e-failures/", import.meta.url));

/** The window of the app running now, for the record of a failed step (`null` without one). */
let window: (() => WebdriverIO.Browser | null) | undefined;

/** Hands the steps the window they record when one fails; `bindDemo` calls it. */
export function recordFailuresOf(current: () => WebdriverIO.Browser | null): void {
  window = current;
}

/** Runs one step of a demo; a failure names the step and the record of the window. */
export async function step(name: string, run: () => Promise<void>): Promise<void> {
  try {
    await run();
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    const record = await recordFailure();
    throw new Error(`Step „${name}“ failed: ${reason}${record}`, { cause: error });
  }
  console.log(`✓ ${name}`);
}

/**
 * Leaves a screenshot and the document of the window in {@link FAILURES} and says where. It
 * never throws: the failure of the step counts, not that of its record.
 */
async function recordFailure(): Promise<string> {
  const browser = window?.() ?? null;
  if (browser === null) {
    return "";
  }
  const file = path.join(FAILURES, new Date().toISOString().replace(/[:.]/g, "-"));
  try {
    mkdirSync(FAILURES, { recursive: true });
    writeFileSync(`${file}.html`, `<!-- ${await browser.getUrl()} -->\n${await browser.getPageSource()}`);
    await browser.saveScreenshot(`${file}.png`);
    return ` (window: ${file}.png and .html)`;
  } catch (error) {
    return ` (the window could not be recorded: ${error instanceof Error ? error.message : String(error)})`;
  }
}
