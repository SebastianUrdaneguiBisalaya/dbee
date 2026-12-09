import { HotkeysProvider } from "@usehotkeys/react";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { keymap } from "#lib/shortcuts";
import { TooltipProvider } from "@dbee/ui/components/tooltip";

import { App } from "./App";

import "@dbee/ui/globals.css";
import "./stores/theme";

const root = document.getElementById("root");
if (!root) throw new Error("Missing #root element");

createRoot(root).render(
  <StrictMode>
    <HotkeysProvider options={{ keymap }}>
      <TooltipProvider>
        <App />
      </TooltipProvider>
    </HotkeysProvider>
  </StrictMode>,
);
