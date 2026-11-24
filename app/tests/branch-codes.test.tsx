import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import {
  branchMenu,
  branchOption,
  createBranch,
  findBranchButton,
  listedBranches,
  newBranchButton,
  switchToBranch,
} from "./branchSupport";
import { findToolButton } from "./shellButtons";

// Branch Codes (#455): the dialog „Neuer Branch“ has a field „Kürzel“ with the code the core
// suggests, which follows the name until the field is changed by hand; the message of the core
// stands under the field and „Anlegen“ is grey as long as the code does not fit. The list of the
// branches shows the code grey behind the name, and „Kürzel ändern…“ in the context menu of the
// current branch changes it.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

function backendWithMusterhaus(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await findBranchButton();
}

/** The dialog „Neuer Branch“, opened. */
async function newBranchDialog(): Promise<HTMLElement> {
  fireEvent.click(newBranchButton());
  return screen.findByRole("dialog", { name: "Neuer Branch" });
}

function nameField(dialog: HTMLElement): HTMLElement {
  return within(dialog).getByRole("textbox", { name: "Name" });
}

function codeField(dialog: HTMLElement): HTMLElement {
  return within(dialog).getByRole("textbox", { name: "Kürzel" });
}

test("the code in the dialog follows the name until the field is changed by hand", async () => {
  await openPlan(backendWithMusterhaus());
  const dialog = await newBranchDialog();

  fireEvent.change(nameField(dialog), { target: { value: "dach-variante" } });
  await waitFor(() => expect(codeField(dialog)).toHaveValue("DV"));
  fireEvent.change(nameField(dialog), { target: { value: "dachvariante" } });
  await waitFor(() => expect(codeField(dialog)).toHaveValue("DA"));

  fireEvent.change(codeField(dialog), { target: { value: "XY" } });
  fireEvent.change(nameField(dialog), { target: { value: "dach-variante" } });

  await waitFor(() =>
    expect(within(dialog).getByRole("button", { name: "Anlegen" })).toBeEnabled(),
  );
  expect(codeField(dialog)).toHaveValue("XY");
});

test("a code of the wrong form or of another branch stands refused under the field and keeps „Anlegen“ grey", async () => {
  const backend = backendWithMusterhaus();
  await openPlan(backend);
  await createBranch("dach-variante");
  await switchToBranch("main");
  const dialog = await newBranchDialog();
  fireEvent.change(nameField(dialog), { target: { value: "keller" } });
  const create = within(dialog).getByRole("button", { name: "Anlegen" });
  await waitFor(() => expect(create).toBeEnabled());

  fireEvent.change(codeField(dialog), { target: { value: "dv" } });
  expect(await within(dialog).findByRole("status")).toHaveTextContent(
    "Das Kürzel „dv“ ist ungültig: erlaubt sind 1 bis 4 Zeichen, Großbuchstaben und Ziffern, mit einem Buchstaben am Anfang.",
  );
  expect(create).toBeDisabled();

  fireEvent.change(codeField(dialog), { target: { value: "DV" } });
  await waitFor(() =>
    expect(within(dialog).getByRole("status")).toHaveTextContent(
      "Das Kürzel „DV“ hat schon der Branch „dach-variante“.",
    ),
  );
  expect(create).toBeDisabled();

  fireEvent.change(codeField(dialog), { target: { value: "KE" } });
  await waitFor(() => expect(create).toBeEnabled());
  expect(within(dialog).queryByRole("status")).toBeNull();
});

test("a taken suggestion gets a digit, and „Anlegen“ gives the core the name and the code", async () => {
  const backend = backendWithMusterhaus();
  await openPlan(backend);
  await createBranch("dach-variante");
  await switchToBranch("main");
  const create = vi.spyOn(backend, "createBranch");
  const dialog = await newBranchDialog();

  fireEvent.change(nameField(dialog), { target: { value: "dritte-variante" } });
  await waitFor(() => expect(codeField(dialog)).toHaveValue("DV2"));
  const button = within(dialog).getByRole("button", { name: "Anlegen" });
  await waitFor(() => expect(button).toBeEnabled());
  fireEvent.click(button);

  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(create).toHaveBeenCalledExactlyOnceWith("dritte-variante", "DV2");
});

test("the list shows the code grey behind the name, and `main` has none", async () => {
  await openPlan(backendWithMusterhaus());
  await createBranch("dach-variante");

  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["dach-variante (aktuell)", "main"]),
  );
  const option = await branchOption("dach-variante");
  expect(option.querySelector(".git-branch-code")).toHaveTextContent("DV");
  expect((await branchOption("main")).querySelector(".git-branch-code")).toBeNull();
});

test("„Kürzel ändern…“ of the current branch changes its code; it is grey for `main` and for another branch", async () => {
  const backend = backendWithMusterhaus();
  await openPlan(backend);
  await createBranch("dach-variante");
  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["dach-variante (aktuell)", "main"]),
  );
  fireEvent.contextMenu(await branchOption("main"));
  expect(await screen.findByRole("menuitem", { name: "Kürzel ändern…" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  fireEvent.keyDown(document.body, { key: "Escape" });

  await branchMenu("dach-variante", "Kürzel ändern…");
  const dialog = await screen.findByRole("dialog", { name: "Kürzel ändern" });
  const field = within(dialog).getByRole("textbox", { name: "Kürzel" });
  expect(field).toHaveValue("DV");
  const change = within(dialog).getByRole("button", { name: "Ändern" });
  expect(change).toBeDisabled();

  fireEvent.change(field, { target: { value: "DX" } });
  await waitFor(() => expect(change).toBeEnabled());
  fireEvent.click(change);

  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  await waitFor(async () => {
    const option = await branchOption("dach-variante");
    expect(option.querySelector(".git-branch-code")).toHaveTextContent("DX");
  });
});
