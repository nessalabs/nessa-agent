# Feature: Settings for all environments or one

## User intent

A person with several environments (this Mac, a cloud box, a joined organization) sets something once and has it everywhere, or picks one environment and changes it only there. The picker sits on the page title's row, its right edge on the cards' right edge, and starts on all environments. The environment's name appears only there (Saurav, 2026-12-22: "move it to right side of the settings header and remove that this mac or whatever that appears twice … show on all level and per environment"; "all environment should be in the same level as accounts and aligned properly to the irght where those cards are aligned").

An environment is one gateway in the window's registry (`DesktopGatewayRegistry`). The registry owns the list, names and connection states; Settings keeps only which one is picked, while it is open.

## What each page offers

`settings/model/environment-reach.ts` classifies every page, so a new page does not compile without an answer.

| Reach | Pages | Picker |
| --- | --- | --- |
| every | Chat | All environments, then each one |
| one | Accounts, Installed agents, MCP servers, Webhooks | Each environment; starts on the workspace the window is in |
| window | Appearance, Workspace, Plugins, Terminal, Browser, Teams, Security, Devices, Privacy and permissions, Advanced, About, and the Team tab (People, Groups, Usage and limits, Details, Company) | None; the Team tab names its team ([WORKSP-005](workspaces.md)) |

An organization's gateway makes no worktrees for chats, so the Worktrees setting on Chat leaves it out: it is not asked, because its answer could only be that it has none, and the setting is not shown while that environment is picked ([SHAREDISK-006](../gateway/share-disk-space.md)).

"All environments" is offered only where a change can reach all of them. A sign-in or an installed program belongs to one environment, so those pages name it. Usage and limits is listed only when the workspace the window is in lets the person read it (USAGE-006). A setting only this Mac has, such as Voice, is found by search from any environment and opens on this Mac, for that visit only: the pick is as it was on the next page. With a single environment there is nothing to pick and no picker.

## Rules

- **SETENV-001** [property]: The picker offers exactly the environments its page can change, offers "All environments" only on a page whose values every environment keeps, is absent when fewer than two environments can be picked, and always shows an environment that is still listed. A picked environment that goes away falls back to the page's start.
- **SETENV-002** [property]: One change goes to every environment chosen and connected, and to no other. Each environment has at most one change in flight; changes made meanwhile are sent after it, together. When everything has answered, each connected environment holds the last value asked of it or is named as having missed it. An answer older than the environment's newest request changes nothing.
- **SETENV-003** [property]: On all environments, a setting shows a value only when every connected environment that has answered holds it. Otherwise it shows no value and names the environments that differ from this Mac, or from the first that answered when this Mac has not. On one environment, a value no other answered environment holds says "Only on" its name.
- **SETENV-004**: An environment that was offline, or whose save failed, is named under the setting as having missed the change, until it holds the value or takes a later change of that setting. A missed change is not sent later by itself.
  Required scenarios: offline-is-named, failed-save-is-named, back-with-the-value-clears
- **SETENV-005**: Picking an environment on a page of one environment reads and changes that environment only, and does not switch the window's workspace. Installed agents asks that environment which agents it knows, rather than using this Mac's list.
  Required scenarios: one-page-follows-pick, workspace-unchanged
- **SETENV-006**: The picker's right edge is on the cards' right edge and it is centred on the page title, at desktop and narrow widths; the title, the bar and the sidebar do not repeat the environment's name; with the sidebar hidden, a Close Settings button is at the right of the bar and there is no back arrow.
  Required scenarios: picker-lines-up, sidebar-hidden-closes

## State and ordering

One record per environment, stepped by `stepEnvironments` in `environment-values.ts`. The records live as long as the window, so leaving the page or closing Settings does not forget a missed change. `token` numbers its newest request; an answer carries the token it was asked under.

| Event | When | Next | Request |
| --- | --- | --- | --- |
| listed, connected | new, or back from offline | reading | read |
| listed, offline | was connected | in-flight and waiting changes become missed; token moves on, so a late answer is dropped | none |
| no longer listed | any | record removed; if listed again its requests are numbered after every earlier one, so a late answer is dropped | none |
| change | offline | the change is missed | none |
| change | connected, nothing in flight | in flight; a read under way is outdated | change |
| change | connected, one in flight | merged into the waiting change | none |
| read answered | token is newest | value known; missed fields it satisfies are cleared | none |
| read failed | token is newest | unread | none |
| change answered | token is newest | value known; the waiting change goes in flight, if any | change, if any |
| change failed | token is newest | the change is missed; the waiting change goes in flight, else reading | change or read |
| read again (the page is shown, or Reload) | connected, nothing in flight or being read | reading, the known value still shown | read |
| any answer | token is older | unchanged | none |

The value shown while a change is in flight is the one asked for. A failed request is final: the gateway does not apply it after refusing it or after its connection closed. Because a refused answer may still have been kept, the environment is read again.

A step is O(environments × fields) in time; the state is O(environments × fields) in space.

## Owners

- Environments, names, connection: `DesktopGatewayRegistry`.
- The workspace the window is in: `ActiveWorkspaceController`. An environment pick never writes it; Settings › Teams and the team named in the Team tab switch it through the controller ([WORKSP-005](workspaces.md)).
- A gateway's client by id: `clientOf` in `src/desktop/dependencies.ts`.
- Who may change a setting: each environment's own gateway, through its Cedar policy.

## Verification

- `src/desktop/settings/model/environment-reach.test.ts`: SETENV-001.
- `src/desktop/settings/model/environment-values.test.ts`: SETENV-002 and SETENV-003, every reachable state of one environment with its requests, and negative controls that break each guard.
- `src/desktop/settings/application/environment-settings.test.ts`: the port's contract against the stand-in and the gateway adapter, and SETENV-004.
- `src/desktop/settings/ui/environment-picker.test.tsx`: SETENV-004 and SETENV-005 in the page.
- `verification/eval/enterprise/stories/settings-environments.ts`: SETENV-006 in a browser at four widths, then one change to both real gateways, one to a single gateway, and one while the other is stopped.
