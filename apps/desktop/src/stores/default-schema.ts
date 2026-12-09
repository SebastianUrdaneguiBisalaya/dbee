import { create } from "zustand";

import { errorMessage } from "#lib/errors";
import { toast } from "@dbee/ui/components/sonner";

import { currentSchema, setSchema, type ConnectionId } from "../ipc";
import { messages } from "./locale";

/**
 * The schema unqualified names resolve to, per connection. Null for SQLite,
 * which has none. Every session of the connection follows it.
 */
export const useDefaultSchema = create<{ schemas: Partial<Record<ConnectionId, string | null>> }>()(
  () => ({ schemas: {} }),
);

const remember = (connection: ConnectionId, schema: string | null) =>
  useDefaultSchema.setState(({ schemas }) => ({ schemas: { ...schemas, [connection]: schema } }));

/** A new connection starts again from the default of the server. */
export const forgetSchema = (connection: ConnectionId) =>
  useDefaultSchema.setState(({ schemas }) => {
    const { [connection]: _, ...rest } = schemas;
    return { schemas: rest };
  });

/** Reads the default schema from the server the first time a session is open. */
export const readSchema = async (connection: ConnectionId, session: string) => {
  if (useDefaultSchema.getState().schemas[connection] !== undefined) return;
  try {
    const schema = await currentSchema({ operation: crypto.randomUUID(), session });
    if (useDefaultSchema.getState().schemas[connection] === undefined) remember(connection, schema);
  } catch {
    // Without it the bar only hides the selector.
  }
};

/** Gives a new session the schema the user chose for its connection. */
export const followSchema = async (connection: ConnectionId, session: string) => {
  const schema = useDefaultSchema.getState().schemas[connection];
  if (!schema) return;
  try {
    await setSchema({ operation: crypto.randomUUID(), session, schema });
  } catch (error) {
    toast.warning(messages().schema.useFailed(schema), { description: errorMessage(error) });
  }
};

/** Makes `schema` the default of every open session of the connection. */
export const applySchema = async (connection: ConnectionId, sessions: string[], schema: string) => {
  remember(connection, schema);
  const results = await Promise.allSettled(
    sessions.map((session) => setSchema({ operation: crypto.randomUUID(), session, schema })),
  );
  const failed = results.find((result) => result.status === "rejected");
  if (failed) {
    toast.error(messages().schema.useFailed(schema), { description: errorMessage(failed.reason) });
  }
};
