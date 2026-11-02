import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import type { AiChatRecord, AiTestRun } from "../src/backend/bindings";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import type { MockAiProvider } from "../src/backend/MockAi";
import { findToolButton } from "./shellButtons";

/*
 * Testläufe im Verlauf (#297): Gespräche mit `testRun` (die ein Test des Koordinators ins
 * Archiv schreibt, #296) erscheinen im Verlauf nach Lauf gruppiert, mit Filter, mit den
 * früheren Ergebnissen desselben Auftrags beim Lesen und mit Löschen je Lauf.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const CLAUDE: MockAiProvider = {
  id: "claude",
  name: "Claude",
  models: [{ id: "claude-sonnet-5-5", name: "Claude Sonnet 5.5", images: true, pdfs: true }],
  modelsAsOf: "2026-10-24",
};

function run(
  id: string,
  task: string,
  category: string,
  success: boolean,
  selection: AiTestRun["selection"],
  comment?: string,
): AiTestRun {
  return {
    run: id,
    selection,
    task: { id: task, category, milestone: "M3.8" },
    variant: "heute",
    success,
    checks: [{ check: "Wand angelegt", met: success, found: success ? "wall-007" : "nichts" }],
    toolCalls: ["propose_change"],
    usage: { input: 100, output: 20, cost: 0.01 },
    ...(comment === undefined
      ? {}
      : { comment: { text: comment, usage: { input: 300, output: 80, cost: 0.002 } } }),
  };
}

const COMMENT = "**Fundorte**\n- Wandmaße: read_component mit wall-001, Feld thickness";

function conversation(
  id: string,
  started: string,
  text: string,
  testRun?: AiTestRun,
): AiChatRecord {
  return {
    id,
    started,
    provider: "claude",
    model: "claude-sonnet-5-5",
    lines: [
      { kind: "user", text, mode: "approval" },
      { kind: "ai", text: `Antwort auf ${text}` },
      ...(testRun === undefined
        ? []
        : [{ kind: "system" as const, ok: testRun.success, text: testRun.checks[0].check }]),
    ],
    ...(testRun === undefined ? {} : { testRun }),
  };
}

const MILESTONE = { milestone: "M3.8", ids: ["raum-4x5", "wand-zeichnen"] };
const BY_ID = { ids: ["raum-4x5"] };

function backendWithRuns(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    ai: {
      providers: [CLAUDE],
      chats: {
        [FOLDER]: [
          conversation(
            "20261101-100000-a1",
            "2026-11-01T10:00:00Z",
            "Zeichne einen Raum",
            run("lauf-1", "raum-4x5", "raum", false, MILESTONE, COMMENT),
          ),
          conversation(
            "20261101-100100-a2",
            "2026-11-01T10:01:00Z",
            "Zeichne eine Wand",
            run("lauf-1", "wand-zeichnen", "zeichnen", true, MILESTONE),
          ),
          conversation("20261101-110000-b1", "2026-11-01T11:00:00Z", "Hallo KI"),
          conversation(
            "20261102-090000-c1",
            "2026-11-02T09:00:00Z",
            "Zeichne einen Raum",
            run("lauf-2", "raum-4x5", "raum", true, BY_ID),
          ),
        ],
      },
    },
  });
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

async function openHistory(backend: MockBackendClient = backendWithRuns()) {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  fireEvent.click(within(chat()).getByRole("button", { name: "Verlauf" }));
  await within(chat()).findByRole("group", { name: "Filter" });
  return backend;
}

function filter(name: "Gespräche" | "Testläufe") {
  fireEvent.click(
    within(within(chat()).getByRole("group", { name: "Filter" })).getByRole("button", { name }),
  );
}

test("Testläufe groups the conversations by run with date, selection, model and k von m", async () => {
  await openHistory();

  filter("Testläufe");

  const runs = within(chat()).getByRole("list", { name: "Testläufe" });
  const groups = within(runs).getAllByRole("listitem", { name: /^Testlauf vom/ });
  expect(groups).toHaveLength(2);
  // The newest run first.
  expect(groups[0]).toHaveTextContent("02.11.2026");
  expect(groups[0]).toHaveTextContent("Aufträge: raum-4x5");
  expect(groups[0]).toHaveTextContent("claude-sonnet-5-5");
  expect(groups[0]).toHaveTextContent("1 von 1 erreicht");
  expect(groups[1]).toHaveTextContent("01.11.2026");
  expect(groups[1]).toHaveTextContent("Meilenstein M3.8");
  expect(groups[1]).toHaveTextContent("1 von 2 erreicht");
  const orders = within(groups[1]).getAllByRole("listitem");
  expect(orders).toHaveLength(2);
  expect(orders[0]).toHaveTextContent("raum-4x5");
  expect(orders[0]).toHaveTextContent("raum");
  expect(orders[0]).toHaveTextContent("✗");
  expect(orders[1]).toHaveTextContent("wand-zeichnen");
  expect(orders[1]).toHaveTextContent("✓");
  expect(within(chat()).queryByText("Hallo KI")).toBeNull();
});

test("Gespräche shows only the conversation of the user", async () => {
  await openHistory();

  filter("Testläufe");
  filter("Gespräche");

  const list = within(chat()).getByRole("list", { name: "Frühere Gespräche" });
  expect(within(list).getAllByRole("listitem")).toHaveLength(1);
  expect(list).toHaveTextContent("Hallo KI");
  expect(within(chat()).queryByRole("list", { name: "Testläufe" })).toBeNull();
});

test("a test conversation shows its order and lists the other runs of it; one opens it", async () => {
  await openHistory();
  filter("Testläufe");
  const runs = within(chat()).getByRole("list", { name: "Testläufe" });

  fireEvent.click(within(runs).getByRole("button", { name: "Testgespräch raum-4x5 vom 01.11.2026 lesen" }));

  const lines = await within(chat()).findByRole("list", { name: "Verlauf" });
  expect(lines).toHaveTextContent("Zeichne einen Raum");
  expect(lines).toHaveTextContent("Wand angelegt");
  expect(within(chat()).getByText(/Auftrag raum-4x5/)).toHaveTextContent("raum");
  expect(within(chat()).getByText(/Auftrag raum-4x5/)).toHaveTextContent("✗");
  expect(within(chat()).queryByRole("textbox", { name: "Nachricht an die KI" })).toBeNull();
  const others = within(chat()).getByRole("list", { name: "Frühere Ergebnisse dieses Auftrags" });
  const entries = within(others).getAllByRole("listitem");
  expect(entries).toHaveLength(1);
  expect(entries[0]).toHaveTextContent("02.11.2026");
  expect(entries[0]).toHaveTextContent("✓");

  fireEvent.click(within(others).getByRole("button", { name: "Lauf vom 02.11.2026 lesen" }));

  await waitFor(() =>
    expect(within(chat()).getByText(/Auftrag raum-4x5/)).toHaveTextContent("✓"),
  );
  const again = within(chat()).getByRole("list", { name: "Frühere Ergebnisse dieses Auftrags" });
  expect(within(again).getAllByRole("listitem")[0]).toHaveTextContent("01.11.2026");
  expect(within(again).getAllByRole("listitem")[0]).toHaveTextContent("✗");
});

test("deleting a run asks first and removes all its conversations", async () => {
  const backend = await openHistory();
  filter("Testläufe");
  const runs = within(chat()).getByRole("list", { name: "Testläufe" });

  fireEvent.click(within(runs).getByRole("button", { name: "Testlauf vom 01.11.2026 löschen" }));

  const question = within(runs).getByRole("group", { name: "Löschen bestätigen" });
  expect(question).toHaveTextContent("Testlauf vom 01.11.2026 mit 2 Gesprächen löschen?");
  fireEvent.click(within(question).getByRole("button", { name: "Abbrechen" }));
  expect(within(runs).getAllByRole("listitem", { name: /^Testlauf vom/ })).toHaveLength(2);

  fireEvent.click(within(runs).getByRole("button", { name: "Testlauf vom 01.11.2026 löschen" }));
  fireEvent.click(
    within(within(runs).getByRole("group", { name: "Löschen bestätigen" })).getByRole("button", {
      name: "Löschen",
    }),
  );

  await waitFor(() =>
    expect(within(runs).getAllByRole("listitem", { name: /^Testlauf vom/ })).toHaveLength(1),
  );
  const rest = await backend.aiChats();
  expect(rest.status === "ok" && rest.data.map((row) => row.id)).toEqual([
    "20261102-090000-c1",
    "20261101-110000-b1",
  ]);
});

test("a single test conversation can be deleted too", async () => {
  const backend = await openHistory();
  filter("Testläufe");
  const runs = within(chat()).getByRole("list", { name: "Testläufe" });

  fireEvent.click(within(runs).getByRole("button", { name: "Testgespräch wand-zeichnen löschen" }));
  fireEvent.click(
    within(within(runs).getByRole("group", { name: "Löschen bestätigen" })).getByRole("button", {
      name: "Löschen",
    }),
  );

  await waitFor(async () => {
    const rest = await backend.aiChats();
    expect(rest.status === "ok" && rest.data.length).toBe(3);
  });
});

test("a test conversation shows the comment of the AI below the order, under its heading", async () => {
  await openHistory();
  filter("Testläufe");
  const runs = within(chat()).getByRole("list", { name: "Testläufe" });

  fireEvent.click(within(runs).getByRole("button", { name: "Testgespräch raum-4x5 vom 01.11.2026 lesen" }));

  const comment = await within(chat()).findByRole("region", { name: "Kommentar der KI" });
  expect(within(comment).getByRole("heading", { name: "Kommentar der KI" })).toBeTruthy();
  expect(comment).toHaveTextContent("read_component mit wall-001, Feld thickness");
  const order = within(chat()).getByText(/Auftrag raum-4x5/);
  expect(order.compareDocumentPosition(comment) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

  // The run without a comment has no such section.
  const others = within(chat()).getByRole("list", { name: "Frühere Ergebnisse dieses Auftrags" });
  fireEvent.click(within(others).getByRole("button", { name: "Lauf vom 02.11.2026 lesen" }));
  await waitFor(() => expect(within(chat()).getByText(/Auftrag raum-4x5/)).toHaveTextContent("✓"));
  expect(within(chat()).queryByRole("region", { name: "Kommentar der KI" })).toBeNull();
});
