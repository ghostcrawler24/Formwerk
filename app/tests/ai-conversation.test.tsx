import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { AiChatLine, AiChatRecord } from "../src/backend/BackendClient";
import type { MockAiReply } from "../src/backend/MockAi";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

/*
 * Rückfragen im selben Gespräch (#565): der Kern nimmt die vorigen Aufträge aus dem
 * gespeicherten Gespräch. Darum steht dort, wenn ein Auftrag hinausgeht, alles bis zu seiner
 * eigenen Zeile, auch wenn der Nutzer sofort nach der Antwort weiterschreibt.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(answers: string[]): MockBackendClient {
  const replies = answers.map((text): MockAiReply => ({ lines: [{ kind: "ai", text }] }));
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    ai: { replies },
  });
}

/** The saved conversation as every order finds it when it goes out, like the core reads it. */
function foundByOrders(backend: MockBackendClient): Promise<string[]>[] {
  const found: Promise<string[]>[] = [];
  const send = backend.sendAiOrder.bind(backend);
  vi.spyOn(backend, "sendAiOrder").mockImplementation((order, attachments) => {
    found.push(
      backend.aiChat().then((saved) => (saved.status === "ok" ? texts(saved.data.lines) : [])),
    );
    return send(order, attachments);
  });
  return found;
}

function texts(lines: readonly AiChatLine[]): string[] {
  return lines.flatMap((line) => ("text" in line ? [`${line.kind}: ${line.text}`] : []));
}

async function openProject(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

function send(text: string) {
  const input = within(chat()).getByRole("textbox", { name: "Nachricht an die KI" });
  fireEvent.change(input, { target: { value: text } });
  fireEvent.click(within(chat()).getByRole("button", { name: "Senden" }));
}

test("the second order of a chat finds the first one and its answer in the saved conversation", async () => {
  const backend = musterhausBackend(["Die Wand steht.", "Sie ist jetzt 3 m hoch."]);
  const found = foundByOrders(backend);
  await openProject(backend);

  send("Zeichne eine Wand.");
  await within(chat()).findByText("Die Wand steht.");
  send("Mach sie 20 cm höher.");
  await within(chat()).findByText("Sie ist jetzt 3 m hoch.");

  expect(await Promise.all(found)).toEqual([
    ["user: Zeichne eine Wand."],
    ["user: Zeichne eine Wand.", "ai: Die Wand steht.", "user: Mach sie 20 cm höher."],
  ]);
});

test("an order waits for a slow save of the conversation; cancelled meanwhile, it does not go out", async () => {
  const backend = musterhausBackend(["Die Wand steht.", "Gut."]);
  await openProject(backend);
  send("Zeichne eine Wand.");
  await within(chat()).findByText("Die Wand steht.");
  await waitFor(async () => {
    const saved = await backend.aiChat();
    expect(saved.status === "ok" && saved.data.lines).toHaveLength(2);
  });
  const found = foundByOrders(backend);
  let finish = () => {};
  const save = backend.saveAiChat.bind(backend);
  vi.spyOn(backend, "saveAiChat").mockImplementation(async (record: AiChatRecord) => {
    await new Promise<void>((resolve) => (finish = resolve));
    return save(record);
  });

  send("Mach sie höher.");
  expect(within(chat()).getByRole("status")).toHaveTextContent("arbeitet …");
  await act(async () => {});
  expect(backend.sendAiOrder).not.toHaveBeenCalled();
  await act(async () => finish());
  await within(chat()).findByText("Gut.");
  expect((await Promise.all(found))[0]).toHaveLength(3);

  await act(async () => finish());
  send("Und noch höher.");
  fireEvent.click(within(chat()).getByRole("button", { name: "Abbrechen" }));
  await act(async () => finish());
  await act(async () => finish());
  expect(backend.sendAiOrder).toHaveBeenCalledTimes(1);
  expect(within(chat()).getByText("Abgebrochen", { exact: false })).toBeInTheDocument();
});

test("after Neuer Chat the order finds only itself", async () => {
  const backend = musterhausBackend(["Eins.", "Zwei."]);
  const found = foundByOrders(backend);
  await openProject(backend);
  send("Erstes Gespräch");
  await within(chat()).findByText("Eins.");

  fireEvent.click(within(chat()).getByRole("button", { name: "Neuer Chat" }));
  send("Zweites Gespräch");
  await within(chat()).findByText("Zwei.");

  expect(await found[1]).toEqual(["user: Zweites Gespräch"]);
});
