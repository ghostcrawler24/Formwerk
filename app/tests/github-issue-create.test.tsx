import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ComponentEntry } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import type { MockGithubState } from "../src/backend/mock/Github";
import { gitPanel } from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Ein Issue anlegen (#412, Seam C): Im Tab Issues öffnet „Neues Issue“ einen Dialog mit Titel
// und Text; im Text liefert `@` nur Bauteile, die ausgewählten stehen schon darin. „Issue…“ im
// Kontextmenü eines Bauteils öffnet denselben Dialog mit diesem Bauteil. „Anlegen“ (ohne Titel
// gesperrt) schickt beides an GitHub und zeigt das neue Issue in der Liste; Fehler von GitHub
// stehen als Meldung im Dialog.

const FOLDER = "C:\\Projekte\\Musterhaus";
const ADDRESS = "https://github.com/octocat/musterhaus.git";

const COMPONENTS: ComponentEntry[] = [
  { id: "wall-001", objectType: "wall", storeyId: "storey-ground" },
  { id: "wall-002", objectType: "wall", storeyId: "storey-ground" },
];

const ON_WALL_001: Metres = { x: 2, y: -0.04 };
const ON_WALL_002: Metres = { x: 2, y: 2.96 };
const CENTRE: Metres = { x: 2, y: 1.5 };

/** GitHub with the closed issue #12, signed in. */
const GITHUB: MockGithubState = {
  signedIn: true,
  issues: { [ADDRESS]: [{ number: 12, title: "Dach dämmen", open: false }] },
};

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(github: MockGithubState = GITHUB): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project, components: COMPONENTS } },
    github,
  });
}

/** Opens Musterhaus, connects it to GitHub; returns the plan and the panel Issues. */
async function openIssues(
  backend: MockBackendClient,
): Promise<{ plan: HTMLElement; panel: HTMLElement }> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
    target: { value: ADDRESS },
  });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
  // On GitHub the panel shows the name of the repository as a link (#410), not the address.
  await within(gitPanel()).findByText("octocat/musterhaus");
  fireEvent.click(await screen.findByRole("tab", { name: "Issues" }));
  const panel = screen.getByRole("region", { name: "Issues" });
  await within(panel).findByRole("list", { name: "Issues" });
  return { plan, panel };
}

function newIssueDialog(): Promise<HTMLElement> {
  return screen.findByRole("dialog", { name: "Neues Issue" });
}

function textField(dialog: HTMLElement): HTMLTextAreaElement {
  return within(dialog).getByRole("textbox", { name: "Text" }) as HTMLTextAreaElement;
}

test("„Neues Issue“ legt Titel und Text auf GitHub an und zeigt das neue Issue als erstes in der Liste", async () => {
  const backend = musterhausBackend();
  const create = vi.spyOn(backend, "createGithubIssue");
  const { plan, panel } = await openIssues(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, CENTRE));

  fireEvent.click(within(panel).getByRole("button", { name: "Neues Issue" }));
  const dialog = await newIssueDialog();
  // The selected components stand in the text already.
  expect(textField(dialog).value).toBe("#wall-001");
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Titel" }), {
    target: { value: "Wand zu dünn" },
  });
  fireEvent.change(textField(dialog), { target: { value: "#wall-001 trägt zu wenig" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Neues Issue" })).toBeNull());
  expect(create).toHaveBeenCalledExactlyOnceWith("Wand zu dünn", "#wall-001 trägt zu wenig");
  // It is open, so it stands in the list of the open issues.
  const list = within(panel).getByRole("list", { name: "Issues" });
  await waitFor(() => expect(within(list).getByRole("button", { name: "Issue #13" })).toBeVisible());
  expect(within(list).getAllByRole("listitem")[0]).toHaveTextContent("Wand zu dünn");
});

test("ohne Titel ist „Anlegen“ gesperrt", async () => {
  const backend = musterhausBackend();
  const create = vi.spyOn(backend, "createGithubIssue");
  const { panel } = await openIssues(backend);

  fireEvent.click(within(panel).getByRole("button", { name: "Neues Issue" }));
  const dialog = await newIssueDialog();
  const title = within(dialog).getByRole("textbox", { name: "Titel" });
  expect(within(dialog).getByRole("button", { name: "Anlegen" })).toBeDisabled();
  fireEvent.change(title, { target: { value: "   " } });
  expect(within(dialog).getByRole("button", { name: "Anlegen" })).toBeDisabled();
  fireEvent.change(title, { target: { value: "Titel" } });
  expect(within(dialog).getByRole("button", { name: "Anlegen" })).toBeEnabled();
  expect(create).not.toHaveBeenCalled();
});

test("@ im Text schlägt nur Bauteile vor und setzt #<id> ein", async () => {
  const { panel } = await openIssues(musterhausBackend());
  fireEvent.click(within(panel).getByRole("button", { name: "Neues Issue" }));
  const dialog = await newIssueDialog();
  const field = textField(dialog);

  fireEvent.change(field, { target: { value: "Prüfen: @wall-00", selectionStart: 16 } });
  const list = await within(dialog).findByRole("listbox", { name: "Vorschläge für Referenzen" });
  const options = within(list).getAllByRole("option");
  expect(options.map((option) => option.textContent)).toEqual([
    expect.stringContaining("#wall-001"),
    expect.stringContaining("#wall-002"),
  ]);
  fireEvent.click(options[1]);
  expect(field.value).toBe("Prüfen: #wall-002 ");

  fireEvent.change(field, { target: { value: "@storey", selectionStart: 7 } });
  expect(within(dialog).queryByRole("listbox")).toBeNull();
});

test("„Issue…“ im Kontextmenü eines Bauteils öffnet den Dialog mit diesem Bauteil", async () => {
  const backend = musterhausBackend();
  const create = vi.spyOn(backend, "createGithubIssue");
  const { plan } = await openIssues(backend);

  fireEvent.contextMenu(plan, { button: 2, ...clientPoint(plan, ON_WALL_002, CENTRE) });
  const menu = await screen.findByRole("menu");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Issue…" }));
  const dialog = await newIssueDialog();

  expect(textField(dialog).value).toBe("#wall-002");
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Titel" }), {
    target: { value: "Höhe prüfen" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(create).toHaveBeenCalledExactlyOnceWith("Höhe prüfen", "#wall-002"));
  const panel = screen.getByRole("region", { name: "Issues" });
  await within(panel).findByRole("button", { name: "Issue #13" });
});

test("ein Fehler von GitHub steht als Meldung im Dialog, der offen bleibt", async () => {
  const backend = musterhausBackend();
  vi.spyOn(backend, "createGithubIssue").mockResolvedValue({
    status: "error",
    error: { message: "GitHub hat die Anfrage abgelehnt: Validation Failed" },
  });
  const { panel } = await openIssues(backend);
  fireEvent.click(within(panel).getByRole("button", { name: "Neues Issue" }));
  const dialog = await newIssueDialog();
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Titel" }), {
    target: { value: "Titel" },
  });

  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "GitHub hat die Anfrage abgelehnt: Validation Failed",
  );
  expect(within(dialog).getByRole("button", { name: "Anlegen" })).toBeEnabled();
});
