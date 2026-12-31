import { ai } from "./ai";
import { app } from "./app";
import { chat } from "./chat";
import { common } from "./common";
import { connections } from "./connections";
import { diagram } from "./diagram";
import { docker } from "./docker";
import { query } from "./query";
import { redis } from "./redis";
import { schema } from "./schema";
import { tabs } from "./tabs";

/** English copy of the desktop app, grouped like its views. */
export const desktop = {
  common,
  app,
  connections,
  schema,
  tabs,
  query,
  redis,
  diagram,
  docker,
  ai,
  chat,
};
