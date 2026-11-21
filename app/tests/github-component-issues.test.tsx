import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ComponentEntry } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import type { MockGithubState } from "../src/backend/mock/Github";
import { gitPanel } from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Issues am Bauteil (#413): Mit genau einem ausgewählten Bauteil zeigt die Infobox eine Zeile
// „Issues“ mit den Issues, die es erwähnen, offene zuerst, geschlossene erkennbar; ohne Issues
// fehlt die Zeile. Ein Klick springt in den Tab Issues zum Issue.

const FOLDER = "C:\\Projekte\\Musterhaus";
const ADDRESS = "https://github.com/octocat/musterhaus.git";

const COMPONENTS: ComponentEntry[] = [
  { id: "wall-001", objectType: "wall", storeyId: "storey-ground" },
  { id: "wall-002", objectType: "wall", storeyId: "storey-ground" },
];

/** GitHub with #15 (closed) and #13 (open) about wall-001, and #12 (closed) about the roof. */
const GITHUB: MockGithubState = {
  signedIn: true,
  issues: {
    [ADDRESS]: [
      { number: 15, title: "Fenster an #wall-001 versetzt", open: false },
      { number: 13, title: "#wall-001 zu dünn", body: "Siehe #12." },
      { number: 12, title: "Dach dämmen", open: false },
    ],
  },
};

/** On the walls, about 0.7 m left of their middles, where no snap point lies. */
const ON_WALL_001: Metres = { x: 1.325, y: 0 };
const ON_WALL_002: Metres = { x: 1.325, y: 3 };

/** The middle of the view: the middle of the walls. */
const CENTRE: Metres = { x: 2, y: 1.5 };

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(): MockBackendClient {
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
    github: GITHUB,
  });
}

/**
 * Opens Musterhaus, connects it with the repository on GitHub and waits until the tab Issues
 * has read the issues; returns the plan of the Erdgeschoss.
 */
async function openConnected(): Promise<HTMLElement> {
  render(<App backend={musterhausBackend()} />);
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
  const panel = await screen.findByRole("region", { name: "Issues", hidden: true });
  await within(panel).findByRole("list", { name: "Issues", hidden: true });
  return plan;
}

function select(plan: HTMLElement, point: Metres): void {
  fireEvent.click(plan, clientPoint(plan, point, CENTRE));
}

/** The infobox in the topbar. */
function infobox(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
}

test("die Infobox einer ausgewählten Wand zeigt die Issues, die sie erwähnen, offene zuerst und geschlossene erkennbar; ohne Issues fehlt die Zeile", async () => {
  const plan = await openConnected();

  select(plan, ON_WALL_001);

  const row = await within(infobox()).findByRole("group", { name: "Issues" });
  const links = within(row).getAllByRole("button");
  expect(links.map((link) => link.getAttribute("aria-label") ?? link.textContent)).toEqual([
    "#13 #wall-001 zu dünn",
    "#15 Fenster an #wall-001 versetzt (geschlossen)",
  ]);
  expect(links[0]).not.toHaveClass("infobox-link-faded");
  expect(links[1]).toHaveClass("infobox-link-faded");

  select(plan, ON_WALL_002);
  await waitFor(() => expect(within(infobox()).queryByRole("group", { name: "Issues" })).toBeNull());
});

test("ein Klick auf ein Issue in der Infobox springt in den Tab Issues zum aufgeklappten Issue", async () => {
  const plan = await openConnected();
  expect(screen.getByRole("tab", { name: "Git" })).toHaveAttribute("aria-selected", "true");
  select(plan, ON_WALL_001);
  const row = await within(infobox()).findByRole("group", { name: "Issues" });

  fireEvent.click(within(row).getByRole("button", { name: /#15/ }));

  await waitFor(() =>
    expect(screen.getByRole("tab", { name: "Issues" })).toHaveAttribute("aria-selected", "true"),
  );
  const panel = screen.getByRole("region", { name: "Issues" });
  expect(within(panel).getByRole("button", { name: "Geschlossen" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  expect(within(panel).getByRole("button", { name: "Issue #15" })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
});
