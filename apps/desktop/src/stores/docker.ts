import { create } from "zustand";

import { errorMessage, isDbError } from "#lib/errors";

import {
  cancelOperation,
  clearDockerPath,
  createDockerDatabase,
  createSqliteDatabase,
  detectDocker,
  dockerImage,
  pickDockerPath,
  type CreationStage,
  type Detection,
  type NewDatabase,
} from "../ipc";
import { useConnections } from "./connections";

type State = {
  /** Whether the dialog to create a database is shown. */
  open: boolean;
  /** Whether a database file is being created. */
  saving: boolean;
  /** Null until Docker has been looked for. */
  detection: Detection | null;
  /** The running operation. */
  busy: string | null;
  /** What a running creation is doing. */
  stage: CreationStage | "checking" | null;
  error: string | null;
  /** A creation waiting for the user to allow the download of its image. */
  pending: { image: string; request: NewDatabase } | null;
  /** Opens the dialog and looks for Docker. */
  show: () => Promise<void>;
  detect: () => Promise<void>;
  pickPath: () => Promise<void>;
  /** Forgets the chosen path and looks again. */
  detectAutomatically: () => Promise<void>;
  create: (request: NewDatabase) => Promise<void>;
  /** Creates an SQLite file, which does not need Docker. */
  createFile: (name: string) => Promise<void>;
  /** Downloads the image of the pending creation and goes on with it. */
  confirmPull: () => Promise<void>;
  cancel: () => void;
  close: () => void;
};

const idle = {
  saving: false,
  detection: null,
  busy: null,
  stage: null,
  error: null,
  pending: null,
};

export const useDocker = create<State>()((set, get) => {
  const start = (stage: State["stage"] = null) => {
    const operation = crypto.randomUUID();
    set({ busy: operation, stage, error: null });
    return operation;
  };

  // False once the dialog was closed or another operation replaced this one.
  const isCurrent = (operation: string) => get().busy === operation;

  const fail = (operation: string, error: unknown) => {
    if (!isCurrent(operation)) return;
    // A cancellation is what was asked, not something to report.
    const cancelled = isDbError(error) && error.kind === "cancelled";
    set({ busy: null, stage: null, error: cancelled ? null : errorMessage(error) });
  };

  const run = async (request: NewDatabase, pull: boolean) => {
    const operation = start("starting");
    try {
      const connection = await createDockerDatabase({ ...request, operation, pull }, (stage) => {
        if (isCurrent(operation)) set({ stage });
      });
      const current = isCurrent(operation);
      // Listed even if it was cancelled too late to stop it.
      await useConnections.getState().saved(connection);
      if (!current) return;
      set({ open: false, ...idle });
      void useConnections.getState().open(connection.id);
    } catch (error) {
      fail(operation, error);
    }
  };

  return {
    open: false,
    ...idle,

    show: async () => {
      set({ open: true, ...idle });
      await get().detect();
    },

    detect: async () => {
      set({ detection: null });
      const operation = start();
      try {
        const detection = await detectDocker(operation);
        if (isCurrent(operation)) set({ detection, busy: null });
      } catch (error) {
        fail(operation, error);
      }
    },

    pickPath: async () => {
      const operation = start();
      try {
        const detection = await pickDockerPath(operation);
        // Null when the picker was dismissed, which changes nothing.
        if (isCurrent(operation)) set({ busy: null, ...(detection && { detection }) });
      } catch (error) {
        fail(operation, error);
      }
    },

    detectAutomatically: async () => {
      const operation = start();
      try {
        await clearDockerPath();
        if (isCurrent(operation)) await get().detect();
      } catch (error) {
        fail(operation, error);
      }
    },

    create: async (request) => {
      const operation = start("checking");
      try {
        const image = await dockerImage(operation, request.engine);
        if (!isCurrent(operation)) return;
        if (image.present) await run(request, false);
        else set({ busy: null, stage: null, pending: { image: image.name, request } });
      } catch (error) {
        fail(operation, error);
      }
    },

    createFile: async (name) => {
      set({ saving: true, error: null });
      try {
        const connection = await createSqliteDatabase(name);
        // Null when the save dialog was dismissed.
        if (connection) {
          await useConnections.getState().saved(connection);
          set({ open: false, ...idle });
          void useConnections.getState().open(connection.id);
        } else set({ saving: false });
      } catch (error) {
        set({ saving: false, error: errorMessage(error) });
      }
    },

    confirmPull: async () => {
      const { pending } = get();
      if (!pending) return;
      set({ pending: null });
      await run(pending.request, true);
    },

    cancel: () => {
      const { busy } = get();
      if (busy) void cancelOperation(busy);
    },

    close: () => {
      get().cancel();
      set({ open: false, ...idle });
    },
  };
});
