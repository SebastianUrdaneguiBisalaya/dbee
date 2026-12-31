import type { AiProvider } from "../ipc";

/** Every provider, in the order they are shown. */
export const providers = [
  "openai",
  "anthropic",
  "gemini",
  "groq",
] as const satisfies readonly AiProvider[];

export const providerNames: Record<AiProvider, string> = {
  openai: "OpenAI",
  anthropic: "Anthropic",
  gemini: "Gemini",
  groq: "Groq",
};

/** Where each provider creates its API keys. */
export const keyPages: Record<AiProvider, string> = {
  openai: "platform.openai.com/api-keys",
  anthropic: "platform.claude.com/settings/keys",
  gemini: "aistudio.google.com/api-keys",
  groq: "console.groq.com/keys",
};
