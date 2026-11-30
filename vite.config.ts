import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Configuration pour Tauri : port fixe, pas d'écran effacé (les erreurs Rust restent visibles),
// et la page est construite dans `dist-web/` (`dist/` sert déjà aux DMG et à l'appcast).
const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: {
      // Le Rust et l'ancien code Swift ne doivent pas relancer la page
      ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**", "**/Nuvora/**", "**/build/**"],
    },
  },
  build: {
    outDir: "dist-web",
    emptyOutDir: true,
    target: "safari16",
  },
});
