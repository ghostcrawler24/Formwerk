import { act, fireEvent, waitFor, within } from "@testing-library/react";
import { expect, vi } from "vitest";

import type { MockBackendClient } from "../src/backend/MockBackendClient";

/**
 * Expects that the `field` of the infobox shows `value` from `enter`, which enters it, until the
 * new values are there, without the old one in between (#652). The values come later than the
 * answer to the change, as from the core; the mock alone would give both at once.
 */
export async function expectNoOldValue(
  backend: MockBackendClient,
  field: HTMLElement,
  value: string,
  enter: () => void,
): Promise<void> {
  let answer = () => {};
  const late = new Promise<void>((resolve) => {
    answer = resolve;
  });
  const values = backend.objectParameters.bind(backend);
  vi.spyOn(backend, "objectParameters").mockImplementation(async (ids) => {
    await late;
    return values(ids);
  });
  const change = vi.spyOn(backend, "changeObjectParameters");

  enter();
  await waitFor(() => expect(change).toHaveBeenCalled());
  await act(async () => {
    await change.mock.results[0]!.value;
    await new Promise((resolve) => setTimeout(resolve, 50));
  });
  expect(field).toBeInTheDocument();
  expect(field).toHaveValue(value);

  await act(async () => {
    answer();
    await new Promise((resolve) => setTimeout(resolve, 50));
  });
  expect(field).toBeInTheDocument();
  expect(field).toHaveValue(value);
}

/**
 * Expects that the field `label` of the infobox of `entityId`, selected by `select`, is missing
 * while the core cannot give its values, and there after the next state, although that changed no
 * component: the failed question is asked again.
 */
export async function expectAskedAgain(
  backend: MockBackendClient,
  entityId: string,
  select: () => void | Promise<void>,
  infobox: () => HTMLElement,
  label: string,
): Promise<void> {
  const values = vi.spyOn(backend, "objectParameters");
  values.mockResolvedValue({ status: "error", error: { message: "Das ging nicht." } });
  await select();
  await waitFor(() => expect(values).toHaveBeenCalledWith([entityId]));
  await act(() => new Promise<void>((resolve) => setTimeout(resolve, 0)));
  expect(within(infobox()).queryByLabelText(label)).toBeNull();
  values.mockRestore();

  const noted = backend.createNote("Notiz", "prüfen");
  vi.spyOn(backend, "undo").mockImplementationOnce(() => noted);
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });

  expect(await within(infobox()).findByLabelText(label)).toBeInTheDocument();
}
