import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { expect, test, vi } from "vitest";

import {
  useAction,
  useLayout,
  type Layout,
  type Place,
  type Registration,
} from "../src/layout/contract";
import { Shell } from "../src/layout/Shell";
import { Statusbar } from "../src/workspace/Statusbar";
import { Topbar } from "../src/workspace/Topbar";

/** What each probe saw when it rendered last, by its name. */
const seen = new Map<string, { props: object; layout: Layout }>();

/**
 * A test component: shows its name and notes what it got, from its props and through the
 * layout contract.
 */
function Probe(props: { name: string }) {
  seen.set(props.name, { props, layout: useLayout() });
  return <p>{props.name}</p>;
}

function probeAt(place: Place, name: string, id = name): Registration {
  return { id, title: `Titel von ${name}`, place, component: <Probe name={name} /> };
}

/** The layout as the probe `name` got it. */
function layoutOf(name: string): Layout {
  const record = seen.get(name);
  if (record === undefined) {
    throw new Error(`the probe ${name} has not rendered`);
  }
  return record.layout;
}

test("a test component at every place appears there and is not told its place", () => {
  seen.clear();
  render(
    <Shell
      registrations={[
        probeAt("topbar", "Probe A"),
        probeAt("left", "Probe B"),
        probeAt("center", "Probe C"),
        probeAt("right", "Probe D"),
        probeAt("statusbar", "Probe E"),
        probeAt("dialog", "Probe F"),
      ]}
    />,
  );

  expect(within(screen.getByRole("banner")).getByText("Probe A")).toBeInTheDocument();
  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  expect(within(left).getByText("Probe B")).toBeInTheDocument();
  expect(within(screen.getByRole("tabpanel")).getByText("Probe C")).toBeInTheDocument();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  expect(within(right).getByText("Probe D")).toBeInTheDocument();
  expect(within(screen.getByRole("contentinfo")).getByText("Probe E")).toBeInTheDocument();
  // A dialog shows only once it is opened.
  expect(screen.queryByText("Probe F")).not.toBeInTheDocument();
  act(() => layoutOf("Probe A").openDialog("Probe F"));
  const dialog = screen.getByRole("dialog", { name: "Titel von Probe F" });
  expect(within(dialog).getByText("Probe F")).toBeInTheDocument();

  // Every probe got exactly the props of its registration, and the same layout wherever
  // it is: nothing tells it its place.
  expect([...seen.keys()].sort()).toEqual(
    ["Probe A", "Probe B", "Probe C", "Probe D", "Probe E", "Probe F"],
  );
  for (const [name, record] of seen) {
    expect(record.props).toEqual({ name });
  }
  expect(new Set([...seen.values()].map((record) => record.layout)).size).toBe(1);
});

test("a dialog opens modally through the contract and closes again; at most one is open", () => {
  seen.clear();
  const showModal = vi.spyOn(HTMLDialogElement.prototype, "showModal");
  try {
    render(
      <Shell
        registrations={[
          probeAt("right", "Probe A"),
          probeAt("dialog", "Probe B"),
          probeAt("dialog", "Probe C"),
        ]}
      />,
    );
    const layout = layoutOf("Probe A");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    act(() => layout.openDialog("Probe B"));
    const first = screen.getByRole("dialog", { name: "Titel von Probe B" });
    expect(within(first).getByText("Probe B")).toBeInTheDocument();
    expect(showModal).toHaveBeenCalledTimes(1);

    // The second dialog takes the place of the first.
    act(() => layout.openDialog("Probe C"));
    const second = screen.getByRole("dialog");
    expect(second).toHaveAccessibleName("Titel von Probe C");
    expect(screen.queryByText("Probe B")).not.toBeInTheDocument();
    expect(showModal).toHaveBeenCalledTimes(2);

    // Closing a dialog that is not open leaves the open one.
    act(() => layout.closeDialog("Probe B"));
    expect(screen.getByRole("dialog")).toHaveAccessibleName("Titel von Probe C");

    act(() => layout.closeDialog("Probe C"));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.queryByText("Probe C")).not.toBeInTheDocument();
  } finally {
    showModal.mockRestore();
  }
});

test("a dialog the browser closes by itself, as on Escape, is closed for the shell and opens again", () => {
  seen.clear();
  render(<Shell registrations={[probeAt("left", "Probe A"), probeAt("dialog", "Probe B")]} />);
  const layout = layoutOf("Probe A");
  act(() => layout.openDialog("Probe B"));

  act(() => (screen.getByRole("dialog") as HTMLDialogElement).close());
  expect(screen.queryByText("Probe B")).not.toBeInTheDocument();

  act(() => layout.openDialog("Probe B"));
  expect(screen.getByRole("dialog", { name: "Titel von Probe B" })).toBeInTheDocument();
});

test("registrations in center appear as tabs with their title, and openTab shows one of them", () => {
  seen.clear();
  render(
    <Shell
      registrations={[
        probeAt("center", "Probe A"),
        probeAt("left", "Probe B"),
        probeAt("center", "Probe C"),
      ]}
    />,
  );

  const tabs = screen.getAllByRole("tab");
  expect(tabs.map((tab) => tab.textContent)).toEqual(["Titel von Probe A", "Titel von Probe C"]);
  expect(tabs[0]).toHaveAttribute("aria-selected", "true");
  expect(screen.getByRole("tabpanel", { name: "Titel von Probe A" })).toHaveTextContent("Probe A");
  expect(screen.queryByText("Probe C")).not.toBeInTheDocument();

  act(() => layoutOf("Probe B").openTab("Probe C"));
  expect(screen.getByRole("tab", { name: "Titel von Probe C" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  expect(screen.getByRole("tabpanel", { name: "Titel von Probe C" })).toHaveTextContent("Probe C");
  expect(screen.queryByText("Probe A")).not.toBeInTheDocument();

  fireEvent.click(screen.getByRole("tab", { name: "Titel von Probe A" }));
  expect(screen.getByRole("tabpanel", { name: "Titel von Probe A" })).toHaveTextContent("Probe A");
});

/**
 * A test component like a tool: offers an action, which switches it on and off, and
 * writes into the status bar or takes it back.
 */
function ProbeTool() {
  const layout = useLayout();
  const [on, setOn] = useState(false);
  useAction({
    id: "probe-tool",
    label: "Probe",
    title: "Probe (P)",
    pressed: on,
    run: () => setOn((wasOn) => !wasOn),
  });
  const write = (coordinates: string | null, hint: string | null, counters: string | null) => {
    layout.setStatus("coordinates", coordinates);
    layout.setStatus("hint", hint);
    layout.setStatus("counters", counters);
  };
  return (
    <>
      <button
        type="button"
        onClick={() => write("x 1.250 · y -0.500", "Ersten Punkt klicken", "1 Fehler · 2 Warnungen")}
      >
        Schreiben
      </button>
      <button type="button" onClick={() => write(null, null, null)}>
        Zurücknehmen
      </button>
    </>
  );
}

const topbar: Registration = {
  id: "topbar",
  title: "Topbar",
  place: "topbar",
  component: <Topbar projectName="Musterhaus" onCloseProject={() => {}} />,
};

const statusbar: Registration = {
  id: "statusbar",
  title: "Statusleiste",
  place: "statusbar",
  component: <Statusbar />,
};

test("a component offers an action in the topbar and writes into the status bar, wherever it is", () => {
  render(
    <Shell
      registrations={[
        topbar,
        statusbar,
        { id: "probe-tool", title: "Werkzeug", place: "right", component: <ProbeTool /> },
      ]}
    />,
  );
  const status = screen.getByRole("contentinfo");
  expect(status).toHaveTextContent("x — · y —");
  expect(status).toHaveTextContent("Bereit.");

  const action = within(screen.getByRole("banner")).getByRole("button", { name: "Probe" });
  expect(action).toHaveAttribute("title", "Probe (P)");
  expect(action).toHaveAttribute("aria-pressed", "false");
  fireEvent.click(action);
  expect(action).toHaveAttribute("aria-pressed", "true");

  fireEvent.click(screen.getByRole("button", { name: "Schreiben" }));
  expect(within(status).getByText("x 1.250 · y -0.500")).toBeInTheDocument();
  expect(within(status).getByText("Ersten Punkt klicken")).toBeInTheDocument();
  expect(within(status).getByText("1 Fehler · 2 Warnungen")).toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Zurücknehmen" }));
  expect(status).toHaveTextContent("x — · y —");
  expect(status).toHaveTextContent("Bereit.");
  expect(status).not.toHaveTextContent("Fehler");
});

test("an action leaves the topbar with the component that offers it", () => {
  seen.clear();
  render(
    <Shell
      registrations={[
        topbar,
        { id: "probe-tool", title: "Werkzeug", place: "center", component: <ProbeTool /> },
        probeAt("center", "Probe A"),
      ]}
    />,
  );
  const bar = screen.getByRole("banner");
  expect(within(bar).getByRole("button", { name: "Probe" })).toBeInTheDocument();

  // Only the active tab is mounted.
  fireEvent.click(screen.getByRole("tab", { name: "Titel von Probe A" }));

  expect(within(bar).queryByRole("button", { name: "Probe" })).not.toBeInTheDocument();
});

test("opening an id that is not registered as a dialog or tab is an error", () => {
  seen.clear();
  render(<Shell registrations={[probeAt("left", "Probe A"), probeAt("center", "Probe B")]} />);
  const layout = layoutOf("Probe A");

  expect(() => layout.openDialog("Probe B")).toThrow(
    'Layout contract: "Probe B" is registered for center, not dialog',
  );
  expect(() => layout.openTab("Probe A")).toThrow(
    'Layout contract: "Probe A" is registered for left, not center',
  );
  expect(() => layout.closeDialog("Probe Z")).toThrow(
    'Layout contract: nothing is registered as "Probe Z"',
  );
});

test("a duplicate id is an error, even at different places", () => {
  // React also reports the error thrown while rendering on the console.
  const consoleError = vi.spyOn(console, "error").mockImplementation(() => {});
  try {
    expect(() =>
      render(
        <Shell
          registrations={[probeAt("left", "Probe A", "probe"), probeAt("right", "Probe B", "probe")]}
        />,
      ),
    ).toThrow('Layout contract: the id "probe" is registered twice');
  } finally {
    consoleError.mockRestore();
  }
});
