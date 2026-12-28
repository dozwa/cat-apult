import "@fontsource-variable/hanken-grotesk/wght.css";
import "@fontsource-variable/literata/wght.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { startAppearance } from "./appearance";
import "./styles.css";

async function start() {
  // Unter Windows und Linux hat das Fenster eine eigene Titelleiste; oben braucht es keinen Platz für die Ampel.
  const agent = navigator.userAgent;
  if (/Windows/.test(agent)) document.documentElement.dataset.platform = "windows";
  else if (/Linux/.test(agent)) document.documentElement.dataset.platform = "linux";
  startAppearance();
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    const port = new URLSearchParams(location.search).get("bridge");
    if (port) (await import("./dev/bridge")).installBridge(port);
  }
  const { App } = await import("./App");
  createRoot(document.getElementById("root")!).render(<StrictMode><App /></StrictMode>);
}

void start();
