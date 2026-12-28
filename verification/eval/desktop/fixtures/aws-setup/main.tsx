import type { AwsMade, AwsSetupView } from "@nessa/client/internal"
import type { ComponentProps } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import released from "../../../../../deploy/aws/cdk/template/nessa.template.json?raw"
import { ClockProvider, monotonicElapsed } from "../../../../../src/clock"
import { changeFeatures } from "../../../../../src/desktop/app-mode"
import { createDesktopDependencies } from "../../../../../src/desktop/dependencies"
import { ClipboardProvider } from "../../../../../src/conversation"
import { DevicesProvider } from "../../../../../src/desktop/devices"
import type { AwsSetupGateway } from "../../../../../src/desktop/devices/adapters/aws-setup-gateway"
import type { DevicesGateway } from "../../../../../src/desktop/devices/adapters/devices-gateway"
import { GatewayRegistryProvider } from "../../../../../src/desktop/settings"
import { makeDesktopStore } from "../../../../../src/desktop/store"
import { DesktopWindow } from "../../../../../src/desktop/ui/desktop-window"
import { DesktopIconFamilyProvider } from "../../../../../src/desktop/ui/icons"
import { WidgetRegistryProvider } from "../../../../../src/desktop/widgets"
import {
  followWorkspace,
  gatewaySource,
  loadWorkspace,
} from "../../../../../src/desktop/workspace"
import {
  fakeGateway,
  GATEWAY_NOW_MS,
} from "../../../../../src/desktop/workspace/adapters/gateway/fake-gateway"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../../../../src/desktop/styles.css"

const now = () => GATEWAY_NOW_MS
const after = (ms: number, run: () => void) => {
  const timer = window.setTimeout(run, ms)
  return () => window.clearTimeout(timer)
}
const state = new URLSearchParams(location.search).get("state") ?? "profiles"
const began = now() - 400_000

const stack: { readonly Resources: Readonly<Record<string, { readonly Type: string }>> } =
  JSON.parse(released)
const changes: AwsSetupView["changes"] = Object.entries(stack.Resources).map(
  ([logicalId, { Type }]) => ({ action: "add", logicalId, kind: Type, replaces: false }),
)
const form = {
  gatewayAddress: "team.example.com",
  adminEmail: "sam@example.com",
  sizes: { gateway: "t3.small", database: "db.t4g.micro", twoZones: false },
} as const

const making = (done: number, working: number): AwsMade[] =>
  changes.slice(0, done + working).map(({ logicalId, kind }, at) => ({
    logicalId,
    kind,
    state: at < done ? "done" : "working",
    beganAtMs: began + at * 4_000,
    ...(at < done ? { endedAtMs: began + at * 4_000 + 19_000 } : {}),
  }))

const undoing: AwsMade[] = changes.slice(0, 30).map(({ logicalId, kind }, at) => ({
  logicalId,
  kind,
  state: kind === "AWS::S3::Bucket" ? "kept" : "undone",
  beganAtMs: began,
  endedAtMs: began + 210_000,
  ...(at === 29
    ? { failure: "You have reached the limit of 5 VPCs in this Region." }
    : {}),
}))

function view(
  step: AwsSetupView["step"],
  more: Partial<AwsSetupView> = {},
): AwsSetupView {
  return {
    setup: 1,
    run: 1,
    profile: "team-admin",
    region: "us-west-2",
    release: "1.2.0",
    step,
    changes: [],
    made: [],
    undoing: false,
    truncated: false,
    ...more,
  }
}

const updates: AwsSetupView["changes"] = changes.slice(0, 6).map((change, at) => ({
  ...change,
  action: "modify",
  replaces: at === 0,
}))
const create = { offer: "create", changes } as const
const silent = { code: "aws_unavailable", message: "AWS did not answer in time." }

const signIn = {
  issuer: "https://login.microsoftonline.com/9f1c2d34/v2.0",
  clientId: "5b1c7e90-2f4a-4c1d",
}

const setups: Readonly<Record<string, AwsSetupView>> = {
  looking: view("looking"),
  foreign: view("foreign"),
  create: view("offering", { offer: "create" }),
  refused: view("offering", {
    offer: "create",
    form,
    trouble: { code: "aws_denied", message: "AWS refused to read the zones." },
  }),
  company: view("offering", { offer: "create", form: { ...form, signIn } }),
  confirm: view("shown", { ...create, form }),
  working: view("following", { ...create, made: making(34, 3) }),
  verifying: view("verifying", { ...create, made: making(changes.length, 0) }),
  stopped: view("following", { ...create, made: making(34, 3), trouble: silent }),
  ready: view("ready"),
  update: view("offering", { offer: "update" }),
  "review-update": view("shown", { offer: "update", changes: updates }),
  undone: view("undone", { ...create, form, made: undoing, undoing: true }),
  removable: view("removable"),
  "not-serving": view("notServing", {
    form: { ...form, signIn: { ...signIn, enterpriseName: "Acme Group" } },
  }),
}

const never = () => new Promise<never>(() => {})
const ok = <T,>(value: T) => Promise.resolve({ ok: true as const, value })
const few = [
  { name: "team-admin", region: "us-west-2", kind: "singleSignOn" as const },
  { name: "personal", region: "us-east-1", kind: "keys" as const },
]
const many = Array.from({ length: 24 }, (_, at) => ({
  name: `account-${at + 1}`,
  region: "us-west-2",
  kind: "assumedRole" as const,
}))

const awsSetup: AwsSetupGateway = {
  pollMs: 1_000,
  signIn: {
    timeZone: "America/Vancouver",
    pollMs: 1_000,
    openingPollMs: 1_000,
    read: () => ok(undefined),
    begin: never,
    renew: never,
    choose: never,
    cancel: never,
    open: () => {},
  },
  profiles: () =>
    ok({
      items: state === "many-profiles" ? many : few,
      truncated: state === "many-profiles",
      regions: [
        { id: "us-east-1", name: "N. Virginia" },
        { id: "us-west-2", name: "Oregon" },
      ],
    }),
  read: () => ok(Object.hasOwn(setups, state) ? setups[state] : undefined),
  template: () => ok(released),
  served: () =>
    ok({
      origin: "https://team.example.com",
      pointAt: "203.0.113.10",
      recorded: false,
      ...(state === "update"
        ? { issuer: "https://login.microsoftonline.com/9f1c2d34/v2.0" }
        : {}),
    }),
  begin: never,
  plan: never,
  back: never,
  approve: never,
  remove: never,
  again: never,
  close: never,
}

changeFeatures({ kind: "mode", mode: "advanced" })
const unanswered = async () => ({
  ok: false as const,
  failure: { kind: "unanswered" as const },
})
const devices: DevicesGateway = {
  pollMs: 5_000,
  awsSetup,
  list: () => ok({}),
  cloud: () => ok("disconnected" as const),
  linked: () => ok([]),
  allow: unanswered,
  decline: unanswered,
  onWaiting: () => () => {},
}
const registry: ComponentProps<typeof GatewayRegistryProvider>["registry"] = {
  list: () => [],
  subscribe: () => () => {},
  add: never,
  rename: () => {},
  remove: never,
  reconnect: () => {},
  dispose: () => {},
}
const gateway = fakeGateway()
const dependencies = createDesktopDependencies({
  workspace: gatewaySource({
    connect: async () => gateway.client,
    clock: { now, after },
  }),
  now,
})
const store = makeDesktopStore(dependencies)
store.dispatch(followWorkspace())
await store.dispatch(loadWorkspace())

const root = document.getElementById("root")
if (!root) throw new Error("Missing fixture root")
createRoot(root).render(
  <Provider store={store}>
    <WidgetRegistryProvider registry={dependencies.widgets}>
      <ClockProvider now={now} elapsed={monotonicElapsed()}>
        <ClipboardProvider write={(text) => navigator.clipboard.writeText(text)}>
          <DesktopIconFamilyProvider>
            <GatewayRegistryProvider registry={registry}>
              <DevicesProvider gateway={devices}>
                <DesktopWindow hostKind="browser" browserSurface inspectable={false} />
              </DevicesProvider>
            </GatewayRegistryProvider>
          </DesktopIconFamilyProvider>
        </ClipboardProvider>
      </ClockProvider>
    </WidgetRegistryProvider>
  </Provider>,
)
