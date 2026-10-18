// Runs before every test file (see `test.setupFiles` in vite.config.ts).
import "@testing-library/jest-dom/vitest";
import { cleanup, configure } from "@testing-library/react";
import { afterEach } from "vitest";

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
