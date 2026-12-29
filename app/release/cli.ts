/**
 * The two steps of the release workflow (#534), run by Node itself in `app/`:
 *
 * - `node release/cli.ts check [<Tag>]`: ends with an error if the tag must not be released.
 *   Without a tag, for the trial of a release, it only warns about what is missing. The
 *   secrets come as `true` or `false` in `HAS_<Name>`, never their values.
 * - `node release/cli.ts latest <Folder>`: writes `latest.json` beside the installers.
 */
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { checkRelease, crateVersion, updateInfo } from "./release.ts";

const SECRETS = [
  "FORMWERK_GITHUB_CLIENT_ID",
  "FORMWERK_GITHUB_CLIENT_SECRET",
  "TAURI_SIGNING_PRIVATE_KEY",
  "TAURI_SIGNING_PRIVATE_KEY_PASSWORD",
];

const [command, argument] = process.argv.slice(2);
const version = crateVersion(readFileSync("src-tauri/Cargo.toml", "utf8"));

if (command === "check") {
  const configuration = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8")) as {
    plugins: { updater: { pubkey: string } };
  };
  const problems = checkRelease({
    tag: argument ?? `v${version}`,
    version,
    publicKey: configuration.plugins.updater.pubkey,
    secrets: Object.fromEntries(
      SECRETS.map((name) => [name, process.env[`HAS_${name}`] === "true"]),
    ),
  });
  for (const problem of problems) {
    console.log(`::${argument === undefined ? "warning" : "error"}::${problem}`);
  }
  if (problems.length === 0) {
    console.log(`Formwerk ${version} kann veröffentlicht werden.`);
  } else if (argument !== undefined) {
    process.exit(1);
  }
} else if (command === "latest" && argument !== undefined) {
  const files = Object.fromEntries(
    readdirSync(argument).map((name) => [
      name,
      name.endsWith(".sig") ? readFileSync(join(argument, name), "utf8") : "",
    ]),
  );
  const repository = process.env.GITHUB_REPOSITORY ?? "ghostcrawler24/Formwerk";
  const info = updateInfo({ repository, version, date: new Date(), notes: "" }, files);
  writeFileSync(join(argument, "latest.json"), `${JSON.stringify(info, null, 2)}\n`);
  console.log(JSON.stringify(info, null, 2));
} else {
  console.error("Aufruf: node release/cli.ts check [<Tag>] | latest <Ordner>");
  process.exit(2);
}
