# Test fixtures of the updater (TEST key, #530)

A key pair only for `tests/updates.rs`. It signs nothing that is ever distributed; the key of
the releases is another one (#533, #534), and only that one stands in `tauri.conf.json`.

- `TEST-key.pub`: the public TEST key, which the test puts into the configuration of its app.
- `TEST-package.bin`: the „update package“, a few bytes that are no program.
- `TEST-package.bin.sig`: its signature with the TEST key, for version 999.0.0.
- `TEST-package.bin.other-key.sig`: its signature with another key, the wrong signature.
- `TEST-package.bin.no-version.sig`: its signature with the TEST key that names no version.
- `TEST-package.bin.older-version.sig`: its signature with the TEST key for version 998.0.0.
- `demo-latest.json`: offers that package from `127.0.0.1:8123`, for step 4 of `demo-m17`
  (`app/README.md`): Formwerk refuses it, as it is not signed with the key of the releases.

The private keys were thrown away after signing. For a new package or version, make a new pair
with `tauri signer generate` and `tauri signer sign --app-version <version>` (left out for the
one without) and replace all of these files.
