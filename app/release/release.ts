/**
 * What the release workflow (`.github/workflows/release.yml`, #534) decides: whether a tag may
 * be released, and the `latest.json` the installed apps ask for. Without files or network;
 * `cli.ts` reads and writes for it.
 */

/** The version of the package of this `Cargo.toml`, the only place that names it (#526). */
export function crateVersion(cargoToml: string): string {
  const version = /^\[package\]$[^[]*?^version\s*=\s*"([^"]+)"/m.exec(cargoToml)?.[1];
  if (version === undefined) {
    throw new Error("In app/src-tauri/Cargo.toml steht keine Version.");
  }
  return version;
}

/** Why `tag` must not be released, one sentence each; empty if it may. */
export function checkRelease(release: {
  tag: string;
  version: string;
  /** `plugins.updater.pubkey` of the Tauri configuration. */
  publicKey: string;
  /** The repository secrets a release needs, and whether each is set. */
  secrets: Record<string, boolean>;
}): string[] {
  const { tag, version, publicKey, secrets } = release;
  const problems: string[] = [];
  if (tag !== `v${version}`) {
    problems.push(
      `Der Tag ${tag} passt nicht zur Version ${version} in app/src-tauri/Cargo.toml. Erwartet ist der Tag v${version}.`,
    );
  }
  for (const [name, set] of Object.entries(secrets)) {
    if (!set) {
      problems.push(`Das Repository-Secret ${name} fehlt.`);
    }
  }
  if (publicKey.trim() === "") {
    problems.push(
      "Der öffentliche Update-Schlüssel fehlt in app/src-tauri/tauri.conf.json (plugins.updater.pubkey).",
    );
  }
  return problems;
}

/** The answer of the updater's address, as Tauri's updater plugin reads it. */
export interface UpdateInfo {
  version: string;
  notes: string;
  pub_date: string;
  platforms: Record<string, { url: string; signature: string }>;
}

/** Each platform with the name the updater asks for, its installer and its update package. */
const PLATFORMS = [
  // Under Windows, the installer itself is the update package.
  { name: "Windows", key: "windows-x86_64", installer: "x64-setup.exe", update: "x64-setup.exe" },
  {
    name: "macOS (Apple Silicon)",
    key: "darwin-aarch64",
    installer: "aarch64.dmg",
    update: "aarch64.app.tar.gz",
  },
  { name: "macOS (Intel)", key: "darwin-x86_64", installer: "x64.dmg", update: "x64.app.tar.gz" },
];

/**
 * The `latest.json` of a release with these `files`: their names, and for the signatures
 * (`.sig`) their content. Throws if a platform is not complete.
 */
export function updateInfo(
  release: { repository: string; version: string; date: Date; notes: string },
  files: Record<string, string>,
): UpdateInfo {
  const { repository, version, date, notes } = release;
  const platforms: UpdateInfo["platforms"] = {};
  for (const platform of PLATFORMS) {
    const update = `Formwerk_${version}_${platform.update}`;
    const signature = files[`${update}.sig`]?.trim() ?? "";
    const missing =
      [`Formwerk_${version}_${platform.installer}`, update].find((name) => !(name in files)) ??
      (signature === "" ? `${update}.sig` : undefined);
    if (missing !== undefined) {
      throw new Error(`${platform.name}: Es fehlt ${missing}.`);
    }
    platforms[platform.key] = {
      url: `https://github.com/${repository}/releases/download/v${version}/${update}`,
      signature,
    };
  }
  return { version, notes, pub_date: date.toISOString(), platforms };
}
