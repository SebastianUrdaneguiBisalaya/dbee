import type { Error as DbError } from "../ipc";
import { messages } from "../stores/locale";

export const isDbError = (error: unknown): error is DbError =>
  typeof error === "object" && error !== null && "kind" in error;

/** Text to show for a rejected command. */
export const errorMessage = (error: unknown): string => {
  if (!isDbError(error)) return String(error);
  const t = messages().app.errors;
  switch (error.kind) {
    case "cancelled":
      return t.cancelled;
    case "timeout":
      return t.timeout;
    case "fileExists":
      return t.fileExists;
    case "dockerNotInstalled":
      return t.dockerNotInstalled;
    case "dockerNotRunning":
      return t.dockerNotRunning;
    case "docker":
      return t.docker(error.message);
    case "aiKeyRejected":
      return t.aiKeyRejected;
    case "aiLimited":
      return t.aiLimited;
    case "aiUnreachable":
      return t.aiUnreachable;
    case "aiFailed":
      return t.aiFailed(error.status);
    case "multipleStatements":
      return t.multipleStatements;
    case "hostKeyChanged":
      return t.hostKeyChanged(`${error.host}:${error.port}`);
    case "unknownHostKey":
      return t.unknownHostKey(`${error.host}:${error.port}`);
    default:
      return "message" in error ? error.message : error.kind;
  }
};
