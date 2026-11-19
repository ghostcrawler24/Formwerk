import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect } from "vitest";

// The branch button of the panel Git and its list (#376), for every test that switches,
// creates, merges or deletes a branch through the UI.

/** The name of the entry „Neuer Branch…“ at the top of the list. */
export const NEW_BRANCH = "Neuer Branch…";

/** The panel Git. */
export function gitPanel(): HTMLElement {
  return screen.getByRole("region", { name: "Git" });
}

/** The branch button at the top of the panel Git, once the branches are loaded. */
export function findBranchButton(): Promise<HTMLElement> {
  return within(gitPanel()).findByRole("button", { name: /^Aktueller Branch: / });
}

/** Waits until the branch button names `name` as the current branch. */
export async function expectCurrentBranch(name: string): Promise<void> {
  await waitFor(async () =>
    expect(await findBranchButton()).toHaveAccessibleName(`Aktueller Branch: ${name}`),
  );
}

/** The list of the branch button, folded out if it is not yet. */
export async function openBranchList(): Promise<HTMLElement> {
  const button = await findBranchButton();
  if (button.getAttribute("aria-expanded") !== "true") {
    fireEvent.click(button);
  }
  return within(gitPanel()).findByRole("listbox", { name: "Branches" });
}

/** The branches of the list by name, the current one with „ (aktuell)“, without „Neuer Branch…“. */
export async function listedBranches(): Promise<string[]> {
  const list = await openBranchList();
  return within(list)
    .getAllByRole("option")
    .filter((option) => option.textContent !== NEW_BRANCH)
    .map((option) =>
      option.getAttribute("aria-current") === "true"
        ? `${option.textContent} (aktuell)`
        : (option.textContent ?? ""),
    );
}

/** A click on the branch `name` in the list: the switch to it. */
export async function switchToBranch(name: string): Promise<void> {
  const list = await openBranchList();
  fireEvent.click(await within(list).findByRole("option", { name }));
}

/** The entry `item` of the context menu of the branch `branch` in the list. */
export async function branchMenu(branch: string, item: string): Promise<void> {
  fireEvent.contextMenu(await branchOption(branch));
  fireEvent.click(await screen.findByRole("menuitem", { name: item }));
}

/** The option of the branch `name` in the list, folded out. */
export async function branchOption(name: string): Promise<HTMLElement> {
  const list = await openBranchList();
  return within(list).findByRole("option", { name });
}

/** „Neuer Branch…“ in the list with `name` and „Anlegen“; returns the dialog. */
export async function createBranch(name: string): Promise<HTMLElement> {
  const list = await openBranchList();
  fireEvent.click(within(list).getByRole("option", { name: NEW_BRANCH }));
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: name },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  return dialog;
}
