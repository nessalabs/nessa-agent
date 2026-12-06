import type {
  AgentsApi,
  AttachmentApi,
  AuthApi,
  AwsChange,
  AwsSetupApi,
  AwsSetupView,
  CredentialApi,
  GithubApi,
  McpAppsApi,
  McpServersApi,
  PairingApi,
  RemoteApi,
  VoiceApi,
} from "@nessa/client"
import * as React from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import template from "../../../../deploy/aws/cdk/template/nessa.template.json"
import { ClockProvider, monotonicElapsed } from "../../../../src/clock"
import { createDesktopDependencies } from "../../../../src/desktop/dependencies"
import { DevicesProvider } from "../../../../src/desktop/devices"
import { GatewayRegistryProvider } from "../../../../src/desktop/settings"
import { makeDesktopStore } from "../../../../src/desktop/store"
import { DesktopIconFamilyProvider } from "../../../../src/desktop/ui/icons"
import { DesktopWindow } from "../../../../src/desktop/ui/desktop-window"
import { WidgetRegistryProvider } from "../../../../src/desktop/widgets"
import { followWorkspace, loadWorkspace } from "../../../../src/desktop/workspace"
import { fakeGateway } from "../../../../src/desktop/workspace/adapters/gateway/fake-gateway"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../../../src/desktop/styles.css"

/**
 * The real window over a stand-in for `cloud.aws.*`: `?state=` names where
 * the open setup stands, and the changes are the shipped template's own
 * resources.
 */
const state = new URLSearchParams(location.search).get("state") ?? "profiles"

const made: AwsChange[] = Object.entries(
  (template as { Resources: Record<string, { Type: string }> }).Resources,
).map(([logicalId, resource]) => ({
  action: "add",
  logicalId,
  kind: resource.Type,
  replaces: false,
}))
const updated: AwsChange[] = made
  .filter((change) => change.kind === "AWS::EC2::Instance")
  .slice(0, 1)
  .map((change) => ({ ...change, action: "modify" }))

const base: AwsSetupView = {
  setup: 1,
  run: 1,
  profile: "team-admin",
  region: "us-west-2",
  release: "0.3.0",
  step: "looking",
  changes: [],
  truncated: false,
}
const views: Record<string, AwsSetupView | undefined> = {
  profiles: undefined,
  "many-profiles": undefined,
  looking: base,
  foreign: { ...base, step: "foreign" },
  create: { ...base, step: "offering", offer: "create" },
  refused: {
    ...base,
    step: "planning",
    offer: "create",
    trouble: {
      code: "aws_denied",
      message:
        "User: arn:aws:iam::123456789012:user/sam is not authorized to perform: cloudformation:CreateChangeSet",
    },
  },
  review: { ...base, step: "shown", offer: "create", changes: made },
  stopped: {
    ...base,
    step: "following",
    trouble: { code: "aws_unavailable", message: "AWS did not answer in time." },
  },
  working: { ...base, step: "following", offer: "create", changes: made },
  verifying: { ...base, step: "verifying", offer: "create", changes: made },
  ready: { ...base, step: "ready" },
  update: { ...base, step: "offering", offer: "update" },
  "review-update": { ...base, step: "shown", offer: "update", changes: updated },
  undone: { ...base, step: "undone", offer: "create" },
  removable: { ...base, run: 2, step: "removable" },
  "not-serving": { ...base, step: "notServing" },
}
if (!(state in views)) throw new Error(`no such state: ${state}`)
const open = views[state]

const never = new Promise<never>(() => {})
const awsSetup: AwsSetupApi = {
  profiles: async () => ({
    profiles: [
      { name: "default", region: "us-east-1", kind: "keys" },
      { name: "team-admin", region: "us-west-2", kind: "singleSignOn" },
      { name: "sandbox", kind: "assumedRole" },
    ],
    truncated: state === "many-profiles",
  }),
  begin: () => never,
  read: async () => open,
  plan: () => never,
  back: () => never,
  approve: () => never,
  remove: () => never,
  again: () => never,
  gateway: async () => ({
    origin: "https://team.example.com",
    ...(state === "verifying" || state === "not-serving"
      ? { pointAt: "203.0.113.10" }
      : {}),
  }),
  close: () => never,
}

const local = fakeGateway()
const remote: RemoteApi = {
  list: async () => ({ items: [] }),
  credential: async (id) => `credential-${id}`,
  remove: async () => never,
}
const client = Object.assign(local.client, {
  productSession: { gatewayId: "gw-mac", buildVersion: "0.3.0" },
  remote,
  awsSetup,
  mcpApps: {} as McpAppsApi,
  mcpServers: {} as McpServersApi,
  pairing: {} as PairingApi,
  credentials: {} as CredentialApi,
  auth: {} as AuthApi,
  github: {} as GithubApi,
  voice: {} as VoiceApi,
  vault: {} as import("@nessa/client").VaultApi,
  devices: {} as import("@nessa/client").DevicesApi,
  groups: {} as import("@nessa/client").GroupApi,
  people: {} as import("@nessa/client").PeopleApi,
  shares: {} as import("@nessa/client").ShareApi,
  org: {} as import("@nessa/client").OrgApi,
  issues: {} as import("@nessa/client").IssueApi,
  agents: {} as AgentsApi,
  attachments: {} as AttachmentApi,
})

const dependencies = createDesktopDependencies({
  gateway: () => Promise.resolve(client),
  apps: { sandbox: undefined, platform: "web" },
})
const store = makeDesktopStore(dependencies)
store.dispatch(followWorkspace())
void store.dispatch(loadWorkspace())

const rootElement = document.getElementById("root")
if (!rootElement) throw new Error("missing #root")
createRoot(rootElement).render(
  <React.StrictMode>
    <Provider store={store}>
      <WidgetRegistryProvider registry={dependencies.widgets}>
        <ClockProvider now={dependencies.now} elapsed={monotonicElapsed()}>
          <DesktopIconFamilyProvider>
            <GatewayRegistryProvider
              registry={dependencies.gatewayRegistry}
              sshHosts={dependencies.sshHosts}
            >
              <DevicesProvider gateway={dependencies.devices}>
                <DesktopWindow hostKind="browser" browserSurface inspectable={false} />
              </DevicesProvider>
            </GatewayRegistryProvider>
          </DesktopIconFamilyProvider>
        </ClockProvider>
      </WidgetRegistryProvider>
    </Provider>
  </React.StrictMode>,
)
