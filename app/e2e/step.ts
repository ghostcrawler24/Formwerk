/** Runs one step of a demo; a failure names the step. */
export async function step(name: string, run: () => Promise<void>): Promise<void> {
  try {
    await run();
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    throw new Error(`Step „${name}“ failed: ${reason}`, { cause: error });
  }
  console.log(`✓ ${name}`);
}
