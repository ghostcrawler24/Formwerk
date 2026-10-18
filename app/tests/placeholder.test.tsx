import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";

test("the app shows a placeholder with the product name until the start screen exists", () => {
  render(<App />);

  expect(screen.getByRole("heading", { level: 1, name: "FORMWERK" })).toBeInTheDocument();
  expect(screen.getByText("Platzhalter: Hier entsteht die Startseite.")).toBeInTheDocument();
});
