import { defineConfig } from "vitest/config";

// End-to-End-Tests der laufenden Desktop-App (ADR 0001, Seam D), einer je Meilenstein:
// `npm run e2e`, nur lokal, nicht in der CI. Sie steuern die App über tauri-driver und
// WebdriverIO; Voraussetzungen und Aufruf stehen in README.md unter „End-to-End-Test“.
export default defineConfig({
  test: {
    environment: "node",
    include: ["e2e/**/*.e2e.ts"],
    // Zeigt jeden Schritt der Demo, auch wenn alles grün ist.
    reporters: ["verbose"],
    // Eine App zur Zeit, weil ein Lauf ein Portpaar hat (e2e/driverPorts.ts): die Dateien laufen nacheinander,
    // die Schritte einer Demo nacheinander in einem Test.
    fileParallelism: false,
    // Die Meldung eines Schritts zeigt Erwartetes und Gefundenes ganz, nicht gekürzt.
    chaiConfig: { truncateThreshold: 0 },
    // Start der App mit OpenCascade und der WebView2 dauert einige Sekunden.
    testTimeout: 180_000,
    hookTimeout: 60_000,
  },
});
