// Runs before every test file (see `test.setupFiles` in vite.config.ts).
import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

// Testing Library unmounts automatically only with Vitest globals, which this project
// does not enable; without this, a test would still see the previous test's DOM.
afterEach(() => {
  cleanup();
});
