import { NessaMutationError } from "../application/mutation-error.js"
import { ProductMethod } from "../protocol/product-types.js"
import type {
  BrowserLoginCodeResult,
  CredentialIssueParams,
  CredentialListResult,
  CredentialRevokeResult,
  ExistingCredentialResult,
  IssuedCredentialResult,
  ProductCredentialMetadata,
  ProductGrant,
  ProductPrincipal,
} from "../protocol/product-types.js"
import type { RpcRequester } from "../ports/session-port.js"
import { bounds } from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/** Limits the gateway publishes for credentials: a principal id is at most this many UTF-8 bytes. */
export const credentialBounds = {
  principalIdBytes: bounds.maxPrincipalIdBytes,
} as const

/** SDK alias for {@link ProductGrant}: an action restricted to an organization-scoped resource. */
export type CredentialGrant = ProductGrant
/** SDK alias for {@link ProductCredentialMetadata}; contains no credential secret. */
export type CredentialMetadata = ProductCredentialMetadata
/** Credential issuance input. Specify a principal, its membership, and requested grants. An optional requestId makes caller-managed retries possible. */
export type IssueCredentialParams = Omit<CredentialIssueParams, "requestId"> & {
  /** Generated if omitted. Reuse this value for an explicit retry of the same operation. */
  requestId?: string
}
/** Issuance result plus the operation requestId. Narrow using "secret" in result: first issuance returns the secret, duplicate issuance returns secretUnavailable instead. */
export type IssueCredentialResult = (
  IssuedCredentialResult | ExistingCredentialResult
) & { requestId: string }
export type PrincipalKind = ProductPrincipal["kind"]

/** Authorized product credential management on the client connection. Mutations are never automatically replayed. Failures are wrapped in NessaMutationError so callers can retain requestId and inspect cause before an explicit retry. */
export type CredentialApi = {
  /** Issue once; retries with the same requestId return metadata without replaying the secret. */
  issue: (params: IssueCredentialParams) => Promise<IssueCredentialResult>
  /** List authorized credential metadata without secret evidence. */
  list: () => Promise<{
    credentials: CredentialMetadata[]
    outdated: ReadonlySet<string>
  }>
  /** Revoke once. Reuse requestId after an uncertain failure; omit to generate a UUID. */
  revoke: (
    credentialId: string,
    requestId?: string,
  ) => Promise<CredentialRevokeResult & { requestId: string }>
  /** Mint a single-use, two-minute code that signs one browser window into this gateway. Revoke the browser later with `revoke(credentialId)`. */
  loginCode: () => Promise<BrowserLoginCodeResult>
}

export function createCredentialApi(
  port: RpcRequester,
  newRequestId: () => string,
): CredentialApi {
  const session = checkedRequests(port)
  async function mutate<T>(
    requestId: string,
    perform: () => Promise<T>,
  ): Promise<T & { requestId: string }> {
    try {
      return { ...(await perform()), requestId }
    } catch (error) {
      throw new NessaMutationError(requestId, error)
    }
  }
  return {
    issue: async (params) => {
      const requestId = params.requestId ?? newRequestId()
      return mutate(
        requestId,
        async () =>
          (await session.request(ProductMethod.CredentialIssue, {
            ...params,
            requestId,
          })) as IssuedCredentialResult | ExistingCredentialResult,
      )
    },
    list: async () => {
      const credentials: CredentialMetadata[] = []
      const outdated = new Set<string>()
      let after: string | undefined
      for (;;) {
        const page = (await session.request(
          ProductMethod.CredentialList,
          after === undefined ? {} : { after },
        )) as CredentialListResult
        credentials.push(...page.credentials)
        for (const id of page.outdated ?? []) outdated.add(id)
        if (page.next === undefined) return { credentials, outdated }
        after = page.next
      }
    },
    revoke: async (credentialId, requestId = newRequestId()) =>
      mutate(
        requestId,
        async () =>
          (await session.request(ProductMethod.CredentialRevoke, {
            requestId,
            credentialId,
          })) as CredentialRevokeResult,
      ),
    loginCode: async () =>
      (await session.request(
        ProductMethod.BrowserLoginCode,
        {},
      )) as BrowserLoginCodeResult,
  }
}
