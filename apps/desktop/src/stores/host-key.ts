import { create } from "zustand";

import { isDbError } from "#lib/errors";

import type { Error as DbError } from "../ipc";

export type HostKeyError = Extract<DbError, { kind: "unknownHostKey" | "hostKeyChanged" }>;

/** The SSH host key waiting for the user's answer. */
export const useHostKey = create<{
  prompt: { error: HostKeyError; answer: (approved: boolean) => void } | null;
}>()(() => ({ prompt: null }));

const ask = (error: HostKeyError) =>
  new Promise<boolean>((resolve) => {
    // A newer question replaces the old one, which counts as refused.
    useHostKey.getState().prompt?.answer(false);
    useHostKey.setState({
      prompt: {
        error,
        answer: (approved) => {
          useHostKey.setState({ prompt: null });
          resolve(approved);
        },
      },
    });
  });

/**
 * Runs `connect`, asking about an unknown host key and retrying if approved.
 * A changed key is only reported: it can never be accepted here.
 */
export const withHostKey = async (connect: (approved: string | null) => Promise<void>) => {
  try {
    await connect(null);
  } catch (error) {
    if (!isDbError(error)) throw error;
    if (error.kind === "hostKeyChanged") {
      await ask(error);
      throw error;
    }
    if (error.kind !== "unknownHostKey" || !(await ask(error))) throw error;
    await connect(error.fingerprint);
  }
};
