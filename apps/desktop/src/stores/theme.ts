import { create } from "zustand";
import { persist } from "zustand/middleware";

import { setWindowTheme } from "../ipc";

export type Theme = "light" | "dark";

const systemDark = window.matchMedia("(prefers-color-scheme: dark)");

/** `theme` is null until the user picks one, and then the system's is followed. */
export const useTheme = create<{ theme: Theme | null; toggle: () => void }>()(
  persist(
    (set, get) => ({
      theme: null,
      toggle: () => set({ theme: resolve(get().theme) === "dark" ? "light" : "dark" }),
    }),
    { name: "dbee-theme" },
  ),
);

const resolve = (theme: Theme | null): Theme => theme ?? (systemDark.matches ? "dark" : "light");

const apply = () => {
  const { theme } = useTheme.getState();
  document.documentElement.classList.toggle("dark", resolve(theme) === "dark");
  // The native title bar follows; failing to do so is only cosmetic.
  setWindowTheme(theme).catch(console.warn);
};

useTheme.subscribe(apply);
systemDark.addEventListener("change", apply);
apply();
