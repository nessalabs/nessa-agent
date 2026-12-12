import { useEffect, useRef, useState } from "react"
import { createRoot } from "react-dom/client"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import { ClockProvider } from "../../../clock"
import type { DevicesGateway } from "../adapters/devices-gateway"
import type { IntroducedPhone } from "../model/introduced-phones"
import { DevicesProvider } from "../ui/devices-context"
import DevicesView from "../ui/devices-view"
import { PhoneRequestNotices } from "../ui/phone-request-notices"
import { ClipboardProvider } from "../../../conversation"
import { SshHostsProvider } from "../../settings/ui/settings-wiring"
import { ToastStack, type ToastView } from "../../ui/toast"
import type { SshHostRow, SshHostsController } from "../../workspace"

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

const gateway: DevicesGateway = {
  pollMs: 60_000,
  list: async () => ({
    ok: true,
    value: {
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
    value: [{ credentialId: "c1", issuedAt: 1_700_000_000, fullAccess: true }],
  }),
  introduced: async () => ({ ok: true, value: [phone] }),
  allow: () =>
    answer === "failed"
      ? Promise.resolve({ ok: false, failure: { kind: "ineligible" } })
      : pending(),
  decline: pending,
  onWaiting: (listener) => {
    if (params.has("notice")) listener([phone])
    return () => {}
  },
}

const sshFailed: SshHostRow = {
  alias: "devbox",
  added: true,
  state: "unreachable",
  said: "Offline",
  resolves: "devbox.lan",
  version: "0.4.2",
  failed: "Could not reach it: ssh: connect to host devbox.lan port 22: Operation timed out",
  failedWord: "Could not reach it",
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
            ? { ...sshFailed, added: false, state: "notAdded", said: "Not added", buttons: ["add"] }
            : sshFailed
        return {
          listed: true,
          rows: [
            params.has("toast") ? { ...row, failed: undefined, failedWord: undefined } : row,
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

const toastSets: Record<string, readonly ToastView[]> = {
  one: [
    {
      id: "t1",
      title: "Couldn’t connect to devbox",
      body: "Operation timed out on port 22.",
      details: sshFailed.failed,
    },
  ],
  stack: [
    {
      id: "t1",
      title: "Couldn’t connect to devbox",
      body: "Operation timed out on port 22.",
      details: sshFailed.failed,
      repeats: 1,
    },
    {
      id: "t2",
      title: "Couldn’t open the code",
      details: "busy",
    },
    {
      id: "t3",
      title: "Couldn’t save the tunnel",
      body: "Another program is using its port.",
      details: "address_in_use",
    },
  ],
}

const demo: readonly { at: number; toast: ToastView }[] = [
  { at: 2000, toast: toastSets.stack[0] },
  { at: 3600, toast: toastSets.stack[1] },
  { at: 5200, toast: toastSets.stack[0] },
  { at: 6800, toast: toastSets.stack[2] },
]
const SHOWN_MS = 8_000

function Toasts() {
  const [toasts, setToasts] = useState(toastSets[params.get("toast") ?? ""] ?? [])
  const [expanded, setExpanded] = useState(params.has("expanded"))
  const hovering = useRef(false)
  const left = useRef(new Map<string, number>())
  useEffect(() => {
    if (params.get("toast") !== "demo") return
    const timers = demo.map(({ at, toast }) =>
      window.setTimeout(() => {
        left.current.set(toast.id, SHOWN_MS)
        setToasts((last) => {
          const same = last.find((each) => each.title === toast.title)
          if (same)
            return [
              ...last.filter((each) => each !== same),
              { ...same, repeats: (same.repeats ?? 0) + 1 },
            ]
          return [...last, { ...toast, repeats: undefined }]
        })
      }, at),
    )
    const tick = window.setInterval(() => {
      if (hovering.current) return
      const gone: string[] = []
      for (const [id, ms] of left.current) {
        if (ms <= 100) gone.push(id)
        else left.current.set(id, ms - 100)
      }
      if (gone.length === 0) return
      for (const id of gone) left.current.delete(id)
      setToasts((last) => last.filter((each) => !gone.includes(each.id)))
    }, 100)
    return () => {
      timers.forEach(window.clearTimeout)
      window.clearInterval(tick)
    }
  }, [])
  return (
    <ToastStack
      toasts={toasts}
      expanded={expanded}
      onExpanded={(next) => {
        hovering.current = next
        setExpanded(params.has("expanded") || next)
      }}
      onDismiss={(id) => {
        left.current.delete(id)
        setToasts((last) => last.filter((toast) => toast.id !== id))
      }}
    />
  )
}

createRoot(document.getElementById("root") as HTMLElement).render(
  <ClockProvider now={() => now} elapsed={() => 0}>
    <ClipboardProvider write={async () => {}}>
    <SshHostsProvider hosts={sshHosts}>
    <DevicesProvider gateway={gateway}>
      <div
        className="workspace"
        data-surface="window"
        style={{ height: "100svh", background: "var(--background)", display: "flex" }}
      >
        <section className="place-view" data-place="devices" style={{ left: 0 }}>
          <DevicesView />
        </section>
      </div>
      <PhoneRequestNotices surface="window" />
      <Toasts />
    </DevicesProvider>
    </SshHostsProvider>
    </ClipboardProvider>
  </ClockProvider>,
)
