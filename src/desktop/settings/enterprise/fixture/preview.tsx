import { createRoot } from "react-dom/client"
import { NessaRpcError, type EnterpriseStatusResult } from "@nessa/client/internal"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../../styles.css"
import "../../ui/settings.css"
import { EnterpriseProvider } from "../ui/enterprise-context"
import { ClockProvider } from "../../../../clock"
import { EnterpriseAdminProvider } from "../ui/enterprise-admin-context"
import { previewAdmin } from "./preview-admin"
import { EnterpriseTab } from "../ui/enterprise-tab"
import { EnterprisePage } from "../ui/enterprise-page"
import { enterprisePage } from "../model/enterprise-page"
import { enterpriseFailure } from "../adapters/enterprise-gateway"
import type { EnterpriseGateway } from "../adapters/enterprise-gateway"
import { previewStates, type PreviewState } from "./states"

const own = {
  organizationId: "org-nessa",
  name: "Nessa Labs",
  state: "joined",
  yours: true,
} as const

const organizations: EnterpriseStatusResult["organizations"] = [
  own,
  { organizationId: "org-orbit", name: "Orbit", state: "joined", yours: false },
  {
    organizationId: "org-harbor",
    name: "Harbor Research",
    state: "leaving",
    yours: false,
  },
  {
    organizationId: "org-field",
    name: "Field Operations",
    state: "joined",
    yours: false,
  },
]

const view = (ageMs: number, fresh: boolean) => ({
  revision: 18,
  issuedAtMs: 1_765_000_000_000,
  ageMs,
  maxAgeMs: 600_000,
  fresh,
})

const served = (
  ageMs: number,
  fresh: boolean,
  complete = true,
  role: EnterpriseStatusResult["role"] = null,
): EnterpriseStatusResult => ({
  enterpriseId: "ent-acme",
  name: "Acme Group",
  ofOne: false,
  role,
  organizations: role
    ? [
        ...organizations,
        { organizationId: "org-old", name: "Old Ventures", state: "left", yours: false },
      ]
    : organizations,
  complete,
  view: view(ageMs, fresh),
})

const ofOne: EnterpriseStatusResult = {
  enterpriseId: "ent-nessa",
  name: "Nessa Labs",
  ofOne: true,
  role: "admin",
  organizations: [own],
  complete: true,
  view: view(4_000, true),
}

const never = () => new Promise<never>(() => {})

const answers: Readonly<Record<PreviewState, () => Promise<EnterpriseStatusResult>>> = {
  ofOne: async () => ofOne,
  served: async () => served(2 * 60_000 + 4_000, true),
  admin: async () => served(60_000, true, true, "admin"),
  stale: async () => served(5 * 60_000, true),
  ofOneStale: async () => ofOne,
  old: async () => served(14 * 60_000, false),
  partial: async () => served(30_000, true, false),
  reading: never,
  notConfigured: async () => {
    throw new NessaRpcError("enterprise_not_configured", "no organization link")
  },
  noView: async () => {
    throw new NessaRpcError("enterprise_unavailable", "no view yet")
  },
  failed: async () => {
    throw new Error("socket closed")
  },
}

const params = new URLSearchParams(window.location.search)
const asked = params.get("state")
const state = previewStates.find((each) => each === asked) ?? "served"
const gateway: EnterpriseGateway = {
  status: answers[state],
  rule: async () => ({
    revision: 1,
    chosen: false,
    rule: { listed: true, sharingOut: true, sharingIn: true },
  }),
  setRule: async (revision) => revision + 1,
  leave: async () => {},
}

function Preview() {
  return (
    <div
      data-surface="window"
      style={{
        height: "100%",
        overflowY: "auto",
        background: "var(--background)",
        fontSize: "var(--desktop-text-body)",
      }}
    >
      <div style={{ maxWidth: 640, margin: "0 auto", padding: "56px 28px 40px" }}>
        {state === "stale" || state === "ofOneStale" ? (
          <div className="settings-enterprise" data-settings-enterprise="">
            <EnterprisePage
              page={enterprisePage(
                {
                  kind: "read",
                  value: state === "stale" ? served(5 * 60_000, true) : ofOne,
                  stale: { error: new Error("socket closed"), retry: () => {} },
                },
                enterpriseFailure,
              )}
              reread={() => {}}
              onOpen={() => {}}
            />
          </div>
        ) : (
          <EnterpriseProvider gateway={gateway}>
            <EnterpriseAdminProvider admin={previewAdmin}>
              <EnterpriseTab />
            </EnterpriseAdminProvider>
          </EnterpriseProvider>
        )}
      </div>
    </div>
  )
}

const root = document.getElementById("root")
if (root)
  createRoot(root).render(
    <ClockProvider now={() => 1_800_000_000_000} elapsed={() => 0}>
      <Preview />
    </ClockProvider>,
  )
