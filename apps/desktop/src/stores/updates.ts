import { create } from "zustand";

import { errorMessage, isDbError } from "#lib/errors";

import { cancelOperation, checkUpdate, installUpdate, type UpdateStatus } from "../ipc";

type State = {
  open: boolean;
  status: UpdateStatus | null;
  /** The running check or installation. */
  busy: string | null;
  /** Share of the download done, from 0 to 100, once installing. */
  progress: number | null;
  error: string | null;
  /** Opens the dialog and looks for a new version. */
  check: () => Promise<void>;
  install: () => Promise<void>;
  cancel: () => void;
};

export const useUpdates = create<State>()((set, get) => {
  // A cancellation is what was asked, not something to report.
  const fail = (error: unknown) =>
    set({
      busy: null,
      progress: null,
      error: isDbError(error) && error.kind === "cancelled" ? null : errorMessage(error),
    });

  return {
    open: false,
    status: null,
    busy: null,
    progress: null,
    error: null,

    check: async () => {
      set({ open: true });
      if (get().busy) return;
      const operation = crypto.randomUUID();
      set({ busy: operation, status: null, error: null });
      try {
        const status = await checkUpdate(operation);
        set({ busy: null, status });
      } catch (error) {
        fail(error);
      }
    },

    install: async () => {
      if (get().busy) return;
      const operation = crypto.randomUUID();
      set({ open: true, busy: operation, progress: 0, error: null });
      try {
        await installUpdate(operation, ({ downloaded, total }) => {
          if (total) set({ progress: Math.min(100, Math.floor((downloaded / total) * 100)) });
        });
      } catch (error) {
        fail(error);
      }
    },

    cancel: () => {
      const { busy } = get();
      if (busy) void cancelOperation(busy);
    },
  };
});
