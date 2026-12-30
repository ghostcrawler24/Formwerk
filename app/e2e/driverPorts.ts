/**
 * The ports of the end-to-end tests (#506): tauri-driver takes its port from
 * `FORMWERK_E2E_DRIVER_PORT`, the native driver the next one. So several runs, such as those
 * of the lanes of the autopilot, go side by side on one computer. Free of Node and
 * WebdriverIO, so `npm test` can check it.
 */

export const DRIVER_PORT_VARIABLE = "FORMWERK_E2E_DRIVER_PORT";

/** The port of tauri-driver without the variable. */
const DEFAULT_DRIVER_PORT = 4444;

/** The highest port of tauri-driver that leaves one for the native driver. */
const LAST_DRIVER_PORT = 65_534;

export interface DriverPorts {
  /** The port of tauri-driver. */
  readonly driver: number;
  /** The port of the native driver it starts, on Windows msedgedriver. */
  readonly native: number;
}

/** The ports of a run for the value of the variable; fails if it is not a port. */
export function driverPorts(configured: string | undefined): DriverPorts {
  if (configured === undefined || configured === "") {
    return { driver: DEFAULT_DRIVER_PORT, native: DEFAULT_DRIVER_PORT + 1 };
  }
  const driver = /^\d+$/.test(configured) ? Number(configured) : 0;
  if (driver < 1 || driver > LAST_DRIVER_PORT) {
    throw new Error(
      `${DRIVER_PORT_VARIABLE} is not a port from 1 to ${LAST_DRIVER_PORT}: „${configured}“.`,
    );
  }
  return { driver, native: driver + 1 };
}

/**
 * How long a port may stay taken: the msedgedriver of the app before ends a moment after its
 * tauri-driver, on a busy computer some seconds later.
 */
const PORT_FREE_TIMEOUT_MS = 15_000;

/** How often {@link requireFreePorts} looks again. */
const PORT_POLL_MS = 200;

/**
 * Fails if someone keeps listening on one of `ports`: a run would otherwise talk to the
 * driver of another run, which starts the app with its folders. It never ends that process.
 * Waits up to `timeoutMs` for a taken port.
 */
export async function requireFreePorts(
  ports: DriverPorts,
  listens: (port: number) => Promise<boolean>,
  timeoutMs = PORT_FREE_TIMEOUT_MS,
): Promise<void> {
  const deadline = Date.now() + timeoutMs;
  for (const port of [ports.driver, ports.native]) {
    while (await listens(port)) {
      if (Date.now() >= deadline) {
        throw new Error(
          `Port ${port} is already in use, by another run or a driver left over from one. End ` +
            `that run or choose other ports with ${DRIVER_PORT_VARIABLE} (app/README.md, ` +
            "„End-to-End-Test“).",
        );
      }
      await new Promise((resolve) => setTimeout(resolve, PORT_POLL_MS));
    }
  }
}
