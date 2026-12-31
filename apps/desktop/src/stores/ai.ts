import { create } from "zustand";

import { errorMessage, isDbError } from "#lib/errors";

import {
  aiSettings,
  cancelOperation,
  chooseAiModel,
  deleteAiKey,
  listAiModels,
  saveAiKey,
  type AiChoice,
  type AiModel,
  type AiProvider,
} from "../ipc";

type State = {
  /** Whether the settings are shown. */
  open: boolean;
  /** The provider being configured. */
  provider: AiProvider;
  /** Providers with a saved key, or null until they are read. */
  configured: AiProvider[] | null;
  /** The model in use. */
  choice: AiChoice | null;
  models: Partial<Record<AiProvider, AiModel[]>>;
  /** Why the models of a provider could not be read. */
  failures: Partial<Record<AiProvider, string>>;
  /** The running operation. */
  busy: string | null;
  error: string | null;
  /** Reads what is configured, without opening the settings. */
  read: () => Promise<void>;
  /** Reads the models of every configured provider that are not known yet. */
  loadModels: () => Promise<void>;
  /** Opens the settings with the provider in use. */
  show: () => Promise<void>;
  select: (provider: AiProvider) => void;
  /** Saves the key if the provider accepts it. False if it was not saved. */
  save: (key: string) => Promise<boolean>;
  /** Reads the models of the provider, which also tests its key. */
  load: () => Promise<void>;
  remove: () => Promise<void>;
  /** `provider` is the one being configured unless it is given. */
  choose: (model: string, provider?: AiProvider) => Promise<void>;
  close: () => void;
};

export const useAi = create<State>()((set, get) => {
  const stop = () => {
    const { busy } = get();
    if (busy) void cancelOperation(busy);
  };

  // Runs one operation at a time. False if it failed or another replaced it.
  const run = async (action: (operation: string) => Promise<Partial<State>>) => {
    stop();
    const operation = crypto.randomUUID();
    set({ busy: operation, error: null });
    try {
      // Applied even if it was replaced, because it was done anyway.
      set(await action(operation));
      if (get().busy !== operation) return false;
      set({ busy: null });
      return true;
    } catch (error) {
      if (get().busy !== operation) return false;
      // A cancellation is what was asked, not something to report.
      const cancelled = isDbError(error) && error.kind === "cancelled";
      set({ busy: null, error: cancelled ? null : errorMessage(error) });
      return false;
    }
  };

  const withModels = (provider: AiProvider, models: AiModel[]) => ({
    models: { ...get().models, [provider]: models },
  });

  return {
    open: false,
    provider: "openai",
    configured: null,
    choice: null,
    models: {},
    failures: {},
    busy: null,
    error: null,

    read: async () => {
      try {
        set({ ...(await aiSettings()), error: null });
      } catch (error) {
        set({ error: errorMessage(error) });
      }
    },

    loadModels: async () => {
      const { configured, models } = get();
      set({ failures: {} });
      await Promise.all(
        (configured ?? [])
          .filter((provider) => !models[provider])
          .map(async (provider) => {
            try {
              const operation = crypto.randomUUID();
              set(withModels(provider, await listAiModels({ operation, provider })));
            } catch (error) {
              const failure = errorMessage(error);
              set(({ failures }) => ({ failures: { ...failures, [provider]: failure } }));
            }
          }),
      );
    },

    show: async () => {
      set({ open: true });
      if (!(await run(aiSettings))) return;
      const { choice, configured, provider, select } = get();
      select(choice?.provider ?? configured?.[0] ?? provider);
    },

    select: (provider) => {
      stop();
      set({ provider, busy: null, error: null });
      const { configured, models } = get();
      if (configured?.includes(provider) && !models[provider]) void get().load();
    },

    save: async (key) => {
      const { provider } = get();
      const saved = await run(async (operation) => {
        const models = await saveAiKey({ operation, provider, key });
        const others = (get().configured ?? []).filter((other) => other !== provider);
        return { ...withModels(provider, models), configured: [...others, provider] };
      });
      const first = get().models[provider]?.[0];
      // The first key works at once, without having to choose a model.
      if (saved && !get().choice && first) await get().choose(first.id);
      return saved;
    },

    load: async () => {
      const { provider } = get();
      await run(async (operation) =>
        withModels(provider, await listAiModels({ operation, provider })),
      );
    },

    remove: async () => {
      const { provider } = get();
      await run(async () => {
        await deleteAiKey(provider);
        const { choice, configured, models } = get();
        return {
          configured: (configured ?? []).filter((other) => other !== provider),
          models: { ...models, [provider]: undefined },
          choice: choice?.provider === provider ? null : choice,
        };
      });
    },

    choose: async (model, provider = get().provider) => {
      const choice = { provider, model };
      await run(async () => {
        await chooseAiModel(choice);
        return { choice };
      });
    },

    close: () => {
      stop();
      set({ open: false, busy: null, error: null });
    },
  };
});
