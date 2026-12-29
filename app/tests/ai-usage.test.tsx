import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { AiPriceList, AiUsage } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import type { MockAiState } from "../src/backend/MockAi";
import { findToolButton } from "./shellButtons";

/*
 * Verbrauch und Kosten (#231): *Konten* zeigt den Verbrauch als Tabelle je Tag und Monat und
 * Anbieter (Tokens ein/aus, geschätzte Kosten) und die Preisliste (Modell × Preis je Million
 * Tokens mit Stand-Datum, änderbar, *Preisliste zurücksetzen*); unter dem Chat stehen Tokens und
 * Kosten des letzten Auftrags.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

const USAGE: AiUsage = {
  days: [
    {
      period: "2026-10-24",
      provider: "claude",
      providerName: "Claude",
      input: 1_500_000,
      output: 150_000,
      cacheRead: 900_000,
      cacheWrite: 120_000,
      cost: 9,
    },
  ],
  months: [
    {
      period: "2026-10",
      provider: "claude",
      providerName: "Claude",
      input: 1_500_000,
      output: 150_000,
      cost: 9,
    },
  ],
};

const PRICES: AiPriceList = {
  asOf: "2026-10-24",
  currency: "USD",
  prices: [
    { model: "claude-opus-5-5", name: "Claude Opus 5.5", rates: { input: 4, output: 20, cacheRead: 0.2, cacheWrite: 5 }, changed: false },
    { model: "claude-haiku-5-5", name: "Claude Haiku 5.5", rates: { input: 0.1, output: 0.5, cacheRead: 0.01, cacheWrite: 0.125 }, changed: false },
  ],
};

afterEach(() => {
  vi.restoreAllMocks();
});

async function openProject(ai: MockAiState): Promise<void> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    ai: { providers: [{ id: "claude", name: "Claude" }], ...ai },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
}

async function openAccounts(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Konten" }));
  return screen.findByRole("dialog", { name: "Konten" });
}

function cells(table: HTMLElement): string[][] {
  return within(table)
    .getAllByRole("row")
    .slice(1)
    .map((row) => within(row).getAllByRole("cell").map((cell) => cell.textContent!));
}

test("Konten shows the usage per day and per month with tokens and estimated costs", async () => {
  await openProject({ usage: USAGE, prices: PRICES });

  const dialog = await openAccounts();

  expect(
    cells(await within(dialog).findByRole("table", { name: "Verbrauch pro Tag" })),
  ).toEqual([["2026-10-24", "Claude", "1.500.000", "900.000", "120.000", "150.000", "≈ 9,00 $"]]);
  // A month without cached tokens shows none.
  expect(cells(within(dialog).getByRole("table", { name: "Verbrauch pro Monat" }))).toEqual([
    ["2026-10", "Claude", "1.500.000", "0", "0", "150.000", "≈ 9,00 $"],
  ]);
  const day = within(dialog).getByRole("table", { name: "Verbrauch pro Tag" });
  expect(within(day).getAllByRole("columnheader").map((head) => head.textContent)).toEqual(
    ["Tag", "Anbieter", "Tokens ein", "aus Cache", "in Cache", "Tokens aus", "Kosten"],
  );
});

test("Konten says so while there is no usage yet", async () => {
  await openProject({ prices: PRICES });

  const dialog = await openAccounts();

  expect(await within(dialog).findByText("Noch kein Verbrauch.")).toBeInTheDocument();
});

test("the price list shows the models with the day of the list; a price can be changed and the list reset", async () => {
  await openProject({ usage: USAGE, prices: PRICES });
  const dialog = await openAccounts();
  const list = await within(dialog).findByRole("region", { name: "Preisliste" });
  expect(list).toHaveTextContent("Stand 2026-10-24");
  expect(list).toHaveTextContent("Ein geänderter Preis gilt für jede Länge.");
  const opus = within(list).getByRole("group", { name: "Preis Claude Opus 5.5" });
  expect(within(opus).getByRole("textbox", { name: "Preis ein für Claude Opus 5.5" })).toHaveValue("4");
  expect(within(opus).getByRole("textbox", { name: "Preis aus für Claude Opus 5.5" })).toHaveValue("20");
  expect(within(opus).getByRole("button", { name: "Übernehmen" })).toBeDisabled();

  fireEvent.change(within(opus).getByRole("textbox", { name: "Preis ein für Claude Opus 5.5" }), {
    target: { value: "8,5" },
  });
  fireEvent.click(within(opus).getByRole("button", { name: "Übernehmen" }));

  await waitFor(() =>
    expect(
      within(within(list).getByRole("group", { name: "Preis Claude Opus 5.5" })).getByRole(
        "textbox",
        { name: "Preis ein für Claude Opus 5.5" },
      ),
    ).toHaveValue("8.5"),
  );
  expect(within(list).getByText("geändert")).toBeInTheDocument();

  fireEvent.click(within(list).getByRole("button", { name: "Preisliste zurücksetzen" }));

  await waitFor(() =>
    expect(
      within(within(list).getByRole("group", { name: "Preis Claude Opus 5.5" })).getByRole(
        "textbox",
        { name: "Preis ein für Claude Opus 5.5" },
      ),
    ).toHaveValue("4"),
  );
  expect(within(list).queryByText("geändert")).toBeNull();
});

test("the prices of the cache are shown and changed like the others", async () => {
  await openProject({ prices: PRICES });
  const dialog = await openAccounts();
  const list = await within(dialog).findByRole("region", { name: "Preisliste" });
  const field = (what: string) =>
    within(within(list).getByRole("group", { name: "Preis Claude Opus 5.5" })).getByRole("textbox", {
      name: `Preis ${what} für Claude Opus 5.5`,
    });
  expect(field("Cache lesen")).toHaveValue("0.2");
  expect(field("Cache schreiben")).toHaveValue("5");

  fireEvent.change(field("Cache lesen"), { target: { value: "0,4" } });
  fireEvent.click(
    within(within(list).getByRole("group", { name: "Preis Claude Opus 5.5" })).getByRole("button", {
      name: "Übernehmen",
    }),
  );

  await waitFor(() => expect(field("Cache lesen")).toHaveValue("0.4"));
  expect(field("Cache schreiben")).toHaveValue("5");
  expect(within(list).getByText("geändert")).toBeInTheDocument();
});

test("a price below zero is refused with the message of the core", async () => {
  await openProject({ prices: PRICES });
  const dialog = await openAccounts();
  const list = await within(dialog).findByRole("region", { name: "Preisliste" });
  const opus = within(list).getByRole("group", { name: "Preis Claude Opus 5.5" });

  fireEvent.change(within(opus).getByRole("textbox", { name: "Preis aus für Claude Opus 5.5" }), {
    target: { value: "-1" },
  });
  fireEvent.click(within(opus).getByRole("button", { name: "Übernehmen" }));

  expect(await within(list).findByRole("alert")).toHaveTextContent("Ein Preis ist eine Zahl ab 0");
});

test("under the chat stand the tokens and costs of the last order", async () => {
  await openProject({
    replies: [
      {
        lines: [{ kind: "ai", text: "Die Wand ist 0,24 m dick." }],
        usage: { input: 1200, output: 40, cost: 0.0056 },
      },
    ],
  });
  const chat = screen.getByRole("region", { name: "KI" });
  expect(within(chat).queryByRole("note", { name: "Verbrauch des letzten Auftrags" })).toBeNull();

  fireEvent.change(within(chat).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: "Wie dick ist die Wand?" },
  });
  fireEvent.click(within(chat).getByRole("button", { name: "Senden" }));

  expect(
    await within(chat).findByRole("note", { name: "Verbrauch des letzten Auftrags" }),
  ).toHaveTextContent("Letzter Auftrag: 1.200 Tokens ein · 40 aus · ≈ 0,0056 $");
});
