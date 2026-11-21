import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ErrorMessage, ModelBranch, Result } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { findBranchButton, gitPanel } from "./branchSupport";
import { findToolButton } from "./shellButtons";

// Das Remote (#405): Ohne Remote zeigt das Panel Git den Abschnitt „Mit Remote verbinden“ mit
// dem Feld Adresse, und Fetch und Push in der Kopfzeile des Verlaufs sind ausgegraut, mit dem
// Grund im Tooltip. Verbunden zeigt es die Adresse; Push bringt die Commits ins Remote, Fetch
// holt neue, die am Branch-Knopf als ↑/↓ und im Verlauf als origin/main stehen. Während eines
// Aufrufs sind beide gesperrt, mit Fortschritt; Ablehnungen stehen als Meldung im Panel.

const FOLDER = "C:\\Projekte\\Musterhaus";
const ADDRESS = "https://github.com/erika/musterhaus.git";

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(): MockBackendClient {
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

/** Opens Musterhaus from the start screen. */
async function open(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
}

/** The icon `name` (Fetch, Push, Aktualisieren) in the head of the history. */
function historyAction(name: string): HTMLElement {
  const history = within(gitPanel()).getByRole("region", { name: "Verlauf" });
  return within(history).getByRole("button", { name });
}

/** „Mit Remote verbinden“ with `address`; waits until the panel shows it. */
async function connect(address: string): Promise<void> {
  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
    target: { value: address },
  });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
  await within(gitPanel()).findByText(address);
}

/** A Model Commit of a higher wall-001, then „Aktualisieren“, as after a commit in the panel. */
async function commitHigherWall(backend: MockBackendClient): Promise<void> {
  expect(
    (await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 3 }])).status,
  ).toBe("ok");
  expect((await backend.modelCommit("Höhere Wand", "")).status).toBe("ok");
  fireEvent.click(historyAction("Aktualisieren"));
}

test("ohne Remote: Abschnitt Mit Remote verbinden, Fetch und Push ausgegraut mit Grund", async () => {
  await open(musterhausBackend());

  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  expect(within(section).getByRole("textbox", { name: "Adresse" })).toHaveValue("");
  expect(within(section).getByRole("button", { name: "Verbinden" })).toBeDisabled();
  for (const name of ["Fetch", "Push"]) {
    const icon = historyAction(name);
    expect(icon).toHaveAttribute("aria-disabled", "true");
    expect(icon).toHaveAttribute("title", `${name}: Das Projekt ist mit keinem Remote verbunden.`);
  }
});

test("Verbinden zeigt die Adresse statt des Abschnitts, ein neuer Commit ist ↑1 bis zum Push", async () => {
  const backend = musterhausBackend();
  await open(backend);

  await connect(ADDRESS);

  expect(within(gitPanel()).queryByRole("region", { name: "Mit Remote verbinden" })).toBeNull();
  expect(historyAction("Push")).not.toHaveAttribute("aria-disabled");
  expect(historyAction("Fetch")).not.toHaveAttribute("aria-disabled");
  await commitHigherWall(backend);
  await waitFor(async () => expect(await findBranchButton()).toHaveAccessibleDescription("↑1"));

  fireEvent.click(historyAction("Push"));

  // Without ↑ and ↓ the button keeps only its tooltip as description.
  await waitFor(async () =>
    expect(await findBranchButton()).toHaveAccessibleDescription("Branch wechseln oder anlegen"),
  );
  expect(within(await findBranchButton()).queryByText(/↑|↓/)).toBeNull();
  expect(await findBranchButton()).toHaveAccessibleName("Aktueller Branch: main");
});

test("Fetch zeigt ↓1 am Branch-Knopf und origin/main am neuen Commit im Verlauf", async () => {
  const backend = musterhausBackend();
  await open(backend);
  await connect(ADDRESS);
  backend.commitOnRemote(ADDRESS, "main", "Wand von Max", "Max Muster");

  fireEvent.click(historyAction("Fetch"));

  await waitFor(async () => expect(await findBranchButton()).toHaveAccessibleDescription("↓1"));
  const history = within(gitPanel()).getByRole("list", { name: "Verlauf" });
  const theirs = (await within(history).findByRole("button", { name: "Wand von Max" })).closest(
    "li",
  )!;
  expect(within(theirs).getByText("origin/main")).toBeInTheDocument();
  expect(within(theirs).queryByText("main")).toBeNull();
});

test("ein abgelehnter Push sagt, dass erst Pull nötig ist", async () => {
  const backend = musterhausBackend();
  await open(backend);
  await connect(ADDRESS);
  backend.commitOnRemote(ADDRESS, "main", "Wand von Max", "Max Muster");
  await commitHigherWall(backend);

  fireEvent.click(historyAction("Push"));

  expect(await within(gitPanel()).findByRole("alert")).toHaveTextContent(
    "Auf GitHub gibt es neuere Commits. Erst Pull, dann Push.",
  );
});

test("ohne Netz meldet Fetch „Keine Verbindung zu GitHub“, und das Projekt geht weiter", async () => {
  const backend = musterhausBackend();
  await open(backend);
  await connect(ADDRESS);
  backend.setOffline(true);

  fireEvent.click(historyAction("Fetch"));

  expect(await within(gitPanel()).findByRole("alert")).toHaveTextContent(
    "Keine Verbindung zu GitHub",
  );
  expect(await findToolButton("Wand")).not.toHaveAttribute("aria-disabled");
});

test("während Push sind Fetch und Push gesperrt, mit Fortschritt", async () => {
  const backend = musterhausBackend();
  await open(backend);
  await connect(ADDRESS);
  let finish: (result: Result<ModelBranch[], ErrorMessage>) => void = () => {};
  const pushing = vi
    .spyOn(backend, "pushRemote")
    .mockReturnValue(new Promise((resolve) => (finish = resolve)));

  fireEvent.click(historyAction("Push"));

  expect(await within(gitPanel()).findByRole("status")).toHaveTextContent("Push läuft…");
  expect(historyAction("Fetch")).toHaveAttribute("aria-disabled", "true");
  expect(historyAction("Push")).toHaveAttribute("aria-disabled", "true");
  fireEvent.click(historyAction("Push"));
  expect(pushing).toHaveBeenCalledTimes(1);

  finish({ status: "ok", data: [] });

  await waitFor(() => expect(within(gitPanel()).queryByRole("status")).toBeNull());
  expect(historyAction("Fetch")).not.toHaveAttribute("aria-disabled");
});

test("Verbinden mit einem Remote außer Reichweite zeigt die Meldung und bleibt ohne Remote", async () => {
  const backend = musterhausBackend();
  await open(backend);
  backend.setOffline(true);
  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
    target: { value: ADDRESS },
  });

  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));

  expect(await within(gitPanel()).findByRole("alert")).toHaveTextContent(
    "Keine Verbindung zu GitHub",
  );
  expect(within(gitPanel()).getByRole("region", { name: "Mit Remote verbinden" })).toBeInTheDocument();
  expect(await backend.remote()).toEqual({ status: "ok", data: null });
});
