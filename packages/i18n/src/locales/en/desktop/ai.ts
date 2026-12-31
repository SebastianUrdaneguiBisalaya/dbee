/** The AI providers and their models. */
export const ai = {
  title: "AI providers",
  description:
    "Use your own API key. It is kept in the credential store of your system and only sent to its provider.",
  sent: "When you ask about a database, the provider receives your messages, the names and types of its tables and columns, and the comments and descriptions written on them.",
  rows: "It only receives rows if you turn on analysis mode in a chat and allow them.",
  provider: "Provider",
  configured: "Configured",
  key: (provider: string) => `${provider} API key`,
  replace: "A key is saved. Type another to replace it",
  createKey: (page: string) => `Create a key at ${page}`,
  connecting: "Connecting to the provider…",
  test: "Test the key",
  remove: "Remove the key",
  model: "Model",
  search: "Search models…",
  recommended: "Recommended",
  others: "Other models",
  showAll: (count: number) => `Show ${count} more`,
  noModels: "No model found.",
  inUse: "In use",
  current: (model: string, provider: string) => `In use: ${model}, from ${provider}.`,
};
