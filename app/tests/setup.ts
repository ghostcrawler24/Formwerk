// Runs before every test file (see `test.setupFiles` in vite.config.ts).
import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

// Testing Library unmounts automatically only with Vitest globals, which this project
// does not enable; without this, a test would still see the previous test's DOM.
afterEach(() => {
  cleanup();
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
