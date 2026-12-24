/**
 * The calls the window makes to link its Mac to an organization and to keep
 * the organization's offers in step with the Mac: the Mac's own client for
 * `organization.*` on the Mac, and the client of each organization the window signed
 * in to (Add device › Organization) for `organization.*` and `shareOffers.create*` there.
 * Nothing here decides who may link, offer or read: each gateway does.
 */
import {
  NessaRpcError,
  OrganizationErrorCode,
  ProductMethod,
  productBounds,
  type OrganizationAttestGatewayParams,
  type OrganizationProveGatewayParams,
  type OrganizationProveGatewayResult,
  type OrganizationListKeysResult,
  type OrganizationLinkParams,
  type OrganizationLinkStatusResult,
  type OrganizationStatementResult,
  type OrganizationUnlinkResult,
  type SharesGetCandidatesResult,
  type ShareOffersCreateParams,
  type ShareOffersCreateResult,
  type ShareOffersListResult,
} from "@nessa/client/internal"

export interface MacClient {
  readonly org: {
    linkStatus(): Promise<OrganizationLinkStatusResult>
    link(params: OrganizationLinkParams): Promise<OrganizationLinkStatusResult>
    unlink(): Promise<OrganizationUnlinkResult>
    gatewayProof(
      params: OrganizationProveGatewayParams,
    ): Promise<OrganizationProveGatewayResult>
  }
}

export interface OrganizationClient {
  readonly org: {
    keys(): Promise<OrganizationListKeysResult>
    attestGateway(
      params: OrganizationAttestGatewayParams,
    ): Promise<OrganizationStatementResult>
  }
  readonly shares: {
    sentOffers(): Promise<ShareOffersListResult>
    offer(params: ShareOffersCreateParams): Promise<ShareOffersCreateResult>
    offerRevoke(offerId: string): Promise<void>
    candidates(query?: string): Promise<SharesGetCandidatesResult>
  }
  readonly productSession: {
    readonly principalId: string
    readonly methods: readonly string[]
  }
}

export function supportsOrgAttestation(
  organization: Pick<OrganizationClient, "productSession">,
): boolean {
  const { methods } = organization.productSession
  return (
    methods.includes(ProductMethod.OrganizationListKeys) &&
    methods.includes(ProductMethod.OrganizationAttestGateway)
  )
}

export function supportsOrgShareOffers(
  organization: Pick<OrganizationClient, "productSession">,
): boolean {
  const { methods } = organization.productSession
  return (
    methods.includes(ProductMethod.OrganizationListKeys) &&
    methods.includes(ProductMethod.ShareOffersList) &&
    methods.includes(ProductMethod.ShareOffersCreate) &&
    methods.includes(ProductMethod.ShareOffersRevoke)
  )
}

export function supportsOrgGuestReach(
  organization: Pick<OrganizationClient, "productSession">,
): boolean {
  const { methods } = organization.productSession
  return (
    methods.includes(ProductMethod.ShareOffersList) &&
    methods.includes(ProductMethod.OrganizationAttestGuest)
  )
}

/** One organization the window is signed in to. */
export interface SignedInOrganization {
  readonly gatewayId: string
  /** What the window calls its gateway: its address. */
  readonly label: string
}

export interface OrgLinkPorts<
  Organization extends OrganizationClient = OrganizationClient,
> {
  readonly mac: () => Promise<MacClient>
  /** The organizations the window is signed in to and connected to now. */
  readonly organizations: () => readonly SignedInOrganization[]
  /** Whether the window is signed in to this organization, not connected to it now, and may be again. */
  readonly organizationWaiting: (gatewayId: string) => boolean
  readonly organization: (gatewayId: string) => Promise<Organization>
  /** Hears each change of which organizations the window is signed in to. */
  readonly onOrganizations: (listener: () => void) => () => void
  /** What offers call the Mac: its name, as the Mac gives it. */
  readonly macName: () => Promise<string>
  readonly now: () => number
  readonly newId: () => string
}

/** `name`, cut to what a link keeps. */
export function linkedName(name: string): string {
  const characters = [...name]
  return characters.length <= productBounds.maxOrgNameCharacters
    ? name
    : characters.slice(0, productBounds.maxOrgNameCharacters).join("")
}

/**
 * Link the Mac to the organization at `gatewayId`: the Mac proves it holds
 * its key for the person the window is there, the organization registers it
 * to them, and the Mac keeps the registration. A fresh proof every time,
 * also when it renews a link it holds. A renewal names the link it renews
 * (`renews`, its registeredUntilMs), so it never brings back a link that was
 * removed while the renewal was on its way.
 */
export async function linkMac(
  ports: OrgLinkPorts,
  gatewayId: string,
  renews?: number,
): Promise<void> {
  const [mac, organization] = await Promise.all([
    ports.mac(),
    ports.organization(gatewayId),
  ])
  if (!supportsOrgAttestation(organization))
    throw new NessaRpcError(OrganizationErrorCode.Unavailable, "unavailable")
  const keys = await organization.org.keys()
  const proof = await mac.org.gatewayProof({
    organizationId: keys.organizationId,
    person: organization.productSession.principalId,
  })
  const registration = await organization.org.attestGateway({
    gatewayKey: proof.gatewayKey,
    proof: proof.proof,
    provedAtMs: proof.provedAtMs,
  })
  await mac.org.link({
    organizationId: keys.organizationId,
    organizationName: linkedName(keys.organizationName),
    keys: keys.items,
    registration: registration.statement,
    ...(keys.relay === undefined ? {} : { relay: keys.relay }),
    ...(renews === undefined ? {} : { renews }),
  })
}

/**
 * The organization the Mac is linked to, when the window is signed in to it:
 * the registry's entry for it, and the window's client there. `unlinked`
 * when the Mac is linked to none, or the window is signed in to none it is
 * linked to; `unreachable` when it is signed in to it but can't ask it now.
 * `last` is the organization's gateway as last found: while the window may
 * reach it again it is unreachable, not unlinked.
 */
export async function linkedGateway<Organization extends OrganizationClient>(
  ports: OrgLinkPorts<Organization>,
  last?: string,
): Promise<
  | {
      readonly gatewayId: string
      readonly organization: Organization
      readonly organizationId: string
      readonly name: string
    }
  | "unlinked"
  | "unreachable"
> {
  const { link } = await (await ports.mac()).org.linkStatus()
  if (!link) return "unlinked"
  let unanswered = last !== undefined && ports.organizationWaiting(last)
  for (const { gatewayId } of ports.organizations()) {
    try {
      const organization = await ports.organization(gatewayId)
      if (!supportsOrgAttestation(organization)) continue
      const keys = await organization.org.keys()
      if (keys.organizationId !== link.organizationId) continue
      return {
        gatewayId,
        organization,
        organizationId: link.organizationId,
        name: link.organizationName,
      }
    } catch {
      unanswered ||= gatewayId === last || last === undefined
    }
  }
  return unanswered ? "unreachable" : "unlinked"
}

/**
 * The organization the Mac is linked to, when the window is signed in to it:
 * the Mac names the organization, and its own gateway answers who is in it.
 */
export async function linkedOrganization(ports: OrgLinkPorts): Promise<
  | {
      readonly organizationId: string
      readonly name: string
      readonly candidates: OrganizationClient["shares"]["candidates"]
    }
  | undefined
> {
  const found = await linkedGateway(ports)
  if (typeof found === "string") return undefined
  return {
    organizationId: found.organizationId,
    name: found.name,
    candidates: (query) => found.organization.shares.candidates(query),
  }
}
