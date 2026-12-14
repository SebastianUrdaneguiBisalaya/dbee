import { create } from "zustand";

import { errorMessage, isDbError } from "#lib/errors";

import {
  cancelOperation,
  clearDockerPath,
  createDockerDatabase,
  createSqliteDatabase,
  detectDocker,
  dockerImage,
  listLocalDatabases,
  pickDockerPath,
  planDatabaseRemoval,
  removeLocalDatabase,
  startDockerDatabase,
  stopDockerDatabase,
  type ConnectionId,
  type CreationStage,
  type Detection,
  type DockerEntry,
  type LocalDatabases,
  type NewDatabase,
  type RemovalPlan,
  type RemovalReport,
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

/** The removal being asked about or run. */
type Removal = {
  id: ConnectionId;
  name: string;
  /** Null until what would be deleted is known. */
  plan: RemovalPlan | null;
  /** Set when a removal did not finish. */
  report: RemovalReport | null;
  /** The running plan or removal. */
  operation: string | null;
  removing: boolean;
  error: string | null;
};

type ManageState = {
  /** Whether the dialog of local databases is shown. */
  open: boolean;
  list: LocalDatabases | null;
  loading: string | null;
  /** The database being started or stopped. */
  acting: ConnectionId | null;
  error: string | null;
  removal: Removal | null;
  show: () => Promise<void>;
  load: () => Promise<void>;
  /** Starts a stopped container, or stops a running one. */
  toggle: (entry: DockerEntry) => Promise<void>;
  /** Looks up what removing a database would delete, to ask about it. */
  askRemoval: (id: ConnectionId, name: string) => Promise<void>;
  /** Closes the connections that have the database open, then asks again. */
  disconnectRemoval: () => Promise<void>;
  confirmRemoval: () => Promise<void>;
  cancelRemoval: () => void;
  closeRemoval: () => void;
  close: () => void;
};

const closed = { list: null, loading: null, acting: null, error: null, removal: null };

export const useLocalDatabases = create<ManageState>()((set, get) => {
  // Nothing happens if the question was closed or asked again meanwhile.
  const update = (operation: string, change: Partial<Removal>) => {
    const { removal } = get();
    if (removal?.operation === operation) set({ removal: { ...removal, ...change } });
  };

  return {
    open: false,
    ...closed,

    show: async () => {
      set({ open: true, ...closed });
      await get().load();
    },

    load: async () => {
      const operation = crypto.randomUUID();
      set({ loading: operation });
      try {
        const list = await listLocalDatabases(operation);
        if (get().loading === operation) set({ list, loading: null });
      } catch (error) {
        if (get().loading === operation) set({ loading: null, error: errorMessage(error) });
      }
    },

    toggle: async ({ connection, container, status }) => {
      set({ acting: connection, error: null });
      try {
        const run = status === "running" ? stopDockerDatabase : startDockerDatabase;
        await run(crypto.randomUUID(), container);
      } catch (error) {
        set({ error: errorMessage(error) });
      }
      if (!get().open) return;
      set({ acting: null });
      await get().load();
    },

    askRemoval: async (id, name) => {
      const operation = crypto.randomUUID();
      const removal = { id, name, plan: null, report: null, removing: false, error: null };
      set({ removal: { ...removal, operation } });
      try {
        const plan = await planDatabaseRemoval(operation, id);
        update(operation, { plan, operation: null });
      } catch (error) {
        update(operation, { error: errorMessage(error), operation: null });
      }
    },

    disconnectRemoval: async () => {
      const { removal } = get();
      if (!removal?.plan || removal.operation) return;
      const { id, name, plan } = removal;
      const operation = crypto.randomUUID();
      set({ removal: { ...removal, plan: null, operation } });
      // A session that fails to close is dropped anyway, and the new plan tells.
      await Promise.allSettled(plan.open.map(useConnections.getState().disconnect));
      if (get().removal?.operation === operation) await get().askRemoval(id, name);
    },

    confirmRemoval: async () => {
      const { removal } = get();
      if (!removal?.plan || removal.operation) return;
      const operation = crypto.randomUUID();
      set({ removal: { ...removal, operation, removing: true, error: null } });
      try {
        const report = await removeLocalDatabase(operation, removal.id, true);
        // The connection goes first, so it may be gone even if the rest failed.
        if (report.removed.some((item) => item.kind === "connection")) {
          await useConnections.getState().forget(removal.id);
        }
        if (report.error) {
          update(operation, {
            report,
            error: errorMessage(report.error),
            operation: null,
            removing: false,
          });
        } else if (get().removal?.operation === operation) set({ removal: null });
      } catch (error) {
        update(operation, { error: errorMessage(error), operation: null, removing: false });
      }
      if (get().open) await get().load();
    },

    cancelRemoval: () => {
      const operation = get().removal?.operation;
      if (operation) void cancelOperation(operation);
    },

    closeRemoval: () => {
      get().cancelRemoval();
      set({ removal: null });
    },

    close: () => {
      get().cancelRemoval();
      const { loading } = get();
      if (loading) void cancelOperation(loading);
      set({ open: false, ...closed });
    },
  };
});
