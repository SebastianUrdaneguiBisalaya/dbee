import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { TooltipProvider } from "@dbee/ui/components/tooltip";

import { App } from "./App";

import "@dbee/ui/globals.css";
import "./stores/theme";

const root = document.getElementById("root");
if (!root) throw new Error("Missing #root element");

createRoot(root).render(
  <StrictMode>
    <TooltipProvider>
      <App />
    </TooltipProvider>
  </StrictMode>,
);
