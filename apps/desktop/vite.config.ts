import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Tauri expects a fixed port and prints its own logs.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  // The CSP rejects inlined `data:` assets.
  build: { assetsInlineLimit: 0 },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
