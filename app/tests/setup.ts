// Runs before every test file (see `test.setupFiles` in vite.config.ts).
import "@testing-library/jest-dom/vitest";
import { cleanup, configure } from "@testing-library/react";
import { afterEach, beforeEach, vi } from "vitest";

import { VIEWPORT_SIZE } from "./viewportSize";

// `waitFor` and `findBy…` give up after 1 s by default. A test that waits for a render
// after a backend answer then fails while the machine is busy (e.g. with a cargo build
// beside it), not because something is wrong. A real failure still fails, only later; the
// test timeout in vite.config.ts stays above this.
configure({ asyncUtilTimeout: 10_000 });

// Testing Library unmounts automatically only with Vitest globals, which this project
// does not enable; without this, a test would still see the previous test's DOM.
afterEach(() => {
  cleanup();
});

// The storage of the window keeps what the app stores there, e.g. a dragged panel size
// (`layout/storedSize.ts`), over the tests of a file; each test starts without it.
beforeEach(() => {
  localStorage.clear();
});

// jsdom knows <dialog> but not its methods. Stand-ins for what the UI uses: showModal()
// opens it, close() closes it and fires "close" like a browser. There is deliberately no
// show(): a dialog of the layout is always modal.
if (typeof HTMLDialogElement.prototype.showModal !== "function") {
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) {
    if (this.open) {
      this.open = false;
      this.dispatchEvent(new Event("close"));
    }
  };
}

// jsdom lays nothing out: every element, so also the viewport of the plan, gets 800 × 600 px.
// Set here for all tests, not by each file; the files that restore their mocks after a test
// get it again before the next.
beforeEach(() => {
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(VIEWPORT_SIZE.width);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(VIEWPORT_SIZE.height);
});
