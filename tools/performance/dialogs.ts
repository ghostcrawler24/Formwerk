/**
 * The dialogs the app may show by itself after opening a project, by their titles, with the
 * button that closes them without a change to the project.
 */
const KNOWN_DIALOGS: Readonly<Record<string, string>> = {
  // The question of the ID migration (#465), for a branch from before the ID system with
  // Working Changes; the branch then stays in the old format.
  "Du hast Änderungen, die nicht committet sind": "Abbrechen",
};

/**
 * Closes the dialog the app shows, if it is a known one, and says so for the reader of the
 * measurement; `null` without a dialog. It fails with the title of an unknown one.
 */
export async function closeDialog(browser: WebdriverIO.Browser): Promise<string | null> {
  const title = await browser.execute(
    () => document.querySelector("dialog[open] .dialog-title")?.textContent ?? null,
  );
  if (title === null) {
    return null;
  }
  const button = KNOWN_DIALOGS[title];
  if (button === undefined) {
    throw new Error(`Unbekannter Dialog „${title}“`);
  }
  const dialog = browser.$("dialog[open]");
  await dialog.$(`button=${button}`).click();
  await dialog.waitForExist({ reverse: true });
  return `Dialog „${title}“ nach dem Öffnen mit „${button}“ geschlossen`;
}
