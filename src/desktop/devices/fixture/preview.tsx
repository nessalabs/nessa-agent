import { createRoot } from "react-dom/client"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import { ClockProvider } from "../../../clock"
import type { PairingOwnerStatus } from "@nessa/client/internal"
import type { DevicesGateway } from "../adapters/devices-gateway"
import type { GatewayPairing } from "../adapters/gateway-pairing"
import type { IntroducedPhone } from "../model/introduced-phones"
import { DevicesProvider } from "../ui/devices-context"
import DevicesView from "../ui/devices-view"
import { PhoneRequestNotices } from "../ui/phone-request-notices"
import { ClipboardProvider } from "../../../conversation"
import { SshHostsProvider } from "../../settings/ui/settings-wiring"
import { createToasts, Toaster, ToastsProvider, type Failure } from "../../toasts"
import type { SshHostRow, SshHostsController } from "../../workspace"
import {
  TerminalOpenError,
  terminalOpenFailureNote,
} from "../../workspace/model/terminal"

const params = new URLSearchParams(window.location.search)
const answer = params.get("answer")
const now = 1_700_086_400_000
const GB = 1024 ** 3

const phone: IntroducedPhone = {
  invitationId: "000102030405060708090a0b0c0d0e0f",
  deviceKey: "d759793bbc13a2819a827c76adb6fba8a49aee007f49f2d0992d99b825ad2c48",
  deviceName: "Saurav’s iPhone",
  platform: "iPhone",
  fingerprint: "f98d04c078515fd84c171fd3bb49a676cf3731d990aca999176b4f8796bac3a4",
  shortFingerprint: "F98D 04C0 7851 5FD8",
  requestedAtMs: now - 120_000,
  expiresAtMs: params.has("expired") ? now - 1 : now + 780_000,
}

const pending = () => new Promise<never>(() => {})

const invitation = (extra: Partial<PairingOwnerStatus> = {}): PairingOwnerStatus => ({
  invitationId: Array(16).fill(1),
  consentId: Array(16).fill(2),
  generation: 1,
  class: "peer-gateway-conversation-read",
  grant: {
    action: "sessions.history",
    resource: { organizationId: "org", id: "gateway" },
  },
  createdAtMs: now - 120_000,
  expiresAtMs: now + 480_000,
  phase: "available",
  cleanupPending: false,
  samePerson: false,
  ...extra,
})
const claimed = invitation({ phase: "claimed", claimedDeviceKey: Array(32).fill(7) })
const pairing = params.get("pairing")

const gatewayPairing: GatewayPairing = {
  after: () => () => {},
  open: async () => ({
    close: () => {},
    pairing: {
      pending: async () => ({
        complete: true,
        items:
          pairing === "unfinished"
            ? [claimed, invitation({ invitationId: Array(16).fill(3), samePerson: true })]
            : [],
      }),
      create: async ({ samePerson }) => ({
        code: "ABCD-EFGH",
        status: invitation({ samePerson: samePerson ?? false }),
      }),
      status: async () => claimed,
      approve: async () => ({ status: invitation({ phase: "active" }) }),
      cancel: async () => invitation({ phase: "terminal" }),
    },
  }),
}

const gateway: DevicesGateway = {
  gatewayPairing,
  pollMs: 60_000,
  list: async () => ({
    ok: true,
    value: {
      ...(pairing === "off" ? {} : { listening: "0.0.0.0:47650" }),
      hub: {
        hostname: "Studio",
        os: "macos",
        osVersion: "26.1",
        arch: "aarch64",
        cpus: 16,
        cpuPermille: 240,
        memoryTotalBytes: 64 * GB,
        memoryUsedBytes: 21 * GB,
        diskTotalBytes: 1024 * GB,
        diskUsedBytes: 312 * GB,
      },
    },
  }),
  cloud: async () => ({ ok: true, value: "connected" }),
  linked: async () => ({
    ok: true,
    value: [{ credentialId: "c1", issuedAt: 1_700_000_000, access: "full" }],
  }),
  allow: () =>
    answer === "failed"
      ? Promise.resolve({ ok: false, failure: { kind: "ineligible" } })
      : pending(),
  decline: pending,
  onWaiting: (listener) => {
    listener([phone])
    return () => {}
  },
}

const sshFailedDetail =
  "Could not reach it: ssh: connect to host devbox.lan port 22: Operation timed out"
const sshFailed: SshHostRow = {
  alias: "devbox",
  added: true,
  state: "unreachable",
  said: "Offline",
  resolves: "devbox.lan",
  version: "0.4.2",
  detail: "Offline",
  buttons: ["retry", "remove"],
}
const sshHosts: SshHostsController | undefined = params.has("ssh")
  ? {
      sync: async () => {},
      list: async () => {},
      view: () => {
        const row: SshHostRow =
          params.get("ssh") === "add"
            ? {
                ...sshFailed,
                added: false,
                state: "notAdded",
                said: "Not added",
                buttons: ["add"],
              }
            : sshFailed
        return {
          listed: true,
          rows: [
            row,
            {
              alias: "build-arm",
              added: false,
              state: "notAdded",
              said: "Not added",
              resolves: "10.0.4.12",
              detail: "Not added",
              buttons: ["add"],
            },
          ],
        }
      },
      subscribe: () => () => {},
      press: async () => {},
      dispose: () => {},
    }
  : undefined

const toastSets: Record<string, readonly Failure[]> = {
  one: [
    {
      key: "ssh-host:devbox",
      title: "Couldn’t connect to devbox",
      body: "Operation timed out on port 22.",
      details: sshFailedDetail,
    },
  ],
  stack: [
    {
      key: "ssh-host:devbox",
      title: "Couldn’t connect to devbox",
      body: "Operation timed out on port 22.",
      details: sshFailedDetail,
    },
    {
      key: "pairing:code",
      title: "Couldn’t open the code",
      details: "busy",
    },
    {
      key: "tunnel:save",
      title: "Couldn’t save the tunnel",
      body: "Another program is using its port.",
      details: "address_in_use",
    },
  ],
  action: [
    {
      ...terminalOpenFailureNote(new TerminalOpenError("folder-missing")),
      action: { label: "Project settings", run: () => {} },
    },
  ],
}

const demo: readonly { at: number; failure: Failure }[] = [
  { at: 2000, failure: toastSets.stack[0] },
  { at: 3600, failure: toastSets.stack[1] },
  { at: 5200, failure: toastSets.stack[0] },
  { at: 6800, failure: toastSets.stack[2] },
]
const live = params.get("toast") === "demo"
const toasts = createToasts(
  live
    ? {
        now: () => performance.now(),
        after: (ms, run) => {
          const timer = window.setTimeout(run, ms)
          return () => window.clearTimeout(timer)
        },
      }
    : { now: () => 0, after: () => () => {} },
)
if (live)
  for (const { at, failure } of demo) window.setTimeout(() => toasts.raise(failure), at)
else
  for (const failure of toastSets[params.get("toast") ?? ""] ?? []) toasts.raise(failure)

createRoot(document.getElementById("root") as HTMLElement).render(
  <ClockProvider now={() => now} elapsed={() => 0}>
    <ClipboardProvider write={async () => {}}>
      <ToastsProvider toasts={toasts}>
        <SshHostsProvider hosts={sshHosts}>
          <DevicesProvider gateway={gateway}>
            <div
              className="workspace"
              data-surface="window"
              style={{
                height: "100svh",
                background: "var(--background)",
                display: "flex",
              }}
            >
              <section className="place-view" data-place="devices" style={{ left: 0 }}>
                <DevicesView />
              </section>
            </div>
            <PhoneRequestNotices covered={!params.has("notice")} surface="window" />
            <Toaster />
          </DevicesProvider>
        </SshHostsProvider>
      </ToastsProvider>
    </ClipboardProvider>
  </ClockProvider>,
)
