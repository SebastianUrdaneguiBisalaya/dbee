// Converts between the flat values of the form and the settings of a connection.

import type {
  Connection,
  ConnectionDraft,
  ConnectionParams,
  Environment,
  EnvironmentColor,
  SecretInput,
  TlsMode,
} from "../ipc";

export type FormValues = {
  kind: ConnectionParams["kind"];
  name: string;
  color: EnvironmentColor | null;
  environment: Environment | null;
  readOnly: boolean;
  host: string;
  port: number;
  database: string;
  user: string;
  tls: TlsMode;
  redisTls: boolean;
  rootCertificate: string;
  path: string;
  useSsh: boolean;
  sshHost: string;
  sshPort: number;
  sshUser: string;
  sshKey: string;
  password: string;
  removePassword: boolean;
  sshSecret: string;
  removeSshSecret: boolean;
  noTimeout: boolean;
  timeout: number;
};

export const defaultPorts = { postgres: 5432, mysql: 3306, redis: 6379 };

export const emptyValues: FormValues = {
  kind: "postgres",
  name: "",
  color: null,
  environment: null,
  readOnly: false,
  host: "localhost",
  port: defaultPorts.postgres,
  database: "",
  user: "",
  tls: "prefer",
  redisTls: false,
  rootCertificate: "",
  path: "",
  useSsh: false,
  sshHost: "",
  sshPort: 22,
  sshUser: "",
  sshKey: "",
  password: "",
  removePassword: false,
  sshSecret: "",
  removeSshSecret: false,
  noTimeout: false,
  timeout: 30,
};

export const toValues = (connection: Connection): FormValues => {
  const { name, color, environment, readOnly, params, ssh, queryTimeoutSeconds } = connection;
  const values: FormValues = {
    ...emptyValues,
    kind: params.kind,
    name,
    color,
    environment,
    readOnly,
    useSsh: ssh !== null,
    sshHost: ssh?.host ?? "",
    sshPort: ssh?.port ?? 22,
    sshUser: ssh?.user ?? "",
    sshKey: ssh?.key ?? "",
    noTimeout: queryTimeoutSeconds === null,
    timeout: queryTimeoutSeconds ?? 30,
  };
  switch (params.kind) {
    case "sqlite":
    case "duckdb":
      return { ...values, path: params.path };
    case "postgres":
    case "mysql":
      return {
        ...values,
        host: params.host,
        port: params.port,
        database: params.database,
        user: params.user,
        tls: params.tls,
        rootCertificate: params.rootCertificate ?? "",
      };
    case "redis":
      return {
        ...values,
        host: params.host,
        port: params.port,
        database: String(params.database),
        user: params.user ?? "",
        redisTls: params.tls,
        rootCertificate: params.rootCertificate ?? "",
      };
  }
};

const toParams = (values: FormValues): ConnectionParams => {
  const { host, port, database, user, tls, redisTls } = values;
  const certificate = values.rootCertificate || null;
  switch (values.kind) {
    case "sqlite":
    case "duckdb":
      return { kind: values.kind, path: values.path };
    case "postgres":
    case "mysql":
      return {
        kind: values.kind,
        host,
        port,
        database,
        user,
        tls,
        // A certificate hidden by the chosen mode is not sent.
        rootCertificate: tls === "verify-full" ? certificate : null,
      };
    case "redis":
      return {
        kind: "redis",
        host,
        port,
        database: Number(database || 0),
        user: user || null,
        tls: redisTls,
        rootCertificate: redisTls ? certificate : null,
      };
  }
};

const secret = (value: string, remove: boolean): SecretInput => {
  if (value) return { action: "set", value };
  return remove ? { action: "remove" } : { action: "keep" };
};

export const toRequest = (
  values: FormValues,
): { settings: ConnectionDraft; password: SecretInput; sshSecret: SecretInput } => ({
  settings: {
    name: values.name,
    color: values.color,
    environment: values.environment,
    readOnly: values.readOnly,
    params: toParams(values),
    ssh:
      values.useSsh && values.kind !== "sqlite" && values.kind !== "duckdb"
        ? {
            host: values.sshHost,
            port: values.sshPort,
            user: values.sshUser,
            key: values.sshKey || null,
          }
        : null,
    queryTimeoutSeconds: values.noTimeout ? null : values.timeout,
  },
  password: secret(values.password, values.removePassword),
  sshSecret: secret(values.sshSecret, values.removeSshSecret),
});
