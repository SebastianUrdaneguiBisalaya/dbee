import { create } from "zustand";

export const usePanels = create<{
  history: boolean;
  shortcuts: boolean;
  /** Whether the AI chat takes the place of the connection. */
  chat: boolean;
}>()(() => ({
  history: false,
  shortcuts: false,
  chat: false,
}));

// The chat has no place for it, so asking for it leaves the chat.
export const toggleHistory = () =>
  usePanels.setState(({ history, chat }) => ({ history: chat || !history, chat: false }));
export const toggleChat = () => usePanels.setState(({ chat }) => ({ chat: !chat }));
export const leaveChat = () => usePanels.setState({ chat: false });
export const showShortcuts = () => usePanels.setState({ shortcuts: true });
