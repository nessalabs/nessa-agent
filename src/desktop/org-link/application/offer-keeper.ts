/**
 * The window's one keeper of its Mac's organization offers
 * (`docs/state/services/desktop/workspace/org-offer-keeper.md`, checked as
 * `OrgOfferKeeper.tla`). A run reads the Mac (`org.linkStatus`) and, for each
 * organization the window is signed in to, the person's own offers there,
 * then posts and withdraws until the organization offers exactly one
 * pointer per person or team the Mac shares with. A run that changed
 * anything runs once more, against fresh reads; one asked for while a run
 * goes runs after it. A link with less than half its registration left is
 * renewed in the same run.
 */
import {
  NessaRpcError,
  OrgErrorCode,
  OrgLinkErrorCode,
  productBounds,
  type OrgApi,
} from "@nessa/client/internal"
import {
  linkMac,
  supportsOrgAttestation,
  supportsOrgShareOffers,
  type OrgLinkPorts,
} from "./link-mac"
import { nothingToDo, offerPlan, type OfferSubject } from "../model/offer-plan"

/** Runs in a row a keeper makes again because the one before changed something. */
export const MOST_RUNS = 4

export interface OfferKeeper {
  /** Run now, or once more after the run that is going. */
  ask(): void
  /** Resolves once no run goes and none is asked for. */
  settled(): Promise<void>
  stop(): void
}

type OrgLinkStatusResult = Awaited<ReturnType<OrgApi["linkStatus"]>>

function subjects(status: OrgLinkStatusResult): readonly OfferSubject[] {
  return (status.sharedWith ?? []).map((subject) => ({
    kind: subject.kind === "group" ? "group" : "person",
    id: subject.id,
  }))
}

const gone = (error: unknown) =>
  error instanceof NessaRpcError && error.code === OrgErrorCode.OfferNotFound

/** `name` cut to what an offer's title holds, whole characters only. */
export function offerTitle(name: string): string {
  const encoder = new TextEncoder()
  let title = ""
  for (const character of name.trim()) {
    if (encoder.encode(title + character).length > productBounds.maxOfferTitleBytes) break
    title += character
  }
  return title
}

/** Whether the run changed anything on any organization. */
async function run(ports: OrgLinkPorts): Promise<boolean> {
  const mac = await ports.mac()
  let status = await mac.org.linkStatus()
  const gatewayKey = status.gatewayKey
  if (gatewayKey === undefined) return false
  let changed = false
  let title: string | undefined
  const named = async () => (title ??= offerTitle(await ports.macName().catch(() => "")))
  for (const { gatewayId } of ports.organizations()) {
    try {
      const organization = await ports.organization(gatewayId)
      if (!supportsOrgAttestation(organization)) continue
      const keys = await organization.org.keys()
      const link = status.link
      const here = link?.organizationId === keys.organizationId
      if (here && ports.now() >= link.renewFromMs) {
        await linkMac(ports, gatewayId, link.registeredUntilMs).then(
          () => {
            changed = true
          },
          (error: unknown) => {
            if (!(
              error instanceof NessaRpcError &&
              error.code === OrgLinkErrorCode.OrgLinkChanged
            ))
              console.warn("The Mac's link was not renewed", gatewayId, error)
          },
        )
        status = await mac.org.linkStatus()
      }
      const linked = status.link?.organizationId === keys.organizationId
      if (!supportsOrgShareOffers(organization)) continue
      const wanted = linked ? subjects(status) : []
      const { offers } = await organization.shares.sentOffers()
      const plan = offerPlan(
        wanted,
        offers,
        gatewayKey,
        !linked || status.sharedWithComplete !== false,
      )
      if (nothingToDo(plan)) continue
      const relay = linked ? status.link?.relay : undefined
      for (const subject of plan.post) {
        const name = await named()
        await organization.shares
          .offer({
            requestId: ports.newId(),
            gatewayKey,
            subject,
            ...(name === "" ? {} : { title: name }),
            ...(relay !== undefined &&
            new TextEncoder().encode(relay).length <= productBounds.maxOfferRelayBytes
              ? { relay }
              : {}),
          })
          .then(
            () => {
              changed = true
            },
            (error: unknown) => console.warn("An offer was not posted", subject, error),
          )
      }
      for (const offerId of plan.withdraw) {
        await organization.shares.offerRevoke(offerId).then(
          () => {
            changed = true
          },
          (error: unknown) => {
            if (!gone(error)) console.warn("An offer was not withdrawn", offerId, error)
          },
        )
      }
    } catch (error) {
      console.warn("The organization's offers were not kept", gatewayId, error)
    }
  }
  return changed
}

export function offerKeeper(ports: OrgLinkPorts): OfferKeeper {
  let going: Promise<void> | undefined
  let again = false
  let stopped = false
  const loop = async () => {
    let changedRuns = 0
    while (!stopped) {
      again = false
      const changed = await run(ports).catch((error: unknown) => {
        console.warn("The organization's offers were not read", error)
        return false
      })
      if (again) changedRuns = 0
      else if (changed && changedRuns < MOST_RUNS) changedRuns += 1
      else return
    }
  }
  const ask = () => {
    if (stopped) return
    if (going) {
      again = true
      return
    }
    going = loop().finally(() => {
      going = undefined
    })
  }
  return {
    ask,
    settled: async () => {
      while (going) await going
    },
    stop: () => {
      stopped = true
    },
  }
}
