import { create } from "zustand";

import { errorMessage } from "#lib/errors";

import {
  cancelOperation,
  closeSession,
  deleteConnection,
  listConnections,
  openSession,
  type Connection,
  type ConnectionId,
} from "../ipc";
import { forgetSchema, readSchema } from "./default-schema";
import { forgetDiagrams } from "./diagram";
import { withHostKey } from "./host-key";
import { forgetMetadata } from "./metadata";
import { useRedis } from "./redis";
import { useTabs } from "./tabs";

/** The session of a connection, or why it could not be opened. */
export type Link =
  | { status: "connecting"; session: string; operation: string }
  | { status: "connected"; session: string }
  | { status: "failed"; message: string };

type State = {
  connections: Connection[];
  loadError: string | null;
  selected: ConnectionId | null;
  links: Partial<Record<ConnectionId, Link>>;
  /** The connection being edited, "new", or null when the form is closed. */
  editing: Connection | "new" | null;
  deleting: Connection | null;
  load: () => Promise<void>;
  /** Selects a connection and opens its session if needed. */
  open: (id: ConnectionId) => Promise<void>;
  disconnect: (id: ConnectionId) => Promise<void>;
  saved: (connection: Connection) => Promise<void>;
  remove: (id: ConnectionId) => Promise<void>;
  /** Drops what is shown of a connection that no longer exists. */
  forget: (id: ConnectionId) => Promise<void>;
};

export const useConnections = create<State>()((set, get) => {
  const setLink = (id: ConnectionId, link: Link | undefined) =>
    set(({ links }) => ({ links: { ...links, [id]: link } }));

  const isCurrent = (id: ConnectionId, session: string) => {
    const link = get().links[id];
    return link !== undefined && link.status !== "failed" && link.session === session;
  };

  return {
    connections: [],
    loadError: null,
    selected: null,
    links: {},
    editing: null,
    deleting: null,

    load: async () => {
      try {
        set({ connections: await listConnections(), loadError: null });
      } catch (error) {
        set({ loadError: errorMessage(error) });
      }
    },

    open: async (id) => {
      set({ selected: id });
      const status = get().links[id]?.status;
      if (status === "connecting" || status === "connected") return;
      const session = crypto.randomUUID();
      const operation = crypto.randomUUID();
      setLink(id, { status: "connecting", session, operation });
      try {
        await withHostKey((approvedFingerprint) =>
          openSession({ operation, session, id, database: null, approvedFingerprint }),
        );
        // Disconnected while it was still connecting.
        if (isCurrent(id, session)) {
          setLink(id, { status: "connected", session });
          void readSchema(id, session);
        } else await closeSession(session);
      } catch (error) {
        if (isCurrent(id, session)) {
          setLink(id, { status: "failed", message: errorMessage(error) });
        }
      }
    },

    disconnect: async (id) => {
      const link = get().links[id];
      setLink(id, undefined);
      useTabs.getState().closeConnection(id);
      forgetSchema(id);
      forgetMetadata(id);
      forgetDiagrams(id);
      useRedis.getState().close(id);
      if (link?.status === "connecting") await cancelOperation(link.operation);
      if (link?.status === "connected") await closeSession(link.session);
    },

    saved: async (connection) => {
      const wasOpen = get().links[connection.id] !== undefined;
      // An open session keeps the old settings, such as not being read-only.
      await get().disconnect(connection.id);
      await get().load();
      if (wasOpen) void get().open(connection.id);
    },

    remove: async (id) => {
      await get().disconnect(id);
      await deleteConnection(id);
      await get().forget(id);
    },

    forget: async (id) => {
      await get().disconnect(id);
      set(({ selected }) => ({ selected: selected === id ? null : selected }));
      await get().load();
    },
  };
});
