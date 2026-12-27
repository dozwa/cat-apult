import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Läuft in der WebView von Tauri. Im Entwicklungsmodus lädt Tauri die Seite von diesem Server.
// Port 5183, damit Lamella (5173) daneben laufen kann.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { host: "127.0.0.1", port: 5183, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: { target: "safari15", outDir: "dist" },
});
