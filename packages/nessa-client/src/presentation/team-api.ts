import type { RpcRequester } from "../application/session-port.js"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  ConnectorErrorCode,
  ProductMethod,
  ProfileErrorCode,
  type ApprovalMode,
  type ConnectorAuthorizeResult,
  type ConnectorChangeResult,
  type ConnectorCreateParams,
  type ConnectorListResult,
  type ConversationMutationResult,
  type GithubAppReadResult,
  type GithubAppRegisterResult,
  type ProfileChangeResult,
  type ProfileListResult,
  type ProfileSaveParams,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

type ProfileFields = {
  ownerId: string
  name: string
  agent: ProfileSaveParams["agent"]
  model: string
}

export type ProfileDraft =
  | (ProfileFields & { profileId?: undefined; approvalMode?: ApprovalMode })
  | (ProfileFields & { profileId: string; approvalMode: ApprovalMode })

export type ConnectorDraft = Omit<ConnectorCreateParams, "requestId" | "revision">

export type ProfileTarget =
  { readonly conversationId: string } | { readonly channelId: string }

export type TeamApi = {
  profiles(ownerId?: string): Promise<ProfileListResult>
  profilesFor(target: ProfileTarget): Promise<ProfileListResult>
  saveProfile(revision: number, draft: ProfileDraft): Promise<ProfileChangeResult>
  removeProfile(revision: number, profileId: string): Promise<ProfileChangeResult>
  attachConnector(
    revision: number,
    profileId: string,
    connectorId: string,
  ): Promise<ProfileChangeResult>
  detachConnector(
    revision: number,
    profileId: string,
    connectorId: string,
  ): Promise<ProfileChangeResult>
  connectors(ownerId?: string): Promise<ConnectorListResult>
  createConnector(revision: number, draft: ConnectorDraft): Promise<ConnectorChangeResult>
  removeConnector(revision: number, connectorId: string): Promise<ConnectorChangeResult>
  authorizeConnector(
    revision: number,
    connectorId: string,
  ): Promise<ConnectorAuthorizeResult>
  revokeConnector(revision: number, connectorId: string): Promise<ConnectorChangeResult>
  setProfile(
    conversationId: string,
    profileId: string,
    options?: { readonly requestId?: string; readonly ifUnbound?: boolean },
  ): Promise<ConversationMutationResult>
  githubApp(): Promise<GithubAppReadResult>
  registerGithubApp(githubOrganization?: string): Promise<GithubAppRegisterResult>
}

export function createTeamApi(port: RpcRequester, newRequestId: () => string): TeamApi {
  const session = checkedRequests(port)
  const ask = async <T>(method: string, params: Record<string, unknown>) =>
    (await session.request(method, params)) as T
  const owned = (ownerId?: string) => (ownerId === undefined ? {} : { ownerId })
  const connectorRef = <T>(method: string, revision: number, connectorId: string) =>
    ask<T>(method, { requestId: newRequestId(), revision, connectorId })
  const profileConnector = (
    method: string,
    revision: number,
    profileId: string,
    connectorId: string,
  ) =>
    ask<ProfileChangeResult>(method, {
      requestId: newRequestId(),
      revision,
      profileId,
      connectorId,
    })
  return {
    profiles: (ownerId) => ask(ProductMethod.ProfileList, owned(ownerId)),
    profilesFor: (target) =>
      ask(
        ProductMethod.ProfileList,
        "conversationId" in target
          ? { conversationId: target.conversationId }
          : { channelId: target.channelId },
      ),
    saveProfile: (revision, draft) =>
      ask(ProductMethod.ProfileSave, { requestId: newRequestId(), revision, ...draft }),
    removeProfile: (revision, profileId) =>
      ask(ProductMethod.ProfileRemove, {
        requestId: newRequestId(),
        revision,
        profileId,
      }),
    attachConnector: (revision, profileId, connectorId) =>
      profileConnector(
        ProductMethod.ProfileAttachConnector,
        revision,
        profileId,
        connectorId,
      ),
    detachConnector: (revision, profileId, connectorId) =>
      profileConnector(
        ProductMethod.ProfileDetachConnector,
        revision,
        profileId,
        connectorId,
      ),
    connectors: (ownerId) => ask(ProductMethod.ConnectorList, owned(ownerId)),
    createConnector: (revision, draft) =>
      ask(ProductMethod.ConnectorCreate, {
        requestId: newRequestId(),
        revision,
        ...draft,
      }),
    removeConnector: (revision, connectorId) =>
      connectorRef(ProductMethod.ConnectorRemove, revision, connectorId),
    authorizeConnector: (revision, connectorId) =>
      connectorRef(ProductMethod.ConnectorAuthorize, revision, connectorId),
    revokeConnector: (revision, connectorId) =>
      connectorRef(ProductMethod.ConnectorRevoke, revision, connectorId),
    setProfile: (conversationId, profileId, options) =>
      ask(ProductMethod.ConversationSetProfile, {
        conversationId,
        requestId: options?.requestId ?? newRequestId(),
        profileId,
        ...(options?.ifUnbound ? { ifUnbound: true } : {}),
      }),
    githubApp: () => ask(ProductMethod.GithubAppRead, {}),
    registerGithubApp: (githubOrganization) =>
      ask(ProductMethod.GithubAppRegister, {
        requestId: newRequestId(),
        ...(githubOrganization === undefined ? {} : { githubOrganization }),
      }),
  }
}

const refusals = new Set<string>([
  ...Object.values(ProfileErrorCode),
  ...Object.values(ConnectorErrorCode),
])

export function teamRefusal(
  error: unknown,
): ProfileErrorCode | ConnectorErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as ProfileErrorCode | ConnectorErrorCode)
    : undefined
}
