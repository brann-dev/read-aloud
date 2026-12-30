import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  // Relative addresses: the pages are loaded from Tauri's own protocol, and later from a
  // plain HTTP server that may hand them out under any path.
  base: "./",
  plugins: [react()],
  // `tauri dev` prints Rust's errors in the same terminal: do not wipe them.
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    // The Tauri window is told this address, so another port would be a blank window.
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/target/**", "**/vendor/**", "**/crates/**", "**/src-tauri/**"] },
  },
  test: {
    include: ["src/**/*.test.{ts,tsx}", "scripts/**/*.test.mjs"],
  },
});
