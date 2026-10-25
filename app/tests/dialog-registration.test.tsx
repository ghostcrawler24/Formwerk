import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { expect, test } from "vitest";

import {
  useDialog,
  useDialogFor,
  useLayoutContract,
  type LayoutContract,
} from "../src/layout/contract";
import { Shell } from "../src/layout/Shell";

/**
 * A panel that registers the dialog „Gruß“ itself, which greets whom it is opened for, and
 * has a button per name that opens it for that name.
 */
function GreetingPanel() {
  const greet = useDialogFor<string>({
    id: "greeting",
    title: "Gruß",
    component: (name) => <p>Hallo {name}</p>,
  });
  return (
    <>
      <button type="button" onClick={() => greet("Welt")}>
        Welt grüßen
      </button>
      <button type="button" onClick={() => greet("Mond")}>
        Mond grüßen
      </button>
    </>
  );
}

test("a dialog registers itself through the layout contract and opens for what it is opened with", () => {
  render(
    <Shell
      registrations={[
        { id: "greeter", title: "Grüßer", place: "left", component: <GreetingPanel /> },
      ]}
    />,
  );
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Welt grüßen" }));
  const dialog = screen.getByRole("dialog", { name: "Gruß" });
  expect(within(dialog).getByText("Hallo Welt")).toBeInTheDocument();

  act(() => (dialog as HTMLDialogElement).close());
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Mond grüßen" }));
  expect(
    within(screen.getByRole("dialog", { name: "Gruß" })).getByText("Hallo Mond"),
  ).toBeInTheDocument();
});

/** Registers the dialog „Zähler“, which shows `count`. */
function Counted({ count }: { count: number }) {
  useDialog({ id: "count", title: "Zähler", component: <p>Stand {count}</p> });
  return null;
}

/** The layout contract as the counter panel got it. */
let panelContract: LayoutContract | null = null;

/**
 * A panel with a counter that counts on behind the dialog, and whose „Zähler“ is mounted only
 * while it is on, which a check box switches.
 */
function CounterPanel() {
  const contract = useLayoutContract();
  panelContract = contract;
  const [count, setCount] = useState(0);
  const [on, setOn] = useState(true);
  return (
    <>
      <label>
        <input type="checkbox" checked={on} onChange={(event) => setOn(event.target.checked)} />
        Zähler an
      </label>
      <button type="button" onClick={() => contract.openDialog("count")}>
        Zähler öffnen
      </button>
      <button type="button" onClick={() => setCount((now) => now + 1)}>
        Weiter
      </button>
      {on ? <Counted count={count} /> : null}
    </>
  );
}

test("a dialog registered by a component is opened by its id, follows its props and goes with it", () => {
  render(
    <Shell
      registrations={[
        { id: "counter", title: "Zähler-Panel", place: "left", component: <CounterPanel /> },
      ]}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Zähler öffnen" }));
  const dialog = screen.getByRole("dialog", { name: "Zähler" });
  expect(within(dialog).getByText("Stand 0")).toBeInTheDocument();

  // The dialog is modal in the browser; here the button behind it still counts on.
  fireEvent.click(screen.getByRole("button", { name: "Weiter", hidden: true }));
  expect(within(dialog).getByText("Stand 1")).toBeInTheDocument();
  act(() => (dialog as HTMLDialogElement).close());

  // Unmounted, the component takes its dialog with it.
  fireEvent.click(screen.getByRole("checkbox", { name: "Zähler an" }));
  expect(() => panelContract?.openDialog("count")).toThrow(
    'Layout contract: nothing is registered as "count"',
  );
});
