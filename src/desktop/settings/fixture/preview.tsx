import { sampleSecretsGateway, SecretsProvider } from "../../secrets"
import type { ComponentProps } from "react"
import { mcpServerInspect, type NessaCloudStatus } from "@nessa/client/internal"
import { previewGrants } from "../../permissions/fixture/preview-grants"
import { PermissionGrantsProvider } from "../../permissions/ui/permission-grants-context"
import { configureStore } from "@reduxjs/toolkit"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import { ClockProvider } from "../../../clock"
import { ClipboardProvider } from "../../../conversation"
import {
  ActiveWorkspaceProvider,
  workspaceReducer,
  type CloudBox,
  type GatewayRegistryPort,
} from "../../workspace"
import { initialWorkspace } from "../../workspace/application/workspace-state"
import type { SessionSummary } from "../../workspace/model/workspace-index"
import type { AwayKeysGateway } from "../adapters/away-keys-gateway"
import type { RentedMachinesGateway } from "../adapters/rented-machines-gateway"
import type { Agent37Gateway } from "../adapters/agent37-gateway"
import type { BoatGateway } from "../adapters/boat-gateway"
import type { LinkedDevicesGateway } from "../adapters/linked-devices-gateway"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import type { NativeHooksGateway } from "../adapters/native-hooks-gateway"
import { sampleInstalledApps } from "../../installed-apps/adapters/sample-installed-apps"
import { AccountKeyApprovals } from "../../account-key"
import { CloudProvider } from "../../cloud"
import {
  sampleCloud,
  sampleCloudScene,
} from "../../cloud/adapters/in-memory/sample-cloud"
import type { NessaCloudGateway } from "../adapters/nessa-cloud-gateway"
import type { NessaCloudWebhooksGateway } from "../adapters/nessa-cloud-webhooks-gateway"
import type { PermissionRulesGateway } from "../adapters/permission-rules-gateway"
import type { TerminalResumeGateway } from "../adapters/terminal-resume-gateway"
import type { OutsideKeysGateway } from "../../installed-apps/adapters/outside-keys-gateway"
import { InstalledAppsProvider } from "../../installed-apps/ui/installed-apps-context"
import type { GithubGateway } from "../adapters/github-gateway"
import { githubAvatar } from "../adapters/github-avatar"
import type { VoiceKeyGateway } from "../../voice/adapters/voice-gateway"
import { VaultProvider } from "../../../vault"
import { VaultDialog } from "../../../vault/ui/dialog"
import { PretendVault } from "../../../vault/testing/pretend-vault"
import SettingsSurface from "../ui/settings-surface"
import { EnvironmentsProvider } from "../ui/environments-provider"
import { environmentsFixture, soleEnvironment } from "./environments-fixture"
import { AgentRuntimesFixture } from "./agent-runtimes-fixture"
import {
  Agent37Provider,
  RentedMachinesProvider,
  BoatProvider,
  GatewayRegistryProvider,
  LaunchSourcesProvider,
  LinkedDevicesProvider,
  McpServersProvider,
  NativeHooksProvider,
  NessaCloudProvider,
  NessaCloudWebhooksProvider,
  PermissionRulesProvider,
  TerminalResumeProvider,
  VoiceKeyProvider,
  GithubProvider,
} from "../ui/settings-wiring"
import { decisionSettingsGateway } from "../adapters/decision-settings-gateway"
import { sampleDecisionInsights } from "../../workspace/sample"
import { changeFeatures } from "../../app-mode"
import { DevicesProvider } from "../../devices"
import { sampleDevices } from "../../devices/fixture/sample-devices"
import { sampleAwsSetup } from "../../devices/fixture/sample-aws-setup"
import { OrgLinkProvider } from "../../org-link"
import { sampleOrgLink } from "../../org-link/fixture/sample-org-link"
import type { TeamsGateway } from "../adapters/teams-gateway"
import type { UsageGateway } from "../adapters/usage-gateway"
import { TeamsProvider } from "../ui/teams-context"
import { previewAdmin } from "../enterprise/fixture/preview-admin"
import { aloneGateway } from "../enterprise/fixture/preview-alone"
import type { CookieHelpersSource } from "../adapters/cookie-helpers-source"
import { learnAgents } from "../../../onboarding/model/onboarding"
import describedAgents from "../../../../protocol/defaults/agents-described.json"
import type { AgentsListDetailsResult } from "@nessa/client/internal"
import type { TeamPerson, WaitingInvite } from "../../teams"

const params = new URLSearchParams(window.location.search)
const view = params.get("view")
const directory = params.get("directory")
const joinable = params.get("enterprise") === "alone"

const vaultLocked = params.get("vault") === "locked"
const noCode = view === "security-no-code" || params.get("vault") === "no-code"
const vaultFixture = Object.assign(
  new PretendVault("7391", noCode ? undefined : 1_798_000_000_000),
  {
    state: vaultLocked ? ("locked" as const) : ("unlocked" as const),
    ...(vaultLocked
      ? {}
      : {
          biometrics: {
            status: async () => ({ available: true, saved: true }),
            unlock: async () => "unlocked" as const,
            forget: async () => ({ available: true, saved: false }),
          },
        }),
  },
)
const teamsPreviewed = view === "spaces" && params.get("teams") === "several"
const devicesPreview = teamsPreviewed
  ? { ...sampleDevices, awsSetup: sampleAwsSetup }
  : view === "linked-devices"
    ? sampleDevices
    : undefined
const Settings = (props: ComponentProps<typeof SettingsSurface>) => (
  <VaultProvider dialog={VaultDialog} source={vaultFixture}>
    <AccountKeyApprovals sources={cloudPreview}>
      <DevicesProvider gateway={devicesPreview}>
        <OrgLinkProvider orgLink={teamsPreviewed ? sampleOrgLink : undefined}>
          <SettingsSurface
            {...props}
            setting={view === "linked-devices" ? "linked-devices" : undefined}
          />
        </OrgLinkProvider>
      </DevicesProvider>
    </AccountKeyApprovals>
  </VaultProvider>
)

const pending = () => new Promise<never>(() => {})
const directoryFixture: NessaCloudStatus["directory"] =
  directory === "listed"
    ? { state: "listed", listedAtMs: 1_700_000_000_000 }
    : directory === "linkingOff" || directory === "noRelay" || directory === "failed"
      ? { state: "notListed", reason: directory }
      : undefined
const signInElsewhere: NessaCloudStatus = {
  state: "disconnected",
  signIn: { state: "waiting" },
}
let isOvertaken = params.get("signIn") === "elsewhere"
const nessaCloudFixture: NessaCloudGateway = {
  pollMs: 2000,
  read: async () =>
    directoryFixture
      ? {
          state: "connected",
          account: {
            account: "account_preview",
            name: "Sam Rivera",
            email: "sam@example.com",
          },
          directory: directoryFixture,
        }
      : isOvertaken
        ? signInElsewhere
        : { state: "disconnected" },
  signIn: async () => {
    isOvertaken = params.get("signIn") === "overtaken"
    return isOvertaken
      ? signInElsewhere
      : {
          state: "disconnected",
          signIn: {
            state: "waiting",
            url: "https://cloud.nessalabs.ai/device?state=preview",
          },
        }
  },
  cancelSignIn: async () => {
    isOvertaken = false
    return { state: "disconnected" }
  },
  disconnect: async () => ({ state: "disconnected" }),
  open: (url) => {
    document.documentElement.dataset.openedInBrowser = url
  },
}
const sendersWithTheirOwnSecret: ReadonlySet<string> = new Set([
  "linear",
  "stripe",
  "sentry",
])
const webhooksFixture: NessaCloudWebhooksGateway = {
  list: async () => ({
    state: "connected",
    streamState: "live",
    items: [
      {
        hookId: "hook_preview_github",
        label: "GitHub PR alerts",
        provider: "github",
        sessionId: "11111111-1111-4111-8111-111111111111",
        url: "https://nessalabs.ai/_api/v1/webhooks/in/preview-address",
        createdAtSeconds: 1_750_000_000,
        deliveredCount: 4,
        needsSigningSecret: false,
      },
      {
        hookId: "hook_preview_stripe",
        label: "Payments",
        provider: "stripe",
        sessionId: "11111111-1111-4111-8111-111111111111",
        url: "https://nessalabs.ai/_api/v1/webhooks/in/preview-address",
        createdAtSeconds: 1_750_000_050,
        deliveredCount: 0,
        needsSigningSecret: true,
      },
      {
        hookId: "hook_preview_app",
        label: "GitHub App",
        provider: "github_app",
        sessionId: "11111111-1111-4111-8111-111111111111",
        url: "https://nessalabs.ai/_api/v1/webhooks/in/preview-address",
        createdAtSeconds: 1_750_000_060,
        deliveredCount: 12,
        needsSigningSecret: false,
      },
    ],
  }),
  create: async (input) => ({
    hook: {
      hookId: "hook_preview_created",
      label: input.label,
      provider: input.provider,
      sessionId: input.sessionId,
      url: "https://nessalabs.ai/_api/v1/webhooks/in/preview-address",
      createdAtSeconds: 1_750_000_100,
      deliveredCount: 0,
      needsSigningSecret: sendersWithTheirOwnSecret.has(input.provider),
    },
    ...(sendersWithTheirOwnSecret.has(input.provider)
      ? {}
      : {
          signingSecret:
            "4a8b1c9d0e2f3a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b",
        }),
    signatureHeader: "x-hub-signature-256",
  }),
  setSigningSecret: async () => webhooksFixture.list(),
  revoke: async () => ({
    state: "connected",
    streamState: "idle",
    items: [],
  }),
  deadLetters: async () => ({
    items: [
      {
        deadLetterId: "dl_1",
        hookId: "hook_preview_github",
        hookLabel: "GitHub PR alerts",
        provider: "github",
        count: 3,
        atSeconds: 1_750_000_060,
        reason: "invalid_signature",
      },
      { deadLetterId: "dl_2", count: 12, atSeconds: 1_750_000_070, reason: "given_up" },
      {
        deadLetterId: "dl_3",
        hookId: "hook_preview_github",
        hookLabel: "GitHub PR alerts",
        provider: "github",
        count: 1,
        atSeconds: 1_750_000_080,
        reason: "turn_unconfirmed",
      },
      {
        deadLetterId: "dl_4",
        count: 7,
        atSeconds: 1_750_000_090,
        reason: "unknown_hook",
      },
    ],
  }),
  dismissDeadLetter: async () => ({ items: [] }),
}
let connectedHooks: Awaited<ReturnType<NessaCloudWebhooksGateway["list"]>>["items"] = []
const webhooksEmptyFixture: NessaCloudWebhooksGateway = {
  ...webhooksFixture,
  list: async () => ({
    state: "connected",
    streamState: "idle",
    items: connectedHooks,
  }),
  create: async (input) => {
    const created = await webhooksFixture.create(input)
    connectedHooks = [created.hook]
    return created
  },
  deadLetters: async () => ({ items: [] }),
}
const webhooksDisconnectedFixture: NessaCloudWebhooksGateway = {
  ...webhooksFixture,
  list: async () => ({
    state: "disconnected",
    streamState: "idle",
    items: [],
  }),
  deadLetters: async () => ({ items: [] }),
}
const gateway: McpServersGateway = {
  limits: { inspectDeadlineMs: mcpServerInspect.deadlineMs },
  follow(handler) {
    handler({ type: "connected" })
    return () => {}
  },
  list: pending,
  inspect: pending,
  save: pending,
  remove: pending,
  authorize: pending,
  revoke: pending,
}

const linkedGateway: LinkedDevicesGateway = {
  pollMs: 0,
  switchWaitMs: 60_000,
  follow(handler) {
    handler({ type: "connected" })
    return () => {}
  },
  read: async () => ({
    ok: true,
    value: {
      kind: "on",
      enrollments: params.has("introduced")
        ? [
            {
              invitationId: "000102030405060708090a0b0c0d0e0f",
              phase: "claimed",
              expiresAtMs: 1_700_087_200_000,
              deviceKey:
                "d759793bbc13a2819a827c76adb6fba8a49aee007f49f2d0992d99b825ad2c48",
              fingerprint:
                "f98d04c078515fd84c171fd3bb49a676cf3731d990aca999176b4f8796bac3a4",
              introduced: {
                invitationId: "000102030405060708090a0b0c0d0e0f",
                deviceKey:
                  "d759793bbc13a2819a827c76adb6fba8a49aee007f49f2d0992d99b825ad2c48",
                deviceName: "Saurav’s iPhone",
                platform: "iPhone",
                fingerprint:
                  "f98d04c078515fd84c171fd3bb49a676cf3731d990aca999176b4f8796bac3a4",
                shortFingerprint: "F98D 04C0 7851 5FD8",
                requestedAtMs: 1_700_086_280_000,
                expiresAtMs: 1_700_087_200_000,
              },
            },
          ]
        : [],
      devices: [
        { credentialId: "device-phone-1", issuedAt: 1_700_000_000, access: "full" },
      ],
    },
  }),
  tunnel: async () => ({
    ok: true,
    value: {
      enabled: false,
      mode: "quick",
      hasToken: false,
      ingress: "127.0.0.1:47651",
      status: "off",
    },
  }),
  setTunnel: pending,
  create: pending,
  cancel: pending,
  refresh: pending,
  approve: pending,
  deny: pending,
  status: pending,
  revoke: pending,
  setLinking: pending,
}

const lockedVoice: VoiceKeyGateway = {
  read: async () => ({ kind: "refused", sentence: "Nessa is locked.", fix: "unlock" }),
  save: pending,
  forget: pending,
}

const unsavedVoice: VoiceKeyGateway = {
  read: async () => ({ kind: "read", keySaved: false }),
  save: async () => ({
    kind: "refused",
    sentence: "OpenAI refused this key.",
    fix: "key",
  }),
  forget: pending,
}

const githubConnectedFixture: GithubGateway = {
  pollMs: 60_000,
  read: async () => ({
    ok: true,
    view: {
      kind: "connected",
      accountId: 0,
      login: "octocat",
      liveEvents: { enabled: true, repositories: 3, gaps: 0 },
      installUrl: "https://github.com/apps/nessa/installations/new",
    },
  }),
  connect: pending,
  cancel: pending,
  disconnect: pending,
  liveEvents: pending,
}

const outsideKeysFixture: OutsideKeysGateway = {
  list: async () => [
    {
      credentialId: "preview-key",
      name: "my-dashboard",
      scope: "chats",
      issuedAt: 1_700_000_000,
    },
  ],
  make: async () => ({
    credentialId: "preview-new-key",
    secret:
      "nessa_v1.cHJldmlldy1vbmx5LW5vdC1hLXJlYWwta2V5LXByZXZpZXctb25seS1ub3QtYS1yZWFsLWtleQ.cHJldmlldy1zaWduYXR1cmUtbm90LXJlYWw",
  }),
  revoke: pending,
}

const remoteHost = params.get("host")
const runtimeHost = remoteHost
  ? ({ kind: "remote", name: remoteHost } as const)
  : ({ kind: "local", name: "this Mac" } as const)

function previewTeamsGateway(managed: boolean): TeamsGateway {
  const firstNames = [
    "Saurav",
    "Maya",
    "Daniel",
    "Priya",
    "Lucas",
    "Hannah",
    "Mateo",
    "Nadia",
    "Owen",
    "Chloe",
  ]
  const lastNames = [
    "Panthee",
    "Lin",
    "Okafor",
    "Raman",
    "Meyer",
    "Cho",
    "Alvarez",
    "Benali",
    "Park",
    "Dubois",
  ]
  const orgPeople: TeamPerson[] = Array.from({ length: 80 }, (_, index) => {
    const name = `${firstNames[index % firstNames.length]} ${lastNames[Math.floor(index / firstNames.length) % lastNames.length]}${index >= 10 ? ` ${index + 1}` : ""}`
    return {
      principalId: `p_${index + 1}`,
      membershipId: `m_${index + 1}`,
      name,
      displayName: name,
      revision: 1,
      ...(index < 4 ? { admin: true } : {}),
      ...(index === 0 ? { you: true } : {}),
    }
  })
  const engMemberIds = new Set(["m_1", "m_3", "m_6"])
  const designMemberIds = new Set(["m_5", "m_8"])
  let invites: WaitingInvite[] = Array.from({ length: 40 }, (_, index) => ({
    id: `inv_${String(index + 1).padStart(3, "0")}`,
    email: `candidate.${index + 1}@acme.dev`,
    role: index % 5 === 0 ? "admin" : "member",
    expiresAt: 1_700_086_400 + (7 - (index % 6)) * 86_400,
  }))
  let revision = 1
  let nextInviteId = 1000
  const PAGE_SIZE = 10

  return {
    list: async () => ({
      revision,
      teams: [
        {
          groupId: "org",
          parentId: null,
          name: "Acme Corp",
          memberCount: orgPeople.length,
        },
        {
          groupId: "eng",
          parentId: "org",
          name: "Engineering",
          memberCount: engMemberIds.size,
        },
        {
          groupId: "design",
          parentId: "org",
          name: "Design",
          memberCount: designMemberIds.size,
        },
      ],
    }),
    people: async (teamId) => {
      if (teamId === "org") return orgPeople
      const set = teamId === "eng" ? engMemberIds : designMemberIds
      return orgPeople.filter(
        (person) => person.membershipId && set.has(person.membershipId),
      )
    },
    create: async () => ({ id: "new", revision: ++revision }),
    change: async (_rev, teamId, change) => {
      const set = teamId === "eng" ? engMemberIds : designMemberIds
      if (change.kind === "add") {
        for (const id of change.membershipIds) set.add(id)
      } else if (change.kind === "remove") {
        set.delete(change.membershipId)
      }
      return ++revision
    },
    profiles: async () => ({ revision: 1, profiles: [], models: [] }),
    saveProfile: async () => 1,
    removeProfile: async () => 1,
    membership: async () => (managed ? "gateway" : "provider"),
    invited: async (after) => {
      if (!managed) return { managed: false, reason: "provider" }
      const found = after ? invites.findIndex((each) => each.id === after) : -1
      const start = after ? (found < 0 ? invites.length : found + 1) : 0
      const slice = invites.slice(start, start + PAGE_SIZE)
      const hasMore = start + PAGE_SIZE < invites.length
      return {
        managed: true,
        invites: slice,
        ...(hasMore && slice.length > 0
          ? { whole: false as const, next: slice[slice.length - 1]?.id }
          : { whole: true as const }),
      }
    },
    sendInvite: async (sent) => {
      if (sent.kind === "withdraw") {
        invites = invites.filter((each) => each.id !== sent.id)
        return
      }
      invites = [
        {
          id: `inv_000_${++nextInviteId}`,
          email: sent.invite.email,
          role: sent.invite.role,
          ...(sent.invite.name ? { name: sent.invite.name } : {}),
          expiresAt: 1_700_086_400 + 7 * 86_400,
        },
        ...invites,
      ]
    },
    modelKeys: async () => ({ revision: 1, keys: [], fallsBackToOrganization: false }),
    changeKey: async () => 1,
  }
}

const mcpLoadedFixture: McpServersGateway = {
  limits: { inspectDeadlineMs: mcpServerInspect.deadlineMs },
  follow(handler) {
    handler({ type: "connected" })
    return () => {}
  },
  list: async () => ({
    ok: true,
    value: {
      revision: "rev_1",
      servers: [
        {
          name: "filesystem",
          command: "npx",
          args: ["-y", "@modelcontextprotocol/server-filesystem", "/workspace"],
          envNames: [],
          enabled: true,
          managed: false,
        },
        {
          name: "github",
          command: "npx",
          args: ["-y", "@modelcontextprotocol/server-github"],
          envNames: ["GITHUB_TOKEN"],
          enabled: false,
          managed: false,
        },
      ],
    },
  }),
  inspect: pending,
  save: pending,
  remove: pending,
  authorize: pending,
  revoke: pending,
}

const previewLocalGateway = {
  gatewayId: "local",
  label: "This Mac",
  url: "ws://127.0.0.1:7420",
  status: "connected" as const,
  isLocal: true,
  updatedAtMs: 1_700_000_000_000,
}

const gatewayRegistryFixture: GatewayRegistryPort = {
  list: () => [
    previewLocalGateway,
    {
      gatewayId: "gw-devbox",
      label: "Work Devbox",
      url: "wss://box.example.com",
      status: "connected",
      isLocal: false,
      updatedAtMs: 1_700_000_000_000,
    },
  ],
  subscribe: () => () => {},
  add: async () => previewLocalGateway,
  remove: async () => {},
  rename: () => {},
  reconnect: () => {},
  dispose: () => {},
}

const boxOf = (
  name: string,
  state: CloudBox["state"],
  more: Partial<CloudBox> = {},
): CloudBox => ({
  boxId: `box-${name}`,
  name,
  cloud: "boat",
  machine: `vm-${name}`,
  state,
  mayRun: true,
  extraMachines: [],
  lostItsLabel: false,
  onAnotherAccount: false,
  ...more,
})

const cloudBoxesFixture: GatewayRegistryPort = {
  ...gatewayRegistryFixture,
  list: () => [
    ...gatewayRegistryFixture.list(),
    {
      gatewayId: "gw-studio",
      label: "Studio",
      url: "wss://studio.example.com",
      status: "connected",
      isLocal: false,
      cloudBox: { boxId: "box-Studio", cloud: "boat" },
      updatedAtMs: 1_700_000_000_000,
    },
  ],
  wake: pending,
  sleepCloudBox: pending,
  deleteCloudBox: pending,
  cloudBoxes: {
    list: async () => ({
      items: [
        boxOf("Studio", "running", { extraMachines: ["vm-second"] }),
        boxOf("Notes", "asking"),
        boxOf("Archive", "refused", { refusedFor: "lost_its_label", lostItsLabel: true }),
        boxOf("Travel", "sleeping", { cloud: "agent37", onAnotherAccount: true }),
        boxOf("Garden", "failed", { machine: undefined, mayRun: false }),
      ],
      otherMachines: [{ cloud: "boat", id: "vm-from-an-older-nessa" }],
      unread: ["agent37"],
    }),
    tryAgain: pending,
    delete: pending,
    takeOffTheList: pending,
  },
}

const terminalOverflowFixture: TerminalResumeGateway = {
  read: async () => ({
    settings: {
      enabled: true,
      rules: [{ program: "nvim", action: "allow" }],
    },
    more: true,
    saved: [
      {
        terminalId: "term_1",
        conversationId: "11111111-1111-4111-8111-111111111111",
        title: "Editor",
        program: "nvim",
        command: "nvim src/main.rs",
        workingDirectory: "/workspace/app",
        savedAtMs: 1_700_000_000_000,
        open: true,
        comesBack: true,
      },
    ],
  }),
  set: pending,
  forget: pending,
}

const boatConnectedFixture: BoatGateway = {
  pollMs: 2000,
  read: async () => ({
    state: "connected",
    environment: "nessa",
    image: "nessa-runtime",
    via: "signIn",
    login: "saurav",
    signInAvailable: true,
  }),
  signIn: pending,
  cancelSignIn: pending,
  disconnect: pending,
  open: () => {},
}

const agent37ConnectedFixture: Agent37Gateway = {
  read: async () => ({ state: "connected", template: "nessa-runtime@1" }),
  save: pending,
  disconnect: pending,
  cloud: async () => ({ cloud: "boat" }),
  chooseCloud: async (cloud) => ({ cloud }),
}

const agent37DisconnectedFixture: Agent37Gateway = {
  ...agent37ConnectedFixture,
  read: async () => ({ state: "disconnected" }),
}

const rentedMachinesFixture = (connected: boolean): RentedMachinesGateway => ({
  accounts: async () => ({
    ok: true,
    value: {
      items: [
        { cloud: "modal", connected, endsMachinesItself: true },
        { cloud: "lambda", connected, endsMachinesItself: false },
      ],
      complete: true,
    },
  }),
  connect: pending,
  disconnect: pending,
  groups: async (cloud) => ({
    ok: true,
    value: {
      items:
        cloud === "modal"
          ? []
          : [
              {
                group: "sweep-lr",
                machines: 4,
                ready: true,
                endsAtSeconds: 1_700_097_600,
              },
            ],
      complete: true,
    },
  }),
  stop: pending,
})
const rentedMachinesPreviews: Readonly<Record<string, RentedMachinesGateway>> = {
  accounts: rentedMachinesFixture(false),
  "accounts-open": rentedMachinesFixture(false),
  "accounts-clouds": rentedMachinesFixture(true),
}

const secretsFixture = sampleSecretsGateway([
  { name: "OPENAI_API_KEY", service: "OpenAI", lastFour: "x7Qd", keptIn: "vault" },
  { name: "MY_GROQ_KEY", service: "Groq", lastFour: "Tw0x", keptIn: "memory" },
])

const awayKeysFixture = (saved: boolean): AwayKeysGateway => ({
  read: async () => ({ ok: true, keys: [{ agent: "claude", saved }] }),
  save: pending,
  remove: pending,
})
const awayKeysPreviews: Readonly<Record<string, AwayKeysGateway>> = {
  accounts: awayKeysFixture(false),
  "accounts-open": awayKeysFixture(false),
  "accounts-clouds": awayKeysFixture(true),
}

const permissionRulesFixture: PermissionRulesGateway = {
  read: async () => ({
    ok: true,
    rules: [
      {
        ruleId: "pr_preview_1",
        revision: "1",
        workspace: "/workspace/app",
        source: "claude",
        tool: "Bash",
        effect: "allow",
      },
    ],
  }),
  revoke: async () => ({ ok: true, applied: true }),
  trustedApps: {
    read: async () => ({ ok: true, servers: ["github"] }),
    untrust: async () => ({ ok: true, applied: true }),
  },
}

const decisionSettingsFixture = decisionSettingsGateway(
  sampleDecisionInsights({ now: () => 1_800_000_000_000 }),
)
const decisionsPreview =
  view === "decisions" ? soleEnvironment(decisionSettingsFixture) : undefined
const pluginsPreview = view === "plugins"
const pluginsAppsFixture = pluginsPreview
  ? sampleInstalledApps(
      params.get("apps") === "none"
        ? { installed: [] }
        : params.get("apps") === "unfinished"
          ? { unfinished: ["student-workspace"] }
          : params.get("apps") === "lab"
            ? { installed: ["student-workspace", "lab-notes"] }
            : params.get("apps") === "old"
              ? { outdated: ["student-workspace"] }
              : {},
    )
  : undefined
if (pluginsAppsFixture && params.get("apps") === "unread")
  pluginsAppsFixture.permissions = async () => Promise.reject(new Error("unread"))
if (pluginsPreview || view === "people" || view?.startsWith("accounts"))
  learnAgents(describedAgents as AgentsListDetailsResult)
const pluginsMcpFixture: McpServersGateway = {
  ...mcpLoadedFixture,
  list: async () => ({
    ok: true,
    value: {
      revision: "rev_1",
      servers: [
        {
          name: "filesystem",
          command: "npx",
          args: ["-y", "@modelcontextprotocol/server-filesystem", "/workspace"],
          envNames: [],
          enabled: true,
          managed: false,
        },
        {
          name: "github",
          command: "npx",
          args: ["-y", "@modelcontextprotocol/server-github"],
          envNames: ["GITHUB_TOKEN"],
          enabled: false,
          managed: false,
        },
        {
          name: "linear",
          command: "",
          args: [],
          envNames: [],
          enabled: true,
          managed: false,
          url: "https://mcp.linear.app/sse",
          remoteId: "remote_linear",
          authorization: {
            phase: "consent_needed",
            tokenExpired: false,
            refreshFailing: false,
            scopeRequired: false,
          },
        },
        {
          name: "nessa",
          command: "nessa",
          args: ["mcp"],
          envNames: [],
          enabled: true,
          managed: true,
        },
      ],
    },
  }),
}
const cookieHelpersFixture: CookieHelpersSource = {
  read: async () => ({
    kind: "helpers",
    helpers: [
      { hosts: ["github.com", "gitlab.com"], state: "ready" },
      { hosts: ["accounts.example.com"], state: "missing" },
    ],
  }),
}
const nativeHooksFixture: NativeHooksGateway = {
  read: async () => ({ ok: true, choice: { claude: true, codex: false } }),
  set: pending,
}

const aloneTeams: TeamsGateway = {
  ...previewTeamsGateway(false),
  list: async () => ({
    revision: 1,
    teams: [{ groupId: "org", parentId: null, name: "Personal", memberCount: 1 }],
  }),
  people: async () => [
    { principalId: "p_1", membershipId: "m_1", name: "Saurav", revision: 1, you: true },
  ],
  membership: async () => "nobody",
  invited: async () => ({ managed: false, reason: "local" }),
}
const aloneUsage: UsageGateway = {
  limits: async () => ({ revision: 1, limits: [] }),
  change: async (revision) => revision + 1,
  summary: async () => ({
    total: { costMicros: 4_200_000, chats: 12, created: 3, closed: 2 },
    rows: [],
    complete: true,
  }),
  days: async (days) =>
    days.map((day, at) => ({ day, costMicros: ((at * 7) % 5) * 100_000 })),
}

const organizationUsage: UsageGateway = {
  ...aloneUsage,
  summary: async (_window, grouping) => ({
    total: { costMicros: 45_000_000, chats: 12, created: 3, closed: 2 },
    rows: (grouping === "team"
      ? (["design", "eng", "a-deleted-team"] as const)
      : (["p_1", "p_2", "someone-who-left"] as const)
    ).map((id, at) => ({
      subject: { kind: grouping === "team" ? "team" : "person", id },
      costMicros: (3 - at) * 7_500_000,
      chats: 4,
      created: 1,
      closed: 0,
    })),
    complete: true,
  }),
}

const alonePreview = view === "spaces"
const showPeoplePreview = view === "people" || view === "people-idp" || alonePreview
const teamsUsage = alonePreview
  ? { usage: aloneUsage }
  : showPeoplePreview
    ? { usage: organizationUsage }
    : {}
const teamsPreview = alonePreview
  ? aloneTeams
  : showPeoplePreview
    ? previewTeamsGateway(view === "people")
    : undefined
if (showPeoplePreview || view === "terminal-overflow") {
  changeFeatures({ kind: "mode", mode: "advanced" })
}

const several = params.get("teams") === "several"
const workspacesFixture =
  view === "people" ||
  view === "spaces" ||
  (pluginsPreview && params.get("workspaces") === "two")
    ? environmentsFixture(
        undefined,
        several ? "several" : view === "spaces" ? "none" : "one",
      )
    : undefined
if (view === "people") workspacesFixture?.workspace.switchWorkspace("org:acme")
const environments = view?.startsWith("environments")
  ? environmentsFixture(() => ({ nessaCloud: nessaCloudFixture }))
  : undefined
const cloudScene = sampleCloudScene(window.location.search)
const vaultElsewhere = params.get("vault") === "elsewhere"
const cloudPreview = cloudScene && {
  ...sampleCloud(
    cloudScene,
    {
      now: () => 1_700_086_400_000,
      after: (ms, run) => {
        const timer = setTimeout(run, ms)
        return () => clearTimeout(timer)
      },
    },
    () => !vaultElsewhere && vaultFixture.codeSetAt !== undefined,
  ),
  vaultHere: () => !vaultElsewhere,
}
let previewIds = 0

const webhookChat: SessionSummary = {
  channelId: "nessa",
  revision: 1,
  id: "11111111-1111-4111-8111-111111111111",
  access: "read",
  title: "Reconnect storm after sleep",
  model: { provider: "anthropic", modelId: "claude-sonnet-5" },
  status: "idle",
  startedAt: 1_700_000_000_000,
  updatedAt: 1_700_000_000_000,
  preview: "",
  pinned: false,
  unread: false,
}

const previewStore = configureStore({
  reducer: { workspace: workspaceReducer },
  preloadedState: {
    workspace: { ...initialWorkspace, sessions: { [webhookChat.id]: webhookChat } },
  },
})

createRoot(document.getElementById("root") as HTMLElement).render(
  <Provider store={previewStore}>
    <ClockProvider now={() => 1_700_086_400_000} elapsed={() => 0}>
      <GithubProvider
        gateway={view === "accounts-open" ? githubConnectedFixture : undefined}
        avatar={githubAvatar}
      >
        <ClipboardProvider write={(text) => navigator.clipboard.writeText(text)}>
          <AgentRuntimesFixture
            claude={params.get("claude") ?? "outdated"}
            host={runtimeHost}
            listed={params.get("listed") !== "no"}
            catalog={params.get("catalog")}
          >
            <McpServersProvider
              gateway={
                view === "mcp"
                  ? mcpLoadedFixture
                  : pluginsPreview
                    ? pluginsMcpFixture
                    : gateway
              }
            >
              <NativeHooksProvider
                gateway={pluginsPreview ? nativeHooksFixture : undefined}
                cookieHelpers={pluginsPreview ? cookieHelpersFixture : undefined}
              >
                <GatewayRegistryProvider
                  registry={
                    environments?.registry ??
                    (view === "gateways"
                      ? params.get("boxes") === "some"
                        ? cloudBoxesFixture
                        : gatewayRegistryFixture
                      : undefined)
                  }
                >
                  <LaunchSourcesProvider
                    gateway={undefined}
                    available={view === "advanced"}
                  >
                    <TerminalResumeProvider
                      gateway={
                        view === "terminal-overflow" ? terminalOverflowFixture : undefined
                      }
                    >
                      <PermissionRulesProvider
                        gateway={view === "privacy" ? permissionRulesFixture : undefined}
                      >
                        <PermissionGrantsProvider
                          value={view === "privacy" ? previewGrants : undefined}
                        >
                          <BoatProvider
                            gateway={
                              view === "accounts-clouds"
                                ? boatConnectedFixture
                                : undefined
                            }
                          >
                            <Agent37Provider
                              gateway={
                                view === "accounts-clouds"
                                  ? agent37ConnectedFixture
                                  : view === "accounts-open"
                                    ? agent37DisconnectedFixture
                                    : undefined
                              }
                            >
                              <LinkedDevicesProvider
                                gateway={
                                  view === "linked-devices" ? linkedGateway : undefined
                                }
                              >
                                <NessaCloudProvider
                                  gateway={
                                    environments !== undefined ||
                                    view === "accounts" ||
                                    view === "accounts-clouds" ||
                                    view === "accounts-open" ||
                                    view === "webhooks" ||
                                    view === "webhooks-empty" ||
                                    view === "webhooks-disconnected"
                                      ? nessaCloudFixture
                                      : undefined
                                  }
                                >
                                  <VoiceKeyProvider
                                    gateway={
                                      view === "accounts" || view === "accounts-clouds"
                                        ? lockedVoice
                                        : view === "accounts-open"
                                          ? unsavedVoice
                                          : undefined
                                    }
                                  >
                                    <InstalledAppsProvider
                                      gateway={pluginsAppsFixture}
                                      installable={pluginsPreview ? true : undefined}
                                      chooseAppFolder={
                                        pluginsPreview ? async () => null : undefined
                                      }
                                      outsideKeys={
                                        view === "outside-apps"
                                          ? outsideKeysFixture
                                          : undefined
                                      }
                                      requestId={() => "preview-request"}
                                    >
                                      <NessaCloudWebhooksProvider
                                        gateway={
                                          view === "webhooks"
                                            ? webhooksFixture
                                            : view === "webhooks-empty"
                                              ? webhooksEmptyFixture
                                              : view === "webhooks-disconnected"
                                                ? webhooksDisconnectedFixture
                                                : undefined
                                        }
                                      >
                                        <TeamsProvider
                                          gateway={teamsPreview}
                                          enterprise={joinable ? aloneGateway : undefined}
                                          enterpriseAdmin={
                                            joinable ? previewAdmin : undefined
                                          }
                                          {...teamsUsage}
                                        >
                                          <ActiveWorkspaceProvider
                                            controller={
                                              (environments ?? workspacesFixture)
                                                ?.workspace
                                            }
                                          >
                                            <EnvironmentsProvider
                                              source={
                                                environments?.source ?? decisionsPreview
                                              }
                                              decisions={undefined}
                                              host={runtimeHost}
                                              newId={() => "preview"}
                                            >
                                              <RentedMachinesProvider
                                                gateway={
                                                  rentedMachinesPreviews[view ?? ""]
                                                }
                                                awayKeys={awayKeysPreviews[view ?? ""]}
                                              >
                                                <CloudProvider
                                                  sources={cloudPreview}
                                                  newId={() => `preview-${++previewIds}`}
                                                >
                                                  <SecretsProvider value={secretsFixture}>
                                                    <Settings
                                                      hostKind="browser"
                                                      browserSurface
                                                      tab={
                                                        environments
                                                          ? view ===
                                                            "environments-accounts"
                                                            ? "accounts"
                                                            : "decisions"
                                                          : decisionsPreview
                                                            ? "decisions"
                                                            : alonePreview
                                                              ? "spaces"
                                                              : showPeoplePreview
                                                                ? "people"
                                                                : pluginsPreview
                                                                  ? "plugins"
                                                                  : view === "agents"
                                                                    ? "agents"
                                                                    : view === "browser"
                                                                      ? "browser"
                                                                      : view ===
                                                                          "linked-devices"
                                                                        ? "devices"
                                                                        : view ===
                                                                              "accounts" ||
                                                                            view ===
                                                                              "accounts-clouds" ||
                                                                            view ===
                                                                              "accounts-open"
                                                                          ? "accounts"
                                                                          : view ===
                                                                                "webhooks" ||
                                                                              view ===
                                                                                "webhooks-empty" ||
                                                                              view ===
                                                                                "webhooks-disconnected"
                                                                            ? "webhooks"
                                                                            : view ===
                                                                                "outside-apps"
                                                                              ? "outside-apps"
                                                                              : view ===
                                                                                  "gateways"
                                                                                ? "gateways"
                                                                                : view ===
                                                                                    "privacy"
                                                                                  ? "access"
                                                                                  : view ===
                                                                                      "advanced"
                                                                                    ? "mode"
                                                                                    : view ===
                                                                                        "terminal-overflow"
                                                                                      ? "terminal-resume"
                                                                                      : "integrations"
                                                      }
                                                      onClose={() => {}}
                                                    />
                                                  </SecretsProvider>
                                                </CloudProvider>
                                              </RentedMachinesProvider>
                                            </EnvironmentsProvider>
                                          </ActiveWorkspaceProvider>
                                        </TeamsProvider>
                                      </NessaCloudWebhooksProvider>
                                    </InstalledAppsProvider>
                                  </VoiceKeyProvider>
                                </NessaCloudProvider>
                              </LinkedDevicesProvider>
                            </Agent37Provider>
                          </BoatProvider>
                        </PermissionGrantsProvider>
                      </PermissionRulesProvider>
                    </TerminalResumeProvider>
                  </LaunchSourcesProvider>
                </GatewayRegistryProvider>
              </NativeHooksProvider>
            </McpServersProvider>
          </AgentRuntimesFixture>
        </ClipboardProvider>
      </GithubProvider>
    </ClockProvider>
  </Provider>,
)
