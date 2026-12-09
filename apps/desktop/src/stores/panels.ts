import { create } from "zustand";

export const usePanels = create<{ history: boolean; shortcuts: boolean }>()(() => ({
  history: false,
  shortcuts: false,
}));

export const toggleHistory = () => usePanels.setState(({ history }) => ({ history: !history }));
export const showShortcuts = () => usePanels.setState({ shortcuts: true });
