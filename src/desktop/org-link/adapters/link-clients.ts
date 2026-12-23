import type { ClientGroups } from "@nessa/client/internal"
import type { MacClient, OrganizationClient } from "../application/link-mac"

export interface SignedInClient {
  readonly calls: Pick<ClientGroups, "organization" | "sharing">
  readonly productSession: OrganizationClient["productSession"]
}

export function macClient({
  calls: { organization },
}: {
  readonly calls: Pick<ClientGroups, "organization">
}): MacClient {
  return {
    org: {
      linkStatus: () => organization.getLink(),
      link: (params) => organization.link(params),
      unlink: () => organization.unlink(),
      gatewayProof: (params) => organization.proveGateway(params),
    },
  }
}

export function organizationClient<Source extends SignedInClient>(
  client: Source,
): OrganizationClient & { readonly source: Source } {
  const { organization, sharing } = client.calls
  return {
    source: client,
    get productSession() {
      return client.productSession
    },
    org: {
      keys: () => organization.listKeys(),
      attestGateway: (params) => organization.attestGateway(params),
    },
    shares: {
      sentOffers: () => sharing.listShareOffers({ sent: true }),
      offer: ({ requestId, ...offer }) => sharing.createShareOffer(offer, { requestId }),
      offerRevoke: async (offerId) => {
        await sharing.revokeShareOffer({ offerId })
      },
      candidates: (query) => sharing.getShareCandidates(query ? { query } : {}),
    },
  }
}
