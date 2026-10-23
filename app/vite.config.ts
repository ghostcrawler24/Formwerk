import react from "@vitejs/plugin-react";
import { searchForWorkspaceRoot } from "vite";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  server: {
    // The mock reads the data the kernel supplies (line types, surface catalogue) from
    // `crates/project-kernel/data`, outside the app.
    fs: { allow: [searchForWorkspaceRoot(process.cwd()), "../crates/project-kernel/data"] },
  },
  build: {
    // three.js alone is about 600 kB; the app loads its one bundle from disk, not over a
    // network, so splitting it would gain nothing.
    chunkSizeWarningLimit: 1000,
  },
  test: {
    // UI-Tests laufen in jsdom, ohne Browser und ohne WebGL (ADR 0001, Seam C).
    environment: "jsdom",
    include: ["tests/**/*.test.{ts,tsx}"],
    setupFiles: ["tests/setup.ts"],
    // Großzügig, damit ein ausgelasteter Rechner (z. B. ein cargo-Build daneben) keinen
    // Test rot macht; ein Warten in einem Test gibt nach 10 s auf (tests/setup.ts).
    testTimeout: 60_000,
    hookTimeout: 60_000,
  },
});
