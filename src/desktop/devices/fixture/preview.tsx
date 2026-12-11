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
  // `?notice`: the phone is pushed, so the window's notice shows it.
  onWaiting: (listener) => {
    if (params.has("notice")) listener([phone])
    return () => {}
  },
}

createRoot(document.getElementById("root") as HTMLElement).render(
  <ClockProvider now={() => now} elapsed={() => 0}>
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
    </DevicesProvider>
  </ClockProvider>,
)
