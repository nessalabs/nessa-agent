# Feature: Organization GitHub App registration contract

## User intent

From [github-app-registration.md](../../../docs/state/services/gateway/github-app-registration.md): reading the organization's GitHub App state reports unregistered before manifest registration completes, and creating a `github_app` connector before an App is registered is refused.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| TEAMGHAPP-001 | `githubApp.get` reports unregistered on a fresh gateway and `connectors.create` for `github_app` is refused until an organization GitHub App is registered. | `spec-test: verification/eval/desktop/stories/team-github-app.ts` |

## Scenarios

- `github-app-read-and-connector-create-require-registration` (`TEAMGHAPP-001`): connect to the local gateway, verify `client.organization.getGithubApp()` reports `registered: false`, and verify `connectors.create` with `kind: "github_app"` is rejected.
