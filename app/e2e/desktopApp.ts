/**
 * Starts the built desktop app for the end-to-end test and drives it through WebDriver.
 * tauri-driver speaks WebDriver and starts the native driver (on Windows msedgedriver),
 * which starts the app and controls its WebView2. The app inherits tauri-driver's
 * environment, so the variables that replace the folder dialog and the user-local data
 * folder, the one with the script of the fake AI provider, the one with the repository of the
 * fake GitHub and the one that refuses the first Push of „In main mergen“, reach it; only a
 * debug build reads them (app/src-tauri/src/test_overrides.rs).
 *
 * Prerequisites and the call are described in app/README.md, „End-to-End-Test“.
 */

import { spawn, type ChildProcess } from "node:child_process";
import { existsSync } from "node:fs";
import { connect } from "node:net";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { remote } from "webdriverio";

/** The root of the repository, two levels above this file. */
const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));

/** The port of tauri-driver; it starts the native driver on the next one (4445). */
const DRIVER_PORT = 4444;
const NATIVE_DRIVER_PORT = DRIVER_PORT + 1;

/** How long tauri-driver may take until it listens. */
const DRIVER_START_TIMEOUT_MS = 15_000;

/** How long WebdriverIO waits for an element or a condition. */
const WAIT_TIMEOUT_MS = 15_000;

export interface DesktopAppOptions {
  /** The folder every folder dialog of the app answers with, without asking. */
  readonly pickedFolder: string;
  /** The folder for user-local data such as „Zuletzt verwendet“, instead of the app data folder. */
  readonly userDataFolder: string;
  /**
   * The folder for the data of the WebView2 (cache, storage), so the test neither uses nor
   * disturbs that of the app the user runs.
   */
  readonly webviewDataFolder: string;
  /**
   * The script of the fake AI provider („Fake (Skript)“, #217), a JSON file; without it the
   * app has no fake provider.
   */
  readonly aiScript?: string;
  /**
   * A local bare repository that stands in for a repository on GitHub (#416): the app has a
   * fake GitHub instead of the real one, signed in, with this repository and its issue
   * „#wall-001 zu dünn“; without it the app has the real GitHub.
   */
  readonly githubRepository?: string;
  /**
   * With {@link githubRepository}: right before the first Push of „In main mergen“ someone else
   * pushes a commit to `main` of that repository, so GitHub refuses the Push and the app merges
   * again (#464, #466); without it every Push goes through.
   */
  readonly rejectMergePush?: boolean;
}

/** The running app: its window through WebdriverIO, and how to end it. */
export interface DesktopApp {
  readonly browser: WebdriverIO.Browser;
  /** Closes the app and stops tauri-driver. */
  readonly close: () => Promise<void>;
}

/**
 * The debug build of the app: `FORMWERK_E2E_APP` if set, otherwise `formwerk-desktop` in
 * Cargo's target folder (`CARGO_TARGET_DIR` or `target/` in the repository).
 */
export function appBinary(): string {
  const configured = process.env.FORMWERK_E2E_APP;
  if (configured !== undefined && configured !== "") {
    return configured;
  }
  const target = process.env.CARGO_TARGET_DIR ?? path.join(REPOSITORY, "target");
  const executable = process.platform === "win32" ? "formwerk-desktop.exe" : "formwerk-desktop";
  return path.join(target, "debug", executable);
}

/**
 * Starts tauri-driver with the replacements of `options` in its environment and the app
 * in a WebDriver session. tauri-driver comes from `TAURI_DRIVER` or the PATH, the native
 * driver from `MSEDGEDRIVER` or the PATH.
 */
export async function startDesktopApp(options: DesktopAppOptions): Promise<DesktopApp> {
  const application = appBinary();
  if (!existsSync(application)) {
    throw new Error(
      `The desktop app is missing at ${application}. Build it first: \`npm run build\` in ` +
        "app/, then `cargo build -p formwerk-desktop` (see app/README.md, „End-to-End-Test“).",
    );
  }

  await waitUntilFree(NATIVE_DRIVER_PORT);
  const driver = startTauriDriver(options);
  try {
    await waitForPort(DRIVER_PORT, driver);
    const browser = await remote({
      hostname: "127.0.0.1",
      port: DRIVER_PORT,
      logLevel: "warn",
      waitforTimeout: WAIT_TIMEOUT_MS,
      capabilities: {
        // tauri-driver turns this into the options of msedgedriver for the app.
        "tauri:options": { application },
        // tauri-driver forwards classic WebDriver over HTTP; without this, WebdriverIO
        // would also ask for a WebDriver BiDi session.
        "wdio:enforceWebDriverClassic": true,
      } as WebdriverIO.Capabilities,
    });
    return {
      browser,
      close: async () => {
        try {
          await browser.deleteSession();
        } finally {
          await stop(driver);
        }
      },
    };
  } catch (error) {
    await stop(driver);
    throw error;
  }
}

/** tauri-driver as started, and why it ended, once it has. */
interface Driver {
  readonly process: ChildProcess;
  /** Set when tauri-driver could not start or has exited. */
  ended: string | null;
}

function startTauriDriver(options: DesktopAppOptions): Driver {
  const args = ["--port", String(DRIVER_PORT)];
  const nativeDriver = process.env.MSEDGEDRIVER;
  if (nativeDriver !== undefined && nativeDriver !== "") {
    args.push("--native-driver", nativeDriver);
  }
  const child = spawn(process.env.TAURI_DRIVER ?? "tauri-driver", args, {
    env: {
      ...process.env,
      FORMWERK_E2E_PICKED_FOLDER: options.pickedFolder,
      FORMWERK_E2E_USER_DATA_FOLDER: options.userDataFolder,
      WEBVIEW2_USER_DATA_FOLDER: options.webviewDataFolder,
      // Only for a demo with a script; the others get none, whatever the environment says.
      FORMWERK_E2E_AI_SCRIPT: options.aiScript ?? "",
      // The patch prototype of the AI (#289) is for measuring, never for a demo.
      FORMWERK_E2E_AI_PATCH: "",
      // Only for a demo with a repository on the fake GitHub, the others get the real one.
      FORMWERK_E2E_GITHUB: options.githubRepository ?? "",
      // Only for the demo of M9.3, which shows the refused Push of „In main mergen“.
      FORMWERK_E2E_REJECT_MERGE_PUSH: options.rejectMergePush === true ? "1" : "",
      // No demo asks for a new version (#529): without a source a debug build never does.
      FORMWERK_E2E_UPDATE_SOURCE: "",
    },
    stdio: ["ignore", "inherit", "inherit"],
  });
  const driver: Driver = { process: child, ended: null };
  child.once("error", (error) => {
    driver.ended =
      `tauri-driver could not start (${error.message}). Install it with ` +
      "`cargo install tauri-driver --locked` or set TAURI_DRIVER to its path.";
  });
  child.once("exit", (code) => {
    driver.ended ??= `tauri-driver exited with code ${code}.`;
  });
  // Also when the test ends before it could stop tauri-driver, e.g. on a timeout while
  // the session starts, so no tauri-driver keeps the port.
  process.once("exit", () => child.kill());
  return driver;
}

/** Waits until tauri-driver listens on `port`, or fails once it has ended. */
async function waitForPort(port: number, driver: Driver): Promise<void> {
  const deadline = Date.now() + DRIVER_START_TIMEOUT_MS;
  while (Date.now() < deadline) {
    if (driver.ended !== null) {
      throw new Error(driver.ended);
    }
    if (await listens(port)) {
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  throw new Error(`tauri-driver did not listen on port ${port} within ${DRIVER_START_TIMEOUT_MS} ms.`);
}

/**
 * Waits until nothing listens on `port` any more. The msedgedriver of the app before ends a
 * moment after its tauri-driver; until then a new one cannot have the port.
 */
async function waitUntilFree(port: number): Promise<void> {
  const deadline = Date.now() + DRIVER_START_TIMEOUT_MS;
  while (await listens(port)) {
    if (Date.now() > deadline) {
      throw new Error(`Port ${port} is still in use after ${DRIVER_START_TIMEOUT_MS} ms.`);
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
}

function listens(port: number): Promise<boolean> {
  return new Promise((resolve) => {
    const socket = connect({ host: "127.0.0.1", port });
    socket.once("connect", () => {
      socket.destroy();
      resolve(true);
    });
    socket.once("error", () => resolve(false));
  });
}

/** Ends tauri-driver; on Windows its job object also ends msedgedriver. */
async function stop(driver: Driver): Promise<void> {
  if (driver.ended !== null) {
    return;
  }
  const exited = new Promise((resolve) => driver.process.once("exit", resolve));
  if (driver.process.kill()) {
    await exited;
  }
}
