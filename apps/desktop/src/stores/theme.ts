import { create } from "zustand";
import { persist } from "zustand/middleware";

import { setWindowTheme } from "../ipc";

export type Theme = "light" | "dark";

const systemDark = window.matchMedia("(prefers-color-scheme: dark)");

type State = {
  /** Null until the user picks one, and then the system's is followed. */
  theme: Theme | null;
  systemDark: boolean;
  toggle: () => void;
};

export const useTheme = create<State>()(
  persist(
    (set, get) => ({
      theme: null,
      systemDark: systemDark.matches,
      toggle: () => set({ theme: isDark(get()) ? "light" : "dark" }),
    }),
    { name: "dbee-theme", partialize: ({ theme }) => ({ theme }) },
  ),
);

/** Whether the app is shown dark. */
export const isDark = (state: State) =>
  state.theme === null ? state.systemDark : state.theme === "dark";

const apply = () => {
  const state = useTheme.getState();
  document.documentElement.classList.toggle("dark", isDark(state));
  // The native title bar follows; failing to do so is only cosmetic.
  setWindowTheme(state.theme).catch(console.warn);
};

useTheme.subscribe(apply);
systemDark.addEventListener("change", ({ matches }) => useTheme.setState({ systemDark: matches }));
apply();
