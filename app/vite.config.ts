import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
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
  },
});
