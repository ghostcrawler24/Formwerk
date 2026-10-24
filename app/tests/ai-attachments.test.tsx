import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { MockAiReply } from "../src/backend/MockAi";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

/*
 * Anhänge (#230): Mit 📎 hängt man Bilder, PDFs und Textdateien an, im Feld daneben Links.
 * Vor dem Senden stehen sie als Thumbnails bzw. Namen unter dem Feld und sind entfernbar; mit
 * dem Auftrag gehen sie an den Kern (Bytes als Base64) und sind danach aus der Liste weg. Die
 * Meldungen des Kerns (Anhang nicht unterstützt, Link nicht ladbar) stehen im Verlauf.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(replies: MockAiReply[]): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    ai: { replies },
  });
}

async function openChat(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  return screen.getByRole("region", { name: "KI" });
}

/** Attaches `file` with 📎. */
async function attach(chat: HTMLElement, file: File): Promise<void> {
  fireEvent.change(within(chat).getByLabelText("Datei auswählen"), { target: { files: [file] } });
  await within(chat).findByText(file.name);
}

const PNG = new File([new Uint8Array([1, 2, 3])], "skizze.png", { type: "image/png" });

test("an attached picture shows as a thumbnail and can be removed before sending", async () => {
  const chat = await openChat(musterhausBackend([]));

  await attach(chat, PNG);

  const list = within(chat).getByRole("list", { name: "Anhänge" });
  const thumbnail = within(list).getByRole("img", { name: "skizze.png" });
  expect(thumbnail.getAttribute("src")).toMatch(/^data:image\/png;base64,/);

  fireEvent.click(within(list).getByRole("button", { name: "Anhang entfernen: skizze.png" }));
  expect(within(chat).queryByRole("list", { name: "Anhänge" })).toBeNull();
});

test("files and links go with the order to the core and are gone from the list after", async () => {
  const backend = musterhausBackend([{ lines: [{ kind: "ai", text: "Gesehen." }] }]);
  const send = vi.spyOn(backend, "sendAiOrder");
  const chat = await openChat(backend);

  await attach(chat, PNG);
  await attach(chat, new File(["Wand 3 m"], "notiz.txt", { type: "text/plain" }));
  fireEvent.change(within(chat).getByRole("textbox", { name: "Link anhängen" }), {
    target: { value: "https://example.com/datenblatt" },
  });
  fireEvent.click(within(chat).getByRole("button", { name: "Link hinzufügen" }));
  within(chat).getByText("https://example.com/datenblatt");
  fireEvent.change(within(chat).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: "Schau dir das an." },
  });
  fireEvent.click(within(chat).getByRole("button", { name: "Senden" }));

  await within(chat).findByText("Gesehen.");
  expect(send).toHaveBeenCalledTimes(1);
  const [order, attachments] = send.mock.calls[0];
  expect(order.text).toBe("Schau dir das an.");
  expect(attachments).toEqual({
    files: [
      { name: "skizze.png", mediaType: "image/png", data: "AQID" },
      { name: "notiz.txt", mediaType: "text/plain", data: "V2FuZCAzIG0=" },
    ],
    links: ["https://example.com/datenblatt"],
  });
  await waitFor(() => expect(within(chat).queryByRole("list", { name: "Anhänge" })).toBeNull());
});

test("the message of the core about an attachment stands in the chat", async () => {
  const backend = musterhausBackend([
    {
      status: "failed",
      lines: [
        {
          kind: "system",
          ok: false,
          text: "Das Modell kann den Anhang nicht lesen: skizze.png: das Modell Klein liest keine Bilder.",
        },
      ],
    },
  ]);
  const chat = await openChat(backend);

  await attach(chat, PNG);
  fireEvent.change(within(chat).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: "Was ist das?" },
  });
  fireEvent.click(within(chat).getByRole("button", { name: "Senden" }));

  await within(chat).findByText(/liest keine Bilder/);
});
