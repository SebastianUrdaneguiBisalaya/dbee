# Security Policy

## Supported versions

dbee has no release yet. Once it does, only the latest release receives security fixes.

## Reporting a vulnerability

**Do not open a public issue.** Use [private vulnerability reporting](https://github.com/SebastianUrdaneguiBisalaya/dbee/security/advisories/new).

Include the affected version or commit, your operating system, steps to reproduce and the impact. Remove real credentials and data.

You will get a reply as soon as possible. Please allow time for a fix before disclosing.

## Scope

Of particular interest:

- Exposure of credentials in files, logs, errors, history or the interface
- Bypass of read-only mode or destructive-statement confirmation
- SQL injection in generated statements
- TLS or SSH host verification flaws
- Tampering with the update process
- Escalation from the webview to the system
