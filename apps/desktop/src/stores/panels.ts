import { create } from "zustand";

export const usePanels = create<{
  history: boolean;
  shortcuts: boolean;
  /** Whether the AI chat takes the place of the connection. */
  chat: boolean;
  /** Whether the AI chat is next to the tabs. It and the history share a place. */
  assistant: boolean;
  /** Width of that chat in pixels, kept while it is closed. */
  assistantWidth: number;
}>()(() => ({
  history: false,
  shortcuts: false,
  chat: false,
  assistant: false,
  assistantWidth: 360,
}));

// The chat has no place for it, so asking for it leaves the chat.
export const toggleHistory = () =>
  usePanels.setState(({ history, chat }) => ({
    history: chat || !history,
    chat: false,
    assistant: false,
  }));
export const toggleAssistant = () =>
  usePanels.setState(({ assistant, chat }) => ({
    assistant: chat || !assistant,
    chat: false,
    history: false,
  }));
export const closeAssistant = () => usePanels.setState({ assistant: false });
export const toggleChat = () => usePanels.setState(({ chat }) => ({ chat: !chat }));
export const leaveChat = () => usePanels.setState({ chat: false });
export const showShortcuts = () => usePanels.setState({ shortcuts: true });
