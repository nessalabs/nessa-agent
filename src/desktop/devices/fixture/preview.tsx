import { createRoot } from "react-dom/client"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import { ClockProvider } from "../../../clock"
import { DevicesProvider } from "../ui/devices-context"
import MachinesView from "../ui/machines-view"
import { PhoneRequestNotices } from "../ui/phone-request-notices"
import { ClipboardProvider } from "../../../conversation"
import SettingsSurface from "../../settings/ui/settings-surface"
import { GatewayRegistryProvider } from "../../settings/ui/settings-wiring"
import { createToasts, Toaster, ToastsProvider, type Failure } from "../../toasts"
import type { GatewayRegistryPort, SshHostRow, SshHostsController } from "../../workspace"
import {
  TerminalOpenError,
  terminalOpenFailureNote,
} from "../../workspace/model/terminal"
import { sampleLinkedDevices } from "../../settings/fixture/sample-linked-devices"
import { LinkedDevicesProvider } from "../../settings/ui/settings-wiring"
import { sampleBoxes, sampleStudioBox } from "./sample-servers"
import { sampleDevices, sampleMachines, sampleNow } from "./sample-devices"

const params = new URLSearchParams(window.location.search)
const linkedDevices = sampleLinkedDevices(
  !params.has("quiet"),
  params.get("answer") === "unread",
)
const inWindow = params.get("view") === "machines"

const sshFailedDetail =
  "Could not reach it: ssh: connect to host devbox.lan port 22: Operation timed out"
const sshFailed: SshHostRow = {
  alias: "devbox",
  added: true,
  state: "unreachable",
  said: "Offline",
  resolves: "devbox.lan",
  version: "0.4.2",
  why: "Not reachable after 5 tries",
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

const never = () => new Promise<never>(() => {})
const boxes = params.has("boxes")
const gateways = boxes ? [...sampleMachines, sampleStudioBox] : sampleMachines
const registry: GatewayRegistryPort = {
  ...(boxes ? sampleBoxes : {}),
  list: () => gateways,
  subscribe: () => () => {},
  add: never,
  rename: () => {},
  remove: never,
  reconnect: () => {},
  dispose: () => {},
}

createRoot(document.getElementById("root") as HTMLElement).render(
  <ClockProvider now={() => sampleNow} elapsed={() => 0}>
    <ClipboardProvider write={async () => {}}>
      <ToastsProvider toasts={toasts}>
        <GatewayRegistryProvider registry={registry} {...(sshHosts ? { sshHosts } : {})}>
          <DevicesProvider gateway={params.has("away") ? undefined : sampleDevices}>
            <div
              className="workspace"
              data-surface="window"
              style={{
                height: "100svh",
                background: "var(--background)",
                display: "flex",
              }}
            >
              {inWindow ? (
                <section className="place-view" data-place="devices" style={{ left: 0 }}>
                  <MachinesView />
                </section>
              ) : (
                <LinkedDevicesProvider gateway={linkedDevices}>
                  <SettingsSurface
                    hostKind="browser"
                    browserSurface
                    tab="devices"
                    onClose={() => {}}
                  />
                </LinkedDevicesProvider>
              )}
            </div>
            <PhoneRequestNotices covered={!params.has("notice")} surface="window" />
            <Toaster />
          </DevicesProvider>
        </GatewayRegistryProvider>
      </ToastsProvider>
    </ClipboardProvider>
  </ClockProvider>,
)
