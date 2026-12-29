import { describe, expect, test } from "vitest";

import { checkRelease, crateVersion, updateInfo } from "../release/release";

const cargoToml = `[package]
name = "formwerk-desktop"
version = "0.1.1"
rust-version = "1.90"

[dependencies]
tauri = { version = "=2.12.4" }
`;

const ready = {
  tag: "v0.1.1",
  version: "0.1.1",
  publicKey: "dW50cnVzdGVk",
  secrets: { FORMWERK_GITHUB_CLIENT_ID: true, TAURI_SIGNING_PRIVATE_KEY: true },
};

describe("before building", () => {
  test("the version is the one of the package, not of a dependency", () => {
    expect(crateVersion(cargoToml)).toBe("0.1.1");
  });

  test("a tag of the version with everything set up may be released", () => {
    expect(checkRelease(ready)).toEqual([]);
  });

  test("a tag of another version is refused, naming both", () => {
    expect(checkRelease({ ...ready, tag: "v0.1.2" })).toEqual([
      "Der Tag v0.1.2 passt nicht zur Version 0.1.1 in app/src-tauri/Cargo.toml. Erwartet ist der Tag v0.1.1.",
    ]);
  });

  test("everything that is missing is named at once", () => {
    expect(
      checkRelease({
        ...ready,
        publicKey: "",
        secrets: { FORMWERK_GITHUB_CLIENT_ID: false, TAURI_SIGNING_PRIVATE_KEY: false },
      }),
    ).toEqual([
      "Das Repository-Secret FORMWERK_GITHUB_CLIENT_ID fehlt.",
      "Das Repository-Secret TAURI_SIGNING_PRIVATE_KEY fehlt.",
      "Der öffentliche Update-Schlüssel fehlt in app/src-tauri/tauri.conf.json (plugins.updater.pubkey).",
    ]);
  });
});

describe("latest.json", () => {
  const files = {
    "Formwerk_0.1.1_x64-setup.exe": "",
    "Formwerk_0.1.1_x64-setup.exe.sig": "windows-signature\n",
    "Formwerk_0.1.1_aarch64.dmg": "",
    "Formwerk_0.1.1_aarch64.app.tar.gz": "",
    "Formwerk_0.1.1_aarch64.app.tar.gz.sig": "arm-signature",
    "Formwerk_0.1.1_x64.dmg": "",
    "Formwerk_0.1.1_x64.app.tar.gz": "",
    "Formwerk_0.1.1_x64.app.tar.gz.sig": "intel-signature",
  };
  const release = {
    repository: "ghostcrawler24/Formwerk",
    version: "0.1.1",
    date: new Date("2027-01-04T10:00:00Z"),
    notes: "Neu: …",
  };
  const address = "https://github.com/ghostcrawler24/Formwerk/releases/download/v0.1.1/";

  test("names version, date, and for each platform its package and signature", () => {
    expect(updateInfo(release, files)).toEqual({
      version: "0.1.1",
      notes: "Neu: …",
      pub_date: "2027-01-04T10:00:00.000Z",
      platforms: {
        "windows-x86_64": {
          url: `${address}Formwerk_0.1.1_x64-setup.exe`,
          signature: "windows-signature",
        },
        "darwin-aarch64": {
          url: `${address}Formwerk_0.1.1_aarch64.app.tar.gz`,
          signature: "arm-signature",
        },
        "darwin-x86_64": {
          url: `${address}Formwerk_0.1.1_x64.app.tar.gz`,
          signature: "intel-signature",
        },
      },
    });
  });

  test.each([
    ["Formwerk_0.1.1_x64-setup.exe", "Windows"],
    ["Formwerk_0.1.1_aarch64.app.tar.gz.sig", "macOS (Apple Silicon)"],
    ["Formwerk_0.1.1_x64.dmg", "macOS (Intel)"],
  ])("without %s there is no release", (missing, platform) => {
    const rest = Object.fromEntries(Object.entries(files).filter(([name]) => name !== missing));
    expect(() => updateInfo(release, rest)).toThrow(`${platform}: Es fehlt ${missing}.`);
  });

  test("an empty signature counts as missing", () => {
    const name = "Formwerk_0.1.1_x64-setup.exe.sig";
    expect(() => updateInfo(release, { ...files, [name]: "\n" })).toThrow(
      `Windows: Es fehlt ${name}.`,
    );
  });
});
