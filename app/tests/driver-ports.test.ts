/**
 * The ports of the end-to-end tests (#506, app/e2e/driverPorts.ts): each lane takes its own
 * pair from `FORMWERK_E2E_DRIVER_PORT`, so several runs go side by side on one computer.
 */
import { describe, expect, test } from "vitest";

import { driverPorts, requireFreePorts } from "../e2e/driverPorts";

describe("driverPorts", () => {
  test("without the variable tauri-driver is on 4444 and the native driver on 4445", () => {
    expect(driverPorts(undefined)).toEqual({ driver: 4444, native: 4445 });
    expect(driverPorts("")).toEqual({ driver: 4444, native: 4445 });
  });

  test("with the variable tauri-driver is on its value and the native driver on the next", () => {
    expect(driverPorts("4446")).toEqual({ driver: 4446, native: 4447 });
    expect(driverPorts("65534")).toEqual({ driver: 65534, native: 65535 });
  });

  test.each(["abc", "4446a", " 4446", "4446.5", "-1", "0", "0x1100", "65535", "70000"])(
    "the value „%s“ is an error that names the variable and the value",
    (value) => {
      expect(() => driverPorts(value)).toThrow(
        `FORMWERK_E2E_DRIVER_PORT is not a port from 1 to 65534: „${value}“.`,
      );
    },
  );
});

describe("requireFreePorts", () => {
  const ports = { driver: 4446, native: 4447 };

  test("passes when nobody listens on either port", async () => {
    await expect(requireFreePorts(ports, async () => false)).resolves.toBeUndefined();
  });

  test("waits for a driver of the run before that still holds its port", async () => {
    let asked = 0;
    await expect(requireFreePorts(ports, async () => (asked += 1) < 3)).resolves.toBeUndefined();
  });

  test.each([4446, 4447])("fails when port %i is taken, e.g. by another run", async (taken) => {
    await expect(requireFreePorts(ports, async (port) => port === taken, 0)).rejects.toThrow(
      `Port ${taken} is already in use`,
    );
  });
});
