//! Tauri's build step: reads `tauri.conf.json`, checks the capabilities and, on Windows,
//! embeds the icon and the application manifest.

use std::env;
use std::fs;
use std::path::PathBuf;

/// Tauri's application manifest on Windows (tauri-build's `windows-app-manifest.xml`):
/// Tauri calls functions of the Common Controls 6 (e.g. `TaskDialogIndirect`), which
/// Windows loads only for programs that ask for them in their manifest.
const COMMON_CONTROLS_MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
</assembly>
"#;

fn main() {
    // Tauri links the Visual C++ runtime statically by default and drops the dynamic one
    // from the link. OpenCascade and the C++ bridge of opencascade-rs are built against the
    // dynamic runtime (/MD), like every other program of the workspace, so the app keeps
    // it too.
    let windows = tauri_build::WindowsAttributes::new().static_vc_runtime(false);
    let attributes = tauri_build::Attributes::new().windows_attributes(windows);
    tauri_build::try_build(attributes).expect("tauri-build failed");

    embed_manifest_in_tests();
}

/// tauri-build embeds the manifest only in the app itself. A test program links Tauri
/// too and without the manifest does not even start (`STATUS_ENTRYPOINT_NOT_FOUND`), so
/// the linker embeds the same manifest in every test program.
fn embed_manifest_in_tests() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" || target_env != "msvc" {
        return;
    }
    let manifest =
        PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("tests.manifest");
    fs::write(&manifest, COMMON_CONTROLS_MANIFEST).expect("the manifest should be writable");
    println!("cargo:rustc-link-arg-tests=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-tests=/MANIFESTINPUT:{}",
        manifest.display()
    );
}
