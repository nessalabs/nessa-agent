# Feature: Local private credential file safety

## User intent

From [browser-window-credential.md](../../../docs/state/services/host/startup/browser-window-credential.md): `LocalFileCredentialSource` loads private owner tokens only for loopback endpoints and refuses remote URLs, and on Windows `windowsPrivateFile` enforces strict private ACLs and rejects hard links and inherited permissions.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| WINPRIV-001 | `LocalFileCredentialSource` reads loopback credentials and rejects non-loopback `wss://` targets, and on `win32` `windowsPrivateFile` rejects duplicate reserve, hard links, and inherited ACLs. | `spec-test: verification/eval/desktop/stories/windows-private-files.ts` |

## Scenarios

- `local-credential-source-loopback-and-private-file-acl` (`WINPRIV-001`): reserve/write a temporary private credential file, verify `LocalFileCredentialSource` loads it for `ws://127.0.0.1:7420/session` and rejects `wss://example.com/session`, and on `win32` assert hard-link and inherited-ACL refusals.
