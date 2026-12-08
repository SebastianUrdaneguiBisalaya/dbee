// Generated from Rust by `bindings.rs`. Do not edit.

export type TlsMode = "disable" | "prefer" | "require" | "verify-full";

export type SshParams = { 
/**
 * Host name or address.
 */
host: string, 
/**
 * TCP port.
 */
port: number, 
/**
 * User to log in as.
 */
user: string, 
/**
 * Private key file. Without one, a password is used.
 */
key: string | null, };

export type ConnectionParams = { "kind": "postgres", 
/**
 * Host name or address.
 */
host: string, 
/**
 * TCP port.
 */
port: number, 
/**
 * Database name.
 */
database: string, 
/**
 * Role to log in as.
 */
user: string, 
/**
 * TLS behavior.
 */
tls: TlsMode, 
/**
 * PEM file with the authorities to trust instead of the system's, for
 * [`TlsMode::VerifyFull`]. Needed for private ones, such as Amazon RDS.
 */
rootCertificate: string | null, } | { "kind": "sqlite", 
/**
 * Path of the file.
 */
path: string, } | { "kind": "redis", 
/**
 * Host name or address.
 */
host: string, 
/**
 * TCP port.
 */
port: number, 
/**
 * Logical database number.
 */
database: number, 
/**
 * ACL user, if the server needs one.
 */
user: string | null, 
/**
 * Whether to use TLS. The server is always verified.
 */
tls: boolean, 
/**
 * PEM file with the authorities to trust instead of the system's.
 */
rootCertificate: string | null, };

export type EnvironmentColor = "red" | "orange" | "yellow" | "green" | "blue" | "purple";

export type ConnectionId = string;

export type ConnectionDraft = { 
/**
 * Name shown to the user.
 */
name: string, 
/**
 * Environment mark.
 */
color: EnvironmentColor | null, 
/**
 * Whether writes must be rejected.
 */
readOnly: boolean, 
/**
 * Where and how to connect.
 */
params: ConnectionParams, 
/**
 * SSH server to go through to reach it.
 */
ssh: SshParams | null, 
/**
 * Longest a query may run, in seconds. `None` means no limit.
 */
queryTimeoutSeconds: number | null, };

export type Connection = { 
/**
 * Stable identifier.
 */
id: ConnectionId, 
/**
 * Name shown to the user.
 */
name: string, 
/**
 * Environment mark.
 */
color: EnvironmentColor | null, 
/**
 * Whether writes must be rejected.
 */
readOnly: boolean, 
/**
 * Where and how to connect.
 */
params: ConnectionParams, 
/**
 * SSH server to go through to reach it.
 */
ssh: SshParams | null, 
/**
 * Longest a query may run, in seconds. `None` means no limit.
 */
queryTimeoutSeconds: number | null, };

export type SecretInput = { "action": "keep" } | { "action": "set", "value": string } | { "action": "remove" };

export type SavedSecrets = { password: boolean, ssh: boolean, };

export type PageRequest = { offset: number, limit: number, };

export type HistoryEntry = { 
/**
 * Identifier, increasing with time.
 */
id: number, 
/**
 * Statement, redacted if it carried credentials.
 */
statement: string, 
/**
 * When it ran, in milliseconds since the Unix epoch.
 */
executedAt: number, 
/**
 * How long it took, in milliseconds.
 */
durationMs: number, 
/**
 * Whether the database accepted it.
 */
succeeded: boolean, };

export type Error = { "kind": "connection", 
/**
 * Description safe to show to the user.
 */
message: string, } | { "kind": "unknownHostKey", 
/**
 * SSH server.
 */
host: string, 
/**
 * Its port.
 */
port: number, 
/**
 * SHA-256 fingerprint of the key it presented.
 */
fingerprint: string, } | { "kind": "hostKeyChanged", 
/**
 * SSH server.
 */
host: string, 
/**
 * Its port.
 */
port: number, 
/**
 * SHA-256 fingerprint of the new key.
 */
fingerprint: string, } | { "kind": "query", 
/**
 * Message reported by the database.
 */
message: string, 
/**
 * Database error code, such as a PostgreSQL SQLSTATE.
 */
code: string | null, } | { "kind": "invalidInput", 
/**
 * What is wrong with the input.
 */
message: string, } | { "kind": "storage", 
/**
 * What went wrong.
 */
message: string, } | { "kind": "importRow", 
/**
 * Line of the file where the row starts.
 */
line: number, 
/**
 * What is wrong with it.
 */
message: string, } | { "kind": "rowMismatch" } | { "kind": "readOnly" } | { "kind": "cancelled" } | { "kind": "timeout" };
