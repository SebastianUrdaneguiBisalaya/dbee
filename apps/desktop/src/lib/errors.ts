import type { Error as DbError } from "../ipc";

export const isDbError = (error: unknown): error is DbError =>
  typeof error === "object" && error !== null && "kind" in error;

/** Text to show for a rejected command. */
export const errorMessage = (error: unknown): string => {
  if (!isDbError(error)) return String(error);
  switch (error.kind) {
    case "cancelled":
      return "Cancelled.";
    case "timeout":
      return "The operation timed out.";
    case "hostKeyChanged":
      return `The SSH host key of ${error.host}:${error.port} changed.`;
    case "unknownHostKey":
      return `The SSH host key of ${error.host}:${error.port} was not approved.`;
    default:
      return "message" in error ? error.message : error.kind;
  }
};
