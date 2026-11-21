import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ComponentEntry } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import type { MockGithubState } from "../src/backend/mock/Github";
import { viewportContent } from "../src/viewport";
import { gitPanel } from "./branchSupport";
import { findToolButton } from "./shellButtons";

// Der Tab Issues (#411): Nur mit einem Remote auf GitHub steht links neben Git ein Tab Issues
// mit den Issues des Repositorys, offen oder geschlossen, mit Nummer, Titel, Autor und Labels.
// Aufgeklappt zeigt ein Issue Text und Kommentare und „Auf GitHub öffnen“. `#wall-001` ist ein
// Link, der die Wand auswählt; ein Bauteil, das es im Modell nicht gibt, ist erkennbar und
// sagt beim Klick, dass es fehlt; `#12` ist ein Issue, kein Bauteil, und springt zu ihm.

const FOLDER = "C:\\Projekte\\Musterhaus";
const ADDRESS = "https://github.com/octocat/musterhaus.git";

const COMPONENTS: ComponentEntry[] = [
  { id: "wall-001", objectType: "wall", storeyId: "storey-ground" },
  { id: "wall-002", objectType: "wall", storeyId: "storey-ground" },
];

/** GitHub with the issues #13 (open, with a comment) and #12 (closed), signed in. */
const GITHUB: MockGithubState = {
  signedIn: true,
  issues: {
    [ADDRESS]: [
      {
        number: 13,
        title: "#wall-001 zu dünn",
        body: "Die Wand #wall-001 trägt die Decke, siehe #12. Auch #wall-009?",
        author: "octocat",
        labels: ["Mangel"],
        comments: [{ author: "baumeister", body: "Besser 24 cm wie #wall-002." }],
      },
      { number: 12, title: "Dach dämmen", open: false, author: "baumeister" },
    ],
  },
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

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss. */
async function open(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** „Mit Remote verbinden“ with `address` in the panel Git; waits until the panel shows it (on GitHub by its name). */
async function connect(address: string): Promise<void> {
  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
    target: { value: address },
  });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
  // On GitHub the panel shows the name of the repository as a link (#410), else the address.
  const name = /^https:\/\/github\.com\/(.+?)(?:\.git)?$/.exec(address)?.[1];
  await within(gitPanel()).findByText(name ?? address);
}

/** Chooses the tab Issues and returns its panel once the issues are loaded. */
async function issuesPanel(): Promise<HTMLElement> {
  fireEvent.click(await screen.findByRole("tab", { name: "Issues" }));
  const panel = screen.getByRole("region", { name: "Issues" });
  await within(panel).findByRole("list", { name: "Issues" });
  return panel;
}

/** The issues listed, each as its text. */
function listed(panel: HTMLElement): string[] {
  const list = within(panel).getByRole("list", { name: "Issues" });
  return within(list)
    .queryAllByRole("listitem")
    .filter((item) => item.parentElement === list)
    .map((item) => item.textContent ?? "");
}

/** The issue `number` in the list. */
function issueItem(panel: HTMLElement, number: number): HTMLElement {
  const toggle = within(panel).getByRole("button", { name: `Issue #${number}` });
  return toggle.closest("li") as HTMLElement;
}

test("nur mit einem Remote auf GitHub gibt es den Tab Issues, mit den offenen Issues und umschaltbar zu den geschlossenen", async () => {
  await open(musterhausBackend());
  await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  expect(screen.queryByRole("tab", { name: "Issues" })).toBeNull();

  await connect(ADDRESS);
  const panel = await issuesPanel();

  expect(listed(panel)).toEqual([expect.stringMatching(/#13.*#wall-001 zu dünn.*octocat.*Mangel/)]);
  expect(within(panel).getByRole("button", { name: "Offen" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  fireEvent.click(within(panel).getByRole("button", { name: "Geschlossen" }));
  expect(listed(panel)).toEqual([expect.stringMatching(/#12.*Dach dämmen.*baumeister/)]);
});

test("ein Remote, das nicht auf GitHub liegt, hat keinen Tab Issues", async () => {
  await open(musterhausBackend());

  await connect("C:\\Remotes\\musterhaus.git");

  expect(screen.queryByRole("tab", { name: "Issues" })).toBeNull();
});

test("ein Klick auf #wall-001 wählt die Wand aus, ein fehlendes Bauteil sagt beim Klick, dass es fehlt, #12 ist kein Bauteil", async () => {
  const plan = await open(musterhausBackend());
  await connect(ADDRESS);
  const panel = await issuesPanel();

  fireEvent.click(within(issueItem(panel, 13)).getByRole("button", { name: "#wall-001" }));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));

  fireEvent.click(within(panel).getByRole("button", { name: "Issue #13" }));
  const missing = await within(issueItem(panel, 13)).findByRole("button", { name: "#wall-009" });
  expect(missing).toHaveClass("ai-ref-unknown");
  fireEvent.click(missing);
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Das Bauteil „wall-009“ gibt es im aktuellen Stand des Modells nicht.",
  );
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  const issue = within(issueItem(panel, 13)).getByRole("button", { name: "#12" });
  expect(issue).not.toHaveClass("ai-ref-unknown");
});

test("ein Issue-Verweis springt zu diesem Issue, eine unbekannte Nummer bleibt Text", async () => {
  const github: MockGithubState = {
    ...GITHUB,
    issues: {
      [ADDRESS]: [
        { number: 13, title: "Wand zu dünn", body: "Siehe #12, nicht #99." },
        { number: 12, title: "Dach dämmen", open: false, author: "baumeister" },
      ],
    },
  };
  await open(musterhausBackend(github));
  await connect(ADDRESS);
  const panel = await issuesPanel();
  fireEvent.click(within(panel).getByRole("button", { name: "Issue #13" }));

  const unknown = await within(issueItem(panel, 13)).findByText("#99");
  expect(unknown.tagName).not.toBe("BUTTON");
  fireEvent.click(within(issueItem(panel, 13)).getByRole("button", { name: "#12" }));

  expect(within(panel).getByRole("button", { name: "Geschlossen" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  expect(await within(panel).findByRole("button", { name: "Issue #12" })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
});

test("aufgeklappt zeigt ein Issue Text und Kommentare mit Links, und Auf GitHub öffnen öffnet seine Seite", async () => {
  const backend = musterhausBackend();
  const plan = await open(backend);
  await connect(ADDRESS);
  const panel = await issuesPanel();

  const toggle = within(panel).getByRole("button", { name: "Issue #13" });
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  fireEvent.click(toggle);

  expect(toggle).toHaveAttribute("aria-expanded", "true");
  const item = issueItem(panel, 13);
  expect(within(item).getByText(/trägt die Decke/)).toBeInTheDocument();
  const comments = await within(item).findByRole("list", { name: "Kommentare" });
  expect(comments).toHaveTextContent(/baumeister.*Besser 24 cm wie #wall-002\./);
  fireEvent.click(within(comments).getByRole("button", { name: "#wall-002" }));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]));

  fireEvent.click(within(item).getByRole("button", { name: "Auf GitHub öffnen" }));
  await waitFor(() =>
    expect(backend.openedGithubPages()).toEqual([
      "https://github.com/octocat/musterhaus/issues/13",
    ]),
  );
});

test("Neu laden zeigt ein Issue, das inzwischen auf GitHub angelegt wurde", async () => {
  const backend = musterhausBackend();
  await open(backend);
  await connect(ADDRESS);
  const panel = await issuesPanel();

  backend.openGithubIssue(ADDRESS, { number: 14, title: "Fenster #window-001 fehlt" });
  fireEvent.click(within(panel).getByRole("button", { name: "Neu laden" }));

  await waitFor(() =>
    expect(listed(panel)).toEqual([
      expect.stringContaining("Fenster #window-001 fehlt"),
      expect.stringContaining("#wall-001 zu dünn"),
    ]),
  );
});

test("abgemeldet sagt der Tab Issues, dass man sich bei GitHub anmelden muss", async () => {
  await open(musterhausBackend({ ...GITHUB, signedIn: false }));
  await connect(ADDRESS);

  fireEvent.click(await screen.findByRole("tab", { name: "Issues" }));
  const panel = screen.getByRole("region", { name: "Issues" });

  expect(await within(panel).findByRole("alert")).toHaveTextContent(
    "Melde dich zuerst bei GitHub an.",
  );
});
