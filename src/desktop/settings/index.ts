/**
 * Settings: its own surface over the window, opened from the identity at the
 * foot of the sidebar or with ⌘,. See ADR 238.
 *
 * ```text
 *   model/pages/<category>.ts ── one category's tabs and settings, as data;
 *        │                       the one owner of their names, descriptions
 *        ▼                       and search keywords
 *   model/settings-catalogue.ts ── the categories in order, and search
 *        │
 *        ▼
 *   ui/settings-view.tsx ──▶ ui/use-settings-surface.ts ──▶ ui/settings-layout.tsx
 *   (open, close, ⌘,)        (sidebar, chords, place,     (the markup)
 *                             focus, scroll)
 *        │
 *        ▼
 *   ui/settings-tabs.tsx ──▶ ui/<category>-tab.tsx ──▶ ui/settings-controls.tsx
 *   (which component each     (one page's rows, wired   (Group, Row, ItemRow,
 *    category draws)           to the preferences)       over the UI kit's)
 *        │
 *        ▼
 *   ui/settings-masthead.tsx
 *   (a page's title, its one line, its tabs)
 *                                    │
 *                                    ▼
 *   ui/integrations-tab.tsx ──▶ model/mcp-servers.ts ◀── adapters/mcp-servers-gateway.ts
 *   (Integrations: the          (its states and rules,   (`client.mcpServers` read
 *    gateway's MCP servers,      the design's U1–U43)     into the model's words)
 *    drawn and sent)
 *
 *   ui/linked-devices-tab.tsx ──▶ model/linked-devices.ts ◀── adapters/linked-devices-gateway.ts
 *   (Linked devices: pair,        (its states and rules,    (`client.pairing`, credentials
 *    approve, revoke; the UI      rows L1–L21)              and the session, read into
 *    kit's code, orbs and                                    the model's words; the key
 *    fingerprint)                                            hash is model/device-key.ts)
 *
 *   ui/native-hooks-rows.tsx ──▶ adapters/native-hooks-gateway.ts
 *   (Native hooks: Claude/Codex   (`client.agents` list and
 *    hook switches)                setNativeHooks)
 *
 *   ui/decision-settings-rows.tsx ──▶ adapters/decision-settings-gateway.ts
 *   (Chat settings › Decisions:      (`client.conversation`
 *    auto-pick and its wait)          decisionSettings and setDecisionSettings)
 *
 *   ui/terminal-resume-rows.tsx ──▶ model/terminal-resume.ts
 *   (Terminal › Resume: the         (a rule as typed and read)
 *    switch, program rules and     adapters/terminal-resume-gateway.ts
 *    kept programs)                (`client.terminals` resume methods)
 *
 *   ui/permission-rule-rows.tsx ──▶ adapters/permission-rules-gateway.ts
 *   (Access: remembered rules     (`client.conversation` list and
 *    and revoke)                   revokePermissionRule)
 *
 *   ui/github-row.tsx ──▶ model/github.ts ◀── adapters/github-gateway.ts
 *   (Accounts: connect      (its views)          (`client.github` read into
 *    through the Nessa                            the model's words, with a
 *    GitHub App's code)                           sentence for each code)
 *          ▲
 *          └── adapters/github-avatar.tsx (the account's picture from
 *              GitHub, composed by `main.tsx`; the row alone draws an initial)
 *
 *   ui/review-notice-rows.tsx
 *   (Access: the button that asks the browser to allow a notification
 *    while a review waits)
 * ```
 *
 * An arrow points from what reads to what it reads. The window mounts
 * `SettingsHost` once; anything opens it with `openSettings`. Composition
 * (`dependencies.ts`) builds the servers' gateway, the pairing gateway, and
 * the native-hooks gateway and the GitHub gateway over the window's client and `main.tsx` provides
 * them; with none, those tabs are pending and the hook rows rest.
 */
export {
  openSettings,
  settingsClosedEvent,
  SettingsHost,
  useSettingsOpening,
} from "./ui/settings-view"
export { useUsageAccess } from "./ui/teams-context"
export { useMockedAgents } from "./ui/use-mocked-agents"
export {
  DecisionSettingsProvider,
  GatewayRegistryProvider,
  GithubProvider,
  LaunchSourcesProvider,
  LinkedDevicesProvider,
  McpServersProvider,
  NativeHooksProvider,
  NessaCloudProvider,
  NessaCloudWebhooksProvider,
  PermissionRulesProvider,
  TerminalResumeProvider,
  useAutoPickWords,
  useGatewayRegistry,
  VoiceKeyProvider,
} from "./ui/settings-wiring"
export {
  decisionSettingsGateway,
  type DecisionSettingsClient,
  type DecisionSettingsGateway,
} from "./adapters/decision-settings-gateway"
export {
  terminalResumeGateway,
  type TerminalResumeClient,
  type TerminalResumeGateway,
} from "./adapters/terminal-resume-gateway"
export {
  mcpServersGateway,
  type McpServersClient,
  type McpServersGateway,
} from "./adapters/mcp-servers-gateway"
export {
  linkedDevicesGateway,
  type LinkedDevicesClient,
  type LinkedDevicesGateway,
} from "./adapters/linked-devices-gateway"
export {
  nativeHooksGateway,
  type NativeHooksClient,
  type NativeHooksGateway,
} from "./adapters/native-hooks-gateway"
export { AgentRuntimesProvider } from "./ui/agent-runtimes-provider"
export type { AgentRuntimesHost } from "./ui/agent-runtimes-context"
export {
  agentRuntimesGateway,
  type AgentRuntimesClient,
  type AgentRuntimesGateway,
} from "./adapters/agent-runtimes-gateway"
export {
  launchSourcesGateway,
  type LaunchSourcesClient,
  type LaunchSourcesGateway,
} from "./adapters/launch-sources-gateway"
export {
  githubGateway,
  type GithubClient,
  type GithubGateway,
} from "./adapters/github-gateway"
export { githubAvatar } from "./adapters/github-avatar"
export {
  permissionRulesGateway,
  type PermissionRulesClient,
  type PermissionRulesGateway,
} from "./adapters/permission-rules-gateway"
export {
  nessaCloudGateway,
  type NessaCloudClient,
  type NessaCloudGateway,
} from "./adapters/nessa-cloud-gateway"
export {
  nessaCloudWebhooksGateway,
  type NessaCloudWebhooksClient,
  type NessaCloudWebhooksGateway,
} from "./adapters/nessa-cloud-webhooks-gateway"
