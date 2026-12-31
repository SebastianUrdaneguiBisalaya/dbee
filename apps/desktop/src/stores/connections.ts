import { create } from "zustand";

import { errorMessage } from "#lib/errors";
import { toast } from "@dbee/ui/components/sonner";

import {
  cancelOperation,
  closeSession,
  deleteConnection,
  listConnections,
  openSession,
  setAnalysis,
  type AiProvider,
  type Connection,
  type ConnectionId,
} from "../ipc";
import { forgetSchema, readSchema } from "./default-schema";
import { forgetDiagrams } from "./diagram";
import { withHostKey } from "./host-key";
import { forgetMetadata } from "./metadata";
import { leaveChat } from "./panels";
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
  /** Shows a connection and opens its session if needed. */
  open: (id: ConnectionId) => Promise<void>;
  /**
   * Opens the session of a connection if needed, without showing it. The
   * failure is null if it was disconnected meanwhile.
   */
  connect: (id: ConnectionId) => Promise<{ session: string } | { failure: string | null }>;
  disconnect: (id: ConnectionId) => Promise<void>;
  saved: (connection: Connection) => Promise<void>;
  /** Turns analysis mode on for the models of a provider, or off with null. */
  setAnalysis: (id: ConnectionId, provider: AiProvider | null) => Promise<void>;
  remove: (id: ConnectionId) => Promise<void>;
  /** Drops what is shown of a connection that no longer exists. */
  forget: (id: ConnectionId) => Promise<void>;
};

export const useConnections = create<State>()((set, get, store) => {
  const setLink = (id: ConnectionId, link: Link | undefined) =>
    set(({ links }) => ({ links: { ...links, [id]: link } }));

  const isCurrent = (id: ConnectionId, session: string) => {
    const link = get().links[id];
    return link !== undefined && link.status !== "failed" && link.session === session;
  };

  // Once it is no longer connecting.
  const settled = (id: ConnectionId) =>
    new Promise<Link | undefined>((resolve) => {
      const stop = store.subscribe(({ links }) => {
        if (links[id]?.status === "connecting") return;
        stop();
        resolve(links[id]);
      });
    });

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
      leaveChat();
      await get().connect(id);
    },

    connect: async (id) => {
      const known = get().links[id];
      const link = known?.status === "connecting" ? await settled(id) : known;
      if (link?.status === "connected") return { session: link.session };
      if (known?.status === "connecting") {
        return { failure: link?.status === "failed" ? link.message : null };
      }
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
          return { session };
        }
        await closeSession(session);
      } catch (error) {
        if (isCurrent(id, session)) {
          const failure = errorMessage(error);
          setLink(id, { status: "failed", message: failure });
          return { failure };
        }
      }
      return { failure: null };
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

    setAnalysis: async (id, provider) => {
      try {
        await setAnalysis(id, provider);
        set(({ connections }) => ({
          connections: connections.map((connection) =>
            connection.id === id ? { ...connection, analysis: provider } : connection,
          ),
        }));
      } catch (error) {
        toast.error(errorMessage(error));
        await get().load();
      }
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
