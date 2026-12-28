/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
/** Why the gateway refused an enterprise method. not_supported: this gateway runs no organization link (a gateway without native enrollment); nothing changed. unavailable: the organization link, its authority or the registry could not be reached in time, the authority was busy, or the leave's outcome could not be recorded; members may have been bound or published, and a leave may still land, so read enterprise.get or ask again. */
export const EnterpriseErrorCode = {
  NotSupported: "not_supported",
  Unavailable: "unavailable",
} as const
export type EnterpriseErrorCode =
  (typeof EnterpriseErrorCode)[keyof typeof EnterpriseErrorCode]
/** Why enterprise.leave was refused, beside the EnterpriseErrorCode codes. enterprise_of_one: an enterprise of one cannot be left; its members were published and the request was recorded with this answer. enterprise_refused: the enterprise authority refused the change; details.refusal names why. enterprise_publication_too_large: the organization has more people or teams than one publication holds, so nothing was published and no leave was asked. */
export const EnterpriseLeaveErrorCode = {
  EnterpriseOfOne: "enterprise_of_one",
  EnterpriseRefused: "enterprise_refused",
  EnterprisePublicationTooLarge: "enterprise_publication_too_large",
} as const
export type EnterpriseLeaveErrorCode =
  (typeof EnterpriseLeaveErrorCode)[keyof typeof EnterpriseLeaveErrorCode]
/** A person's role in an enterprise. */
export const EnterpriseRole = { Admin: "admin", Member: "member" } as const
export type EnterpriseRole = (typeof EnterpriseRole)[keyof typeof EnterpriseRole]
/** An organization of the enterprise, as the held view lists it. */
export interface EnterpriseOrganization {
  /** The organization's id. */
  organizationId: string
  /** What the organization is called, 1 to 64 characters. */
  name: string
  /** Joined, Leaving while it leaves, Left once its leave finished. */
  state: "joined" | "leaving" | "left"
  /** True for this gateway's own organization. */
  yours: boolean
}
/** The signed view of the enterprise this gateway holds. */
export interface EnterpriseViewAge {
  /** The enterprise revision the view shows. */
  revision: number
  /** When the authority signed it, Unix milliseconds. */
  issuedAtMs: number
  /** How old it is now, by this gateway's clock. */
  ageMs: number
  /** Past this age the gateway refuses all work across organizations (enterprise_view_too_old); its own members keep working. */
  maxAgeMs: number
  /** True while ageMs is at most maxAgeMs. */
  fresh: boolean
}
/** Result of enterprise.get: the enterprise this gateway's organization is in, from the view it holds. Before the first view arrives the method answers unavailable. */
export interface EnterpriseGetResult {
  /** The enterprise's id. */
  enterpriseId: string
  /** What the enterprise is called. */
  name: string
  /** True when the organization is alone in its enterprise of one, which behaves as a solo organization always has. */
  ofOne: boolean
  /** The caller's role at the enterprise. In an enterprise of one its organization's admins are its admins; in a served enterprise the held view names them. Null when that view does not list the caller as a member of this organization. */
  role: EnterpriseRole | null
  /** The organizations the view lists, this one first, at most 1000. */
  organizations: EnterpriseOrganization[]
  /** False when the view lists more organizations than organizations holds. */
  complete: boolean
  /** The signed view of the enterprise this gateway holds, and how old it is. */
  view: EnterpriseViewAge
}
/** Whether the organization's people show in the enterprise directory. Hidden stops discovery only: people already working together keep working. */
export const OrganizationDirectoryListing = {
  Listed: "listed",
  Hidden: "hidden",
} as const
export type OrganizationDirectoryListing =
  (typeof OrganizationDirectoryListing)[keyof typeof OrganizationDirectoryListing]
/** The organization's own rule for its place in the enterprise. The registry keeps it; the enterprise sees it only in the organization's next publication. */
export interface OrganizationRule {
  directory: OrganizationDirectoryListing
  /** Whether people here may share work with other organizations of the enterprise. */
  sharingOut: boolean
  /** Whether people of other organizations may share work with people here. */
  sharingIn: boolean
}
/** Result of organization.getPolicy: the organization's rule as its registry holds it. */
export interface OrganizationGetPolicyResult {
  /** The registry revision read. organization.setPolicy takes it back as its base. */
  revision: number
  rule: OrganizationRule
  /** False while no admin has set a rule: rule is then the enterprise's own policy as the held view shows it (listed, sharing both ways without a view), which applies while the organization publishes none. */
  chosen: boolean
}
/** An organization admin sets the organization's rule, or clears it back to the default. */
export interface OrganizationSetPolicyParams {
  /** The registry revision the change was made from, as organization.getPolicy read it. Any other revision is refused revision_moved and nothing changes. */
  ifRevision: number
  /** The new rule; null clears it back to the default. */
  rule: OrganizationRule | null
}
/** A saved rule, recorded with who set it. The enterprise sees it once the organization publishes, within seconds. */
export interface OrganizationSetPolicyResult {
  /** The registry revision holding the rule. Setting the rule it already has writes nothing and answers the current revision. */
  revision: number
}
/** Why the gateway refused an organization rule method; nothing changed. invalid_request: the parameters are not a rule and a revision. revision_moved: the registry moved past the revision the change named (details: GroupRevisionConflictDetails). unavailable: the registry could not be read or written. organization_policy_limit_reached: the registry is full. */
export const OrganizationPolicyErrorCode = {
  InvalidRequest: "invalid_request",
  RevisionMoved: "revision_moved",
  Unavailable: "unavailable",
  OrganizationPolicyLimitReached: "organization_policy_limit_reached",
} as const
export type OrganizationPolicyErrorCode =
  (typeof OrganizationPolicyErrorCode)[keyof typeof OrganizationPolicyErrorCode]
/** Result of enterprise.leave: the organization published who its members are and the enterprise recorded the leave. The authority finishes it, making the organization an enterprise of one with every member it published or bound, no sooner than the view's maximum age later. Asking again answers the state the held view shows. */
export interface EnterpriseLeaveResult {
  /** The organization's state in the enterprise: leaving until the authority finishes the leave. */
  state: "leaving"
}
/** An invite token handed over by an enterprise admin. */
export interface EnterpriseTokenParams {
  /** The invite token string. */
  token: string
}
/** Result of enterprise.getInvite: decoded token fields and fingerprint, with no network call. */
export interface EnterpriseGetInviteResult {
  /** The enterprise's id. */
  enterprise: string
  /** The enterprise's name. */
  enterpriseName: string
  /** The name the enterprise gave the invited organization. */
  organizationName: string
  /** When the invite expires, Unix milliseconds. */
  expiresAtMs: number
  /** The enterprise authority's HTTP origin. */
  authorityOrigin: string
  /** Short fingerprint of the enterprise id, view key and TLS root for optional comparison. */
  fingerprint: string
}
/** Result of enterprise.join: the organization joined the enterprise. */
export interface EnterpriseJoinResult {
  /** The organization's state in the enterprise. */
  state: "joined"
  /** The enterprise's id. */
  enterprise: string
  /** The enterprise revision at which the join committed. */
  revision: number
}
/** An enterprise revision returned by repin or an enterprise admin change. */
export interface EnterpriseRevisionResult {
  /** The enterprise revision. */
  revision: number
}
/** Why enterprise.getInvite, enterprise.join or enterprise.renewLink was refused, beside EnterpriseErrorCode. */
export const EnterpriseJoinErrorCode = {
  InviteTokenInvalid: "invite_token_invalid",
  EnterpriseRefused: "enterprise_refused",
} as const
export type EnterpriseJoinErrorCode =
  (typeof EnterpriseJoinErrorCode)[keyof typeof EnterpriseJoinErrorCode]
/** Why an enterprise admin relay method was refused, beside EnterpriseErrorCode. */
export const EnterpriseAdminErrorCode = {
  EnterpriseRefused: "enterprise_refused",
  EnterpriseSignInRequired: "enterprise_sign_in_required",
  RevisionMoved: "revision_moved",
} as const
export type EnterpriseAdminErrorCode =
  (typeof EnterpriseAdminErrorCode)[keyof typeof EnterpriseAdminErrorCode]
/** Attached to a refusal coded enterprise_refused. */
export interface EnterpriseRefusedDetails {
  /** The rule the enterprise refused by, such as enterprise_of_one. */
  refusal: string
}
/** The person who issued an open enterprise invite. */
export interface EnterpriseInviteIssuer {
  /** The issuer's enterprise person id. */
  person: string
  /** The issuer's display name (up to 64 Unicode characters), falling back to their person id (up to 128 ASCII bytes). */
  name: string
}
/** An open invite listed in the held enterprise view. */
export interface EnterpriseOpenInvite {
  /** The invite's opaque reference, never the bearer invite id. */
  invite: string
  /** The name the enterprise gave the invited organization. */
  organizationName: string
  /** The enterprise admin who issued the invite, or null when issued by the authority. */
  issuedBy: EnterpriseInviteIssuer | null
  /** When the invite expires, Unix milliseconds. */
  expiresAtMs: number
}
/** Result of enterprise.listInvites: the enterprise's open invites from the held view. */
export interface EnterpriseListInvitesResult {
  /** Open invites in the held enterprise view. */
  items: EnterpriseOpenInvite[]
  /** False when the held view lists more open invites than fit in one response. */
  complete: boolean
}
/** Result of enterprise.listAdmins: the enterprise's admins from the held view, sorted by name; one whose name this gateway is not sent comes last. */
export interface EnterpriseListAdminsResult {
  /** The enterprise admins. */
  items: EnterpriseAdminRow[]
  /** False when there are more admins than fit in one response. */
  complete: boolean
}
/** One enterprise admin. */
export interface EnterpriseAdminRow {
  /** The admin's enterprise person id. */
  person: string
  /** The admin's name, or null when the held view does not hold them, such as an admin from an organization hidden from the directory. */
  name: string | null
  /** An organization the admin is a member of that the caller may see, the caller's own first, or null when there is none. */
  organization: DirectoryOrganization | null
}
/** How the enterprise's sign-in source determines membership. */
export const EnterpriseMembershipSource = {
  TokenClaim: "token_claim",
  Roster: "roster",
  Feed: "feed",
  Listing: "listing",
} as const
export type EnterpriseMembershipSource =
  (typeof EnterpriseMembershipSource)[keyof typeof EnterpriseMembershipSource]
/** An enterprise's sign-in source. */
export interface EnterpriseIdentitySource {
  /** The OIDC issuer URL. */
  issuer: string
  /** The OIDC client id. */
  client: string
  membership: EnterpriseMembershipSource
}
/** The method-specific parameters for the enterprise admin change to prepare, without ifRevision or idToken. */
export interface EnterprisePrepareAdminPayload {
  /** The invited organization's name, for enterprise.createInvite. */
  organizationName?: string
  /** When the invite expires in Unix milliseconds, for enterprise.createInvite. */
  expiresAtMs?: number
  /** The open invite's opaque reference, for enterprise.revokeInvite. */
  invite?: string
  /** The organization's id, for enterprise.removeOrganization. */
  organization?: string
  policy?: OrganizationRule
  identity?: EnterpriseIdentitySource
  /** The enterprise person ids of the enterprise admins, for enterprise.setAdmins. */
  admins?: string[]
  /** The enterprise person id, for enterprise.renamePerson. */
  person?: string
  /** The person's new display name, for enterprise.renamePerson. */
  displayName?: string
}
/** Ask the gateway for the expected revision and OIDC nonce for an enterprise admin change. */
export interface EnterprisePrepareChangeParams {
  /** The enterprise admin method to prepare. */
  method:
    | "enterprise.createInvite"
    | "enterprise.revokeInvite"
    | "enterprise.removeOrganization"
    | "enterprise.setPolicy"
    | "enterprise.setIdentity"
    | "enterprise.setAdmins"
    | "enterprise.renamePerson"
    | "enterprise.suspendPerson"
    | "enterprise.removePerson"
    | "enterprise.restorePerson"
  params: EnterprisePrepareAdminPayload
}
/** Result of enterprise.prepareChange: revision and OIDC nonce (null in an enterprise of one) for an admin change. */
export interface EnterprisePrepareChangeResult {
  /** The enterprise revision the change must commit against. */
  revision: number
  /** Base64url admin intent nonce for the OIDC ID token, or null in an enterprise of one. */
  nonce: string | null
  /** The enterprise's OIDC issuer. */
  issuer: string
  /** The enterprise's OIDC client id. */
  clientId: string
}
/** Issue an invite for an organization to join the enterprise. */
export interface EnterpriseCreateInviteParams {
  /** The name for the invited organization. */
  organizationName: string
  /** When the invite expires, Unix milliseconds. */
  expiresAtMs: number
  /** The enterprise revision the change must commit against. */
  ifRevision: number
  /** The OIDC ID token proving the admin's intent in a served enterprise. */
  idToken?: string
}
/** Result of enterprise.createInvite: the new invite token and fingerprint. */
export interface EnterpriseCreateInviteResult {
  /** The enterprise revision at which the invite committed. */
  revision: number
  /** The invite's opaque reference. */
  invite: string
  /** The bearer invite token to hand over to the invited organization's admin. */
  token: string
  /** Short fingerprint of the enterprise id, view key and TLS root. */
  fingerprint: string
  /** When the invite expires, Unix milliseconds. */
  expiresAtMs: number
}
/** Withdraw an open enterprise invite by its InviteRef. */
export interface EnterpriseRevokeInviteParams {
  /** The open invite's opaque reference. */
  invite: string
  /** The enterprise revision the change must commit against. */
  ifRevision: number
  /** The OIDC ID token proving the admin's intent in a served enterprise. */
  idToken?: string
}
/** Remove a member organization from the enterprise. */
export interface EnterpriseRemoveOrganizationParams {
  /** The organization's id. */
  organization: string
  /** The enterprise revision the change must commit against. */
  ifRevision: number
  /** The OIDC ID token proving the admin's intent in a served enterprise. */
  idToken?: string
}
/** Set the enterprise's default organization policy. */
export interface EnterpriseSetPolicyParams {
  policy: OrganizationRule
  /** The enterprise revision the change must commit against. */
  ifRevision: number
  /** The OIDC ID token proving the admin's intent in a served enterprise. */
  idToken?: string
}
/** Set the enterprise's sign-in source. */
export interface EnterpriseSetIdentityParams {
  identity: EnterpriseIdentitySource
  /** The enterprise revision the change must commit against. */
  ifRevision: number
  /** The OIDC ID token proving the admin's intent in a served enterprise. */
  idToken?: string
}
/** Replace the enterprise's list of enterprise admins. */
export interface EnterpriseSetAdminsParams {
  /** The enterprise person ids of the enterprise admins. */
  admins: string[]
  /** The enterprise revision the change must commit against. */
  ifRevision: number
  /** The OIDC ID token proving the admin's intent in a served enterprise. */
  idToken?: string
}
/** Rename a person at the enterprise. */
export interface EnterpriseRenamePersonParams {
  /** The enterprise person id to rename. */
  person: string
  /** The person's new display name. */
  displayName: string
  /** The enterprise revision the change must commit against. */
  ifRevision: number
  /** The OIDC ID token proving the admin's intent in a served enterprise. */
  idToken?: string
}
/** Suspend, remove, or restore a person at the enterprise. */
export interface EnterprisePersonStandingParams {
  /** The enterprise person id. */
  person: string
  /** The enterprise revision the change must commit against. */
  ifRevision: number
  /** The OIDC ID token proving the admin's intent in a served enterprise. */
  idToken?: string
}
/** List every person the enterprise holds (including suspended and removed), in pages of 32. */
export interface EnterpriseListPeopleParams {
  /** Optional case-insensitive filter matching display name or verified email. */
  query?: string
  /** Optional person id cursor from the previous page. */
  after?: string
  /** Optional standing filter. */
  standing?: "active" | "suspended" | "removed"
}
/** An organization a person belongs to in an enterprise admin people listing. */
export interface EnterprisePeopleOrg {
  organization: string
  name: string
}
/** One person entry returned by enterprise.listPeople. */
export interface EnterprisePeoplePerson {
  person: string
  name: string
  email: string | null
  standing: "active" | "suspended" | "removed"
  organizations: EnterprisePeopleOrg[]
}
/** A page of enterprise people returned by enterprise.listPeople. */
export interface EnterpriseListPeopleResult {
  items: EnterprisePeoplePerson[]
  next: string | null
}
/** Something a share is on: a project (a project, with its lead, every chat in it and its issues), one session or one issue. */
export interface SharedResourceRef {
  /** What kind of work it is. */
  kind: "project" | "session" | "issue"
  /** The project, session or issue id. */
  id: string
}
/** Who a share reaches: one person, or one team (and everyone in it and in the teams under it). */
export interface ShareSubjectRef {
  /** A person, or a team (group). */
  kind: "person" | "group"
  /** The person's principal id (their enterprise person id with an organizationId of another organization of the enterprise) or the group's id. */
  id: string
  /** For a person or team of the organization this gateway is linked to (organization.link), or of another organization of the enterprise: that organization's id. Absent for this gateway's own people and teams. */
  organizationId?: string
}
/** What the share allows. read: read it. comment: read it and leave comments. use: read, comment and drive it (start, steer and answer turns). */
export const ShareAccessLevel = { Read: "read", Comment: "comment", Use: "use" } as const
export type ShareAccessLevel = (typeof ShareAccessLevel)[keyof typeof ShareAccessLevel]
/** Share work with a person or a team, or change the access or end time of the share they already hold. Only someone in the work's owner may. A share never lets its holder share on, move, delete or change the work. */
export interface SharesSetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  resource: SharedResourceRef
  subject: ShareSubjectRef
  access: ShareAccessLevel
  /** When the share ends, in Unix milliseconds; after now. Absent for a share with no end. */
  endsAtMs?: number
  /** The revision the caller read the share at. The change is made only while the share is still at it (revision_moved otherwise). */
  ifRevision?: number
}
/** Stop sharing work with a person or a team. Only someone in the work's owner may; their next step is refused. */
export interface SharesRevokeParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  resource: SharedResourceRef
  subject: ShareSubjectRef
  /** The revision the caller read the share at. */
  ifRevision?: number
}
/** Result of shares.set or shares.revoke. */
export interface ShareChangeResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether anything changed. */
  applied: boolean
  /** The share's revision once the change was made; absent after a revoke. */
  revision?: number
}
/** One share, live or ended. */
export interface ShareView {
  /** The project, chat or issue the share is on. */
  resource: SharedResourceRef
  /** Who owns it now, read at this answer: where the person it is shared with reaches it. For an issue, the board it is on: pass it as `owner` to issues.get, issues.getText, issues.addComment, issues.list, issues.listChildren and issues.follow. Absent when it is gone, and in shares.listReceived when the share has ended. */
  owner?: WorkOwner
  /** What the work is called now, read at this answer: a chat's title, a project's name or an issue's title. Absent when it is gone, and in shares.listReceived when the share has ended. */
  title?: string
  /** A shared project's lead chat, read at this answer. Absent for a chat or an issue, and for a project with no lead. */
  lead?: string
  /** The person or team the work is shared with. */
  subject: ShareSubjectRef
  /** What the share lets them do: read, comment or use. */
  access: ShareAccessLevel
  /** When it ends or ended; absent for no end. */
  endsAtMs?: number
  /** The principal who last set it. */
  sharedBy: string
  /** When it was last set. */
  sharedAtMs: number
  /** Its revision, which shares.set and shares.revoke name as ifRevision. */
  revision: number
}
/** The shares on one piece of work, for someone in its owner. */
export interface SharesListParams {
  resource: SharedResourceRef
}
/** Every share on the work, live and ended, oldest first. */
export interface SharesListResult {
  /** At most 64. */
  items: ShareView[]
  /** The gateway's clock when it read these shares: a share whose endsAtMs is at or before it has ended. */
  serverNowMs: number
}
/** Where the next page of shares.listReceived starts. */
export interface ShareReceivedCursor {
  resource: SharedResourceRef
  subject: ShareSubjectRef
}
/** What is shared with the caller or a team they are in now, a page at a time. The first page names no cursor. */
export interface SharesListReceivedParams {
  /** Absent on the first page. */
  after?: ShareReceivedCursor
}
/** One page of the shares that reach the caller. A share that has ended is listed so the caller can be told it ended. */
export interface SharesListReceivedResult {
  /** At most 32. */
  items: ShareView[]
  /** The gateway's clock when it read these shares: a share whose endsAtMs is at or before it has ended. */
  serverNowMs: number
  /** Present when there may be more. */
  next?: ShareReceivedCursor
}
/** The chats of one project, as a share of it, or of a chat in it, lets the caller read them. */
export interface SharesListSessionsParams {
  /** The shared project's project id, as shares.listReceived names it. */
  projectId: string
}
/** The unarchived chats in that project the caller may read now, newest first, each admitted by the same sessions.get decision every read takes. A project that reaches the caller no chat, or is not there, answers none. */
export interface SharesListSessionsResult {
  /** At most 200. */
  items: SessionSummary[]
  /** False when more chats than these were left out. */
  complete: boolean
}
/** Who in the caller's organization work can be shared with. */
export interface SharesGetCandidatesParams {
  /** Only the people whose principal id, and the teams whose name or id, contain this text, ignoring case: how a picker reaches someone a full answer left out. */
  query?: string
}
/** The people of the caller's organization, the caller first, and its teams, the root first; then the people and teams of each other organization of the enterprise that may be shared with. Whether a share is given is still shares.set's to decide. */
export interface SharesGetCandidatesResult {
  /** At most 128. */
  people: OwnerPerson[]
  /** At most 256. */
  teams: ShareCandidateTeam[]
  /** The other organizations with somebody to share with, sorted by name. A person in several of them is listed once, and nobody already in people. Absent when there are none. */
  elsewhere?: ShareCandidateOrganization[]
  /** False when there are more people or teams than one answer lists. */
  complete: boolean
}
/** Another organization of the enterprise, and who in it may be shared with. A share names its id as the subject's organizationId. */
export interface ShareCandidateOrganization {
  organization: DirectoryOrganization
  /** At most 128, sorted by name. */
  people: ShareCandidatePerson[]
  /** At most 256, sorted by name. */
  teams: ShareCandidateOutsideTeam[]
}
/** A person of another organization of the enterprise. */
export interface ShareCandidatePerson {
  /** Their enterprise person id, as a share subject. */
  id: string
  /** What they are called. */
  name: PersonName
}
/** A team of another organization of the enterprise. */
export interface ShareCandidateOutsideTeam {
  /** The team id, as a share subject. */
  id: string
  /** The team name. */
  name: string
}
/** A team of the caller's organization. */
export interface ShareCandidateTeam {
  /** The team id, as a share subject. */
  id: string
  /** The team name. */
  name: string
  /** How many people reach it. */
  people: number
}
/** Why the gateway refused a share method. invalid_request: a malformed resource, subject, access or end time, or an end time not after now. share_not_found: the work does not exist or the caller is not in its owner. share_subject_not_found: no active person or live team of the organization has that id. revision_moved: the share is no longer at ifRevision. share_limit_reached: the work already holds 64 shares. unavailable: the shares could not be read or saved; when the answer says so, a change may have been saved. */
export const ShareErrorCode = {
  InvalidRequest: "invalid_request",
  ShareNotFound: "share_not_found",
  ShareSubjectNotFound: "share_subject_not_found",
  RevisionMoved: "revision_moved",
  ShareLimitReached: "share_limit_reached",
  Unavailable: "unavailable",
} as const
export type ShareErrorCode = (typeof ShareErrorCode)[keyof typeof ShareErrorCode]
/** Server challenge received before authentication. The SDK checks version overlap, then returns the nonce with credential evidence; callers normally use connect instead of building this payload. */
export interface ConnectionChallenge {
  /** Lowest protocol version accepted by the gateway. */
  minVersion: number
  /** Highest protocol version accepted by the gateway. */
  maxVersion: number
  /** Single-handshake challenge value to return unchanged when authenticating. */
  nonce: string
  /** Challenge deadline as Unix seconds, rounded up from millisecond wall time. The server enforces one monotonic timeout including challenge delivery; expiry closes with retryable handshake_timeout. */
  expiresAtSeconds: number
}
/** Caller identification sent during the product handshake. This metadata does not grant permissions. */
export interface ProductClientMetadata {
  /** Identifier of the connecting client application or instance. */
  id: string
}
/** Kind of user-facing surface. The same closed set as protocol/schemas/v1/common.json SurfaceKind; generation refuses a drift. Metadata only: it does not grant permissions. */
export const ProductSurfaceKind = {
  Panel: "panel",
  Web: "web",
  Desktop: "desktop",
  Cli: "cli",
} as const
export type ProductSurfaceKind =
  (typeof ProductSurfaceKind)[keyof typeof ProductSurfaceKind]
/** Surface the handshake names so the gateway can tell connections that share a credential apart. The credential still decides identity. */
export interface ProductSurface {
  /** Kind of user-facing surface. */
  kind: ProductSurfaceKind
  /** Identifier distinguishing instances of this surface. */
  instance: string
}
/** Wire request for connection.authenticate. connect builds this after validating the server challenge; a successful response is ConnectionReady. */
export interface ConnectionAuthenticateParams {
  /** Lowest protocol version supported by this client. */
  minVersion: number
  /** Highest protocol version supported by this client. */
  maxVersion: number
  /** Nonce from the current ConnectionChallenge; a reconnect obtains a new one. */
  nonce: string
  /** Opaque secret credential evidence. Send only during authentication; do not log it. */
  credential: string
  /** Descriptive client metadata, separate from authenticated identity. */
  client: ProductClientMetadata
  /** Surface kind and instance. Descriptive only; the credential decides the principal. */
  surface: ProductSurface
}
/** Authenticated connection snapshot returned by the product handshake and connection.get(). Links the principal, organization membership, credential, and gateway. It describes current restrictions; the server checks current authorization again for every command. */
export interface ConnectionReady {
  /** Negotiated product protocol version. */
  version: 1
  /** Identifier of the connected gateway. */
  gatewayId: string
  /** The release version this gateway was built as, such as 0.2.1. A client compares it with its own to tell a gateway that needs updating. It is not the protocol version. */
  buildVersion: string
  /** Authenticated human, integration, agent, or paired peer gateway identity. */
  principalId: string
  /** Organization in which this connection operates. */
  organizationId: string
  /** Membership connecting the principal to this organization. */
  membershipId: string
  /** Credential used to authenticate this connection. */
  credentialId: string
  /** Gateway audience to which the credential is bound. */
  audienceId: string
  /** Exclusive Unix seconds, or null for no expiry. */
  expiresAtSeconds: number | null
  /** Every restriction on the connection credential is included. If the complete snapshot cannot fit, the gateway refuses the response. */
  complete: true
  /** Every current credential restriction. The response must fit an ordinary frame. */
  grants: ProductGrant[]
  /** Registered product methods; permission is checked for every command. */
  methods: string[]
}
/** Identity that acts in the product: a human, integration, agent, or paired peer gateway. A principal needs an active organization membership and an appropriate credential to access the gateway. */
export interface ProductPrincipal {
  /** Stable identifier for this identity, at most 256 UTF-8 bytes. `x-utf8MaxBytes` is the gateway's identifier limit. */
  id: string
  /** Category of actor; this alone does not grant access. */
  kind: PrincipalKind
  /** Required when a human is registered; absent for any other kind. */
  displayName?: PersonName
}
/** A person's display name, 1 to 64 characters with no surrounding whitespace or control characters. An organization admin gives it when registering a human principal, which then requires it, and changes it with people.rename. */
export type PersonName = string
/** Relationship between a principal and an organization. The role participates in authorization and disabled membership prevents access. */
export interface ProductMembership {
  /** Stable identifier of this membership. */
  id: string
  /** Principal associated with the membership. */
  principalId: string
  /** Organization the principal belongs to. */
  organizationId: string
  /** Organization role evaluated by authorization policy. */
  role: MembershipRole
  /** Whether the membership is active or disabled. */
  state: MembershipState
}
/** Organization-scoped authorization target used by ProductGrant. The gateway resolves the actual resource for each operation before checking policy. */
export interface ProductResource {
  /** Organization owning the resource; must match the credential organization. */
  organizationId: string
  /** Resource identifier, such as the gateway ID for server operations. */
  id: string
}
/** One action/resource restriction on a credential. Used in credential issuance, credential metadata, and authenticated connection snapshots. A grant is not a standalone permission: current membership and server policy must also allow the operation.

For example, { action: "machines.read", resource: { organizationId: "personal", id: "gateway" } } scopes that read to that gateway; use the actual organization and gateway identifiers from your installation. */
export interface ProductGrant {
  /** Authorization action, for example machines.read. This is a policy action rather than an RPC method name such as gateway.getHealth. */
  action: string
  /** Exact organization-scoped target on which this action is requested. */
  resource: ProductResource
}
/** Non-secret description of a credential returned by issue and list operations. Describes who it authenticates, its gateway audience, lifetime, and grant restrictions; it cannot itself authenticate a connection. */
export interface ProductCredentialMetadata {
  /** Identifier used to revoke this credential. */
  id: string
  /** Identity authenticated by the credential. */
  principalId: string
  /** Organization in which the credential applies. */
  organizationId: string
  /** Gateway audience allowed to accept this credential. */
  audienceId: string
  /** Creation time in Unix seconds. */
  issuedAtSeconds: number
  /** Exclusive Unix seconds, or null for no expiry. */
  expiresAtSeconds: number | null
  /** Revocation time in Unix seconds, or null if not revoked. */
  revokedAtSeconds: number | null
  /** All action/resource restrictions evaluated along with current server policy. */
  grants: ProductGrant[]
}
/** Wire input for issuing a scoped credential. Prefer client.organization.issueCredential, which makes the request ID. Reuse the same ID and inputs when explicitly retrying an uncertain result. */
export interface CredentialsIssueParams {
  /** Idempotency key identifying this issuance operation. */
  requestId: string
  /** Identity the new credential will authenticate. */
  principal: ProductPrincipal
  /** Organization membership associated with that principal. */
  membership: ProductMembership
  /** Exclusive Unix seconds, or null for no expiry. */
  expiresAtSeconds?: number | null
  /** Requested action/resource restrictions; at least one is required. */
  grants: ProductGrant[]
}
/** Request one page of credential metadata. */
export interface CredentialsListParams {
  /** The previous page's next cursor. Omit for the first page. */
  after?: string
}
/** Wire input for credentials.revoke. Prefer client.organization.revokeCredential, which makes the request ID. */
export interface CredentialsRevokeParams {
  /** Idempotency key to reuse for retries of this revocation. */
  requestId: string
  /** Identifier of the credential to revoke. */
  credentialId: string
}
/** Wire input for credentials.issueForWindow: mint one credential on the gateway's catalogue-owner principal (surface:nessa-panel when provisioned, else the owner) with its grants, without rotating existing credentials. */
export interface CredentialsIssueForWindowParams {
  /** Stable client key (such as a laptop's host-client key), carried in the issued credential id so later mints for the same client revoke only its earlier credentials. */
  client: string
}
/** First successful issuance response. Contains secret evidence only once; keep it in private storage before discarding the result. */
export interface IssuedCredentialResult {
  /** Non-secret metadata for the issued credential. */
  credential: ProductCredentialMetadata
  /** One-time credential evidence accepted by product connect auth. It is not replayed on a duplicate request. */
  secret: string
}
/** Response when the issuance request ID already completed. Metadata is returned, but the original secret cannot be recovered by retrying. */
export interface CredentialsIssueResult {
  /** Metadata for the previously issued credential. */
  credential: ProductCredentialMetadata
  /** Always true: this response does not contain a usable secret. */
  secretUnavailable: true
}
/** Credentials visible to the authorized caller, without secret evidence. */
export interface CredentialsListResult {
  /** Non-secret credential records returned by the gateway. */
  items: ProductCredentialMetadata[]
  /** Ids, among these credentials, that can do nothing any more and have to be made again: a paired device that no longer holds what its pairing gave, or a credential with no permission this gateway knows. Absent when there is none. */
  outdated?: string[]
  /** Send as after to read the next page. Absent at the end. */
  next?: string
}
/** Acknowledgement of a credential revocation. */
export interface CredentialsRevokeResult {
  /** Identifier of the revoked credential. */
  credentialId: string
  /** Authorization-state revision returned by the mutation. */
  revision: number
}
/** The caller's organization's groups, read at one registry revision. Only an organization admin may list them or their members (Cedar organization.manage). */
export interface GroupsListResult {
  /** The registry revision this list was read at. Every group change names it. */
  revision: number
  /** The organization's live groups, the root group first. Deleted groups are not listed. */
  items: GroupView[]
}
/** One live group. */
export interface GroupView {
  /** The group's id. */
  groupId: string
  /** The group this one sits under; null only for the organization's root group, which every member reaches and which is never moved or deleted. */
  parentId: string | null
  /** The group's name: 1 to 80 characters, no surrounding whitespace or control characters. */
  name: string
  /** How many people are in this group: those put directly in it, and for the organization's root every person in the organization. groups.listMembers lists them. */
  memberCount: number
}
/** A membership in a group, and the principal it belongs to. */
export interface GroupMemberView {
  /** The membership's id. */
  membershipId: string
  /** The principal the membership belongs to. */
  principalId: string
  /** Their role in the organization, the same in every group. */
  role: MembershipRole
  /** Absent for a person registered before people had names, until an admin names them. */
  displayName?: PersonName
}
/** List the memberships put directly in one group. */
export interface GroupsListMembersParams {
  /** A live group of the caller's organization. */
  groupId: string
}
/** One group's members at one registry revision: those put directly in it, and for the root every person in the organization. */
export interface GroupsListMembersResult {
  /** The registry revision the members were read at. */
  revision: number
  /** The group read. */
  groupId: string
  /** The memberships put directly in the group. A member also reaches every group above it. */
  items: GroupMemberView[]
}
/** Make a group under a live group. A chain from any group up to the root holds at most 8 groups, the root included; past it the change is refused group_too_deep. */
export interface GroupsCreateParams {
  /** The registry revision the change was made from, as groups.list last read it. Any other revision is refused revision_moved and nothing changes. */
  ifRevision: number
  /** The live group to put it under. */
  parentId: string
  /** The group's name: 1 to 80 characters, no surrounding whitespace or control characters. */
  name: string
}
/** Rename a live group, the root included. */
export interface GroupsRenameParams {
  /** The registry revision the change was made from, as groups.list last read it. Any other revision is refused revision_moved and nothing changes. */
  ifRevision: number
  /** The group to rename. */
  groupId: string
  /** The group's name: 1 to 80 characters, no surrounding whitespace or control characters. */
  name: string
}
/** An organization admin gives a person a new display name. Only admins name people, their own name included. */
export interface PeopleRenameParams {
  /** The registry revision the rename was made from, as the people answer last read it. Any other revision is refused revision_moved and nothing changes. */
  ifRevision: number
  /** A person in the caller's organization, the caller included. */
  principalId: string
  displayName: PersonName
}
/** A saved rename, recorded with who made it. */
export interface PeopleRenameResult {
  /** The registry revision that saved the rename. */
  revision: number
}
/** Who decides which people are members of a hosted organization. feed: the identity provider's membership events. listing: the identity provider's member list. roster: this gateway's own invite list. token: the identity provider's tokens alone. Whether organization admins manage people here with invites.create, invites.revoke, people.remove, people.restore and people.setRole is OrganizationGetMembershipSourceResult.managed, not the source: a roster is always managed, and a listing is managed when this gateway can write to the provider. */
export const MembershipSource = {
  Feed: "feed",
  Listing: "listing",
  Roster: "roster",
  Token: "token",
} as const
export type MembershipSource = (typeof MembershipSource)[keyof typeof MembershipSource]
/** How this gateway's people come and go, so a client offers inviting only where managed is true. */
export interface OrganizationGetMembershipSourceResult {
  /** Who decides membership on this gateway. Absent when the gateway has no identity provider: its people are the ones it issued credentials to. */
  source?: MembershipSource
  /** True when organization admins add and remove people here: invites.create, invites.list, invites.revoke, people.remove, people.restore and people.setRole work. That is a roster, and a listing whose provider this gateway writes to (Amazon Cognito). False everywhere else: people come and go at the identity provider and those methods are refused membership_managed_by_provider. */
  managed: boolean
}
/** An organization admin invites an email address. The first person who signs in with that verified address is let in with this role. An earlier waiting invite for the same address is replaced. An invite lapses after 14 days. */
export interface InvitesCreateParams {
  /** The address to invite: one local part and one domain around a single @, at most 254 bytes. It is trimmed and ASCII lower-cased before it is stored and compared. */
  email: string
  /** The role the person gets when they first sign in. */
  role: MembershipRole
  /** The name the person gets when they first sign in. Left out, the identity provider's profile names them. */
  displayName?: PersonName
}
/** A stored invite. */
export interface InvitesCreateResult {
  /** The new invite, as invites.list lists it and invites.revoke names it. */
  inviteId: string
}
/** An organization admin takes back a waiting invite. Nobody is let in by it afterwards. */
export interface InvitesRevokeParams {
  /** A waiting invite, as invites.create answered or invites.list listed it. */
  inviteId: string
}
/** An organization admin removes a person. Their open connections close with authorization_lost at the gateway's next re-check, and they stay out until an admin restores them or invites their address again. */
export interface PeopleRemoveParams {
  /** A person the roster let in. */
  principalId: string
}
/** An organization admin lets a removed person back in as the same principal, so their groups and shares are theirs again. */
export interface PeopleRestoreParams {
  /** A removed person. */
  principalId: string
  /** The role they come back with. */
  role: MembershipRole
}
/** An organization admin makes a person an admin or a member. */
export interface PeopleSetRoleParams {
  /** A person the roster let in who is not removed. */
  principalId: string
  /** Their role from now on. */
  role: MembershipRole
}
/** The change was saved, with who made it. */
export interface PersonChangeResult {}
/** One invite nobody has signed in with yet. */
export interface PersonInvite {
  /** Names this invite to invites.revoke. */
  inviteId: string
  /** The invited address, trimmed and ASCII lower-cased. */
  email: string
  /** The role the person gets when they first sign in. */
  role: MembershipRole
  /** The name the invite gives the person, when it names one. */
  displayName?: PersonName
  /** The admin who invited. Absent for the first admin, whom the deployment's settings name, and for an invite the identity provider keeps, which does not say who made it. */
  invitedBy?: string
  /** When the invite was stored, in Unix seconds. */
  invitedAtSeconds: number
  /** When the invite lapses, in Unix seconds. Absent for an invite the identity provider keeps: the provider decides how long its temporary password works, and inviting the address again sends a new one. */
  expiresAtSeconds?: number
}
/** Read one page of the invites waiting on this gateway's roster. */
export interface InvitesListParams {
  /** The next of the page before. Left out, the list starts at the oldest waiting invite. */
  after?: string
}
/** One page of the invites waiting on this gateway's roster. */
export interface InvitesListResult {
  /** Waiting invites in the order they were made, oldest first, at most 32 a page. At most one per address. */
  items: PersonInvite[]
  /** Present when more invites wait after this page: pass it as after to read them. An invite made, used or withdrawn between two pages is never listed twice. */
  next?: string
}
/** Put a group, with everything under it, under another live group. Refused group_cycle when the new parent sits under the group, group_too_deep past the depth cap, and group_root_fixed for the root. */
export interface GroupsMoveParams {
  /** The registry revision the change was made from, as groups.list last read it. Any other revision is refused revision_moved and nothing changes. */
  ifRevision: number
  /** The group to move. */
  groupId: string
  /** The live group to put it under. */
  parentId: string
}
/** Delete a group and its memberships. Refused while it has child groups (group_has_children) or still owns projects, sessions or issues (group_owns_resources), or is shared with (group_has_shares), and always for the root. Its id is never used again. */
export interface GroupsDeleteParams {
  /** The registry revision the change was made from, as groups.list last read it. Any other revision is refused revision_moved and nothing changes. */
  ifRevision: number
  /** The group to delete. */
  groupId: string
}
/** Put a membership of the caller's organization in a group (groups.addMember, active memberships only) or take it out (groups.removeMember). An admin may change any membership, their own included. A disabled membership leaves every group at once without a change here. */
export interface GroupMemberParams {
  /** The registry revision the change was made from, as groups.list last read it. Any other revision is refused revision_moved and nothing changes. */
  ifRevision: number
  /** The group. */
  groupId: string
  /** A membership of the caller's organization. */
  membershipId: string
}
/** A saved group change, recorded with who made it. */
export interface GroupChangeResult {
  /** The registry revision that saved the change. The next change names it. */
  revision: number
  /** The group the change was about; for groups.create, the new group's id. */
  groupId: string
}
/** What an app is told beside not_allowed. It is read from the method, what the call asks for and the rights held, never from what the call named, so it doesn't tell whether that exists. Neither field is there when the app holds every right the call can need. */
export interface NotAllowedDetails {
  /** A right this call can need that the app's credential doesn't hold, as a package asks for it. */
  missing?: string
  /** The method is open to no app, whatever its rights. */
  closed?: true
}
/** Attached to a refusal coded revision_moved. */
export interface GroupRevisionConflictDetails {
  /** The registry revision now. List again before making the change again. */
  revision: number
}
/** Why the gateway refused a group method. Nothing changed, except that unavailable may come after the change was saved: the refusal's `applied` says which. invalid_request: a name or id that is not one a group holds. revision_moved: the registry moved past the revision the change named (details: GroupRevisionConflictDetails). group_not_found: no live group has that id in the caller's organization. group_parent_not_found: the parent is not a live group of the organization. group_root_fixed: the root group is never moved or deleted, and holds every person, so no one is added to or removed from it. group_cycle: the new parent sits under the group. group_too_deep: a chain would hold more than 8 groups. group_has_children: the group has child groups. group_owns_resources: the group still owns projects, sessions or issues; move them first. group_has_shares: a share names the group; remove those shares first. group_member_not_found: no membership of the organization has that id, or it is disabled. group_member_exists and group_not_member: the membership is already in, or not in, the group. group_limit_reached: the organization keeps 64 live groups or 512 ever made, or the group holds 32 members. unavailable: the registry could not be read or the change saved. */
export const GroupErrorCode = {
  InvalidRequest: "invalid_request",
  RevisionMoved: "revision_moved",
  GroupNotFound: "group_not_found",
  GroupParentNotFound: "group_parent_not_found",
  GroupRootFixed: "group_root_fixed",
  GroupCycle: "group_cycle",
  GroupTooDeep: "group_too_deep",
  GroupHasChildren: "group_has_children",
  GroupOwnsResources: "group_owns_resources",
  GroupHasShares: "group_has_shares",
  GroupMemberNotFound: "group_member_not_found",
  GroupMemberExists: "group_member_exists",
  GroupNotMember: "group_not_member",
  GroupLimitReached: "group_limit_reached",
  Unavailable: "unavailable",
} as const
export type GroupErrorCode = (typeof GroupErrorCode)[keyof typeof GroupErrorCode]
/** Why the gateway refused a person method; nothing changed. invalid_request: the name is empty, longer than 64 characters, has a control character or space at either end, the id is not a principal id or an invite id, or the email is not one address. revision_moved: the registry moved past the revision the rename named (details: GroupRevisionConflictDetails). person_not_found: people.rename: no active human of the caller's organization has that id; people.remove, people.restore and people.setRole: the roster let no such person in. person_limit_reached: the registry keeps no more renames, or no more waiting invites. unavailable: the registry could not be read or the change saved, or this gateway no longer leads its deployment; asking again may succeed. membership_managed_by_provider: this gateway does not keep the roster, so people are invited, removed and given roles at the identity provider, or it has no identity provider at all (organization.getMembershipSource says which). invite_not_found: no waiting invite has that id; it was used, withdrawn, replaced or has lapsed. person_standing_conflict: people.restore named a person who is not removed, or people.setRole a person who is. person_last_admin: people.remove or people.setRole would leave the organization with no admin; make someone else an admin first. */
export const PersonErrorCode = {
  InvalidRequest: "invalid_request",
  RevisionMoved: "revision_moved",
  PersonNotFound: "person_not_found",
  PersonLimitReached: "person_limit_reached",
  Unavailable: "unavailable",
  MembershipManagedByProvider: "membership_managed_by_provider",
  InviteNotFound: "invite_not_found",
  PersonStandingConflict: "person_standing_conflict",
  PersonLastAdmin: "person_last_admin",
} as const
export type PersonErrorCode = (typeof PersonErrorCode)[keyof typeof PersonErrorCode]
/** Connection termination reasons used to determine whether connection recovery is allowed. Revocation, expiry, authorization loss, and incompatible protocols are terminal; transient transport and gateway failures may retry. A gateway that is draining (a deploy, or a hosted deployment handing its leadership to another replica) closes with temporary_unavailable (4010) and a retryAfterMs hint; the client reconnects to the same address, and a standby replica relays it to the leader. A connection bridged to a teammate's personal gateway (/guest/<key>/session) closes with the bridge's own reasons for anything the personal gateway or the relay decided: guest_away (the relay says the gateway is not connected to it), guest_retry (ask for a fresh statement and open again), guest_ended (the personal gateway refused or ended the guest, or another window of the person took the bridge); the bridged client does not reconnect by itself. */
export const ConnectionCloseReason = {
  AuthenticationFailed: "authentication_failed",
  CredentialRevoked: "credential_revoked",
  CredentialExpired: "credential_expired",
  AuthorizationLost: "authorization_lost",
  ProtocolIncompatible: "protocol_incompatible",
  HandshakeTimeout: "handshake_timeout",
  TemporaryUnavailable: "temporary_unavailable",
  GatewayRestarting: "gateway_restarting",
  GatewayOverloaded: "gateway_overloaded",
  ServerShutdown: "server_shutdown",
  TransportInterrupted: "transport_interrupted",
  GuestAway: "guest_away",
  GuestRetry: "guest_retry",
  GuestEnded: "guest_ended",
} as const
export type ConnectionCloseReason =
  (typeof ConnectionCloseReason)[keyof typeof ConnectionCloseReason]
export const sessionClosePolicy = {
  authentication_failed: { webSocketCode: 4001, retryable: false },
  credential_revoked: { webSocketCode: 4002, retryable: false },
  credential_expired: { webSocketCode: 4003, retryable: false },
  authorization_lost: { webSocketCode: 4004, retryable: false },
  protocol_incompatible: { webSocketCode: 4005, retryable: false },
  handshake_timeout: { webSocketCode: 4006, retryable: true },
  temporary_unavailable: { webSocketCode: 4010, retryable: true },
  gateway_restarting: { webSocketCode: 1012, retryable: true },
  gateway_overloaded: { webSocketCode: 1013, retryable: true },
  server_shutdown: { webSocketCode: 1000, retryable: false },
  transport_interrupted: { webSocketCode: 1006, retryable: true },
  guest_away: { webSocketCode: 4011, retryable: true },
  guest_retry: { webSocketCode: 4012, retryable: true },
  guest_ended: { webSocketCode: 4013, retryable: false },
} as const
/** Supported categories of authenticated actors: human users, integrations, agents, and paired peer gateways. Only device pairing creates a gateway principal; credentials.issue refuses one. */
export const PrincipalKind = {
  Human: "human",
  Integration: "integration",
  Agent: "agent",
  Gateway: "gateway",
} as const
export type PrincipalKind = (typeof PrincipalKind)[keyof typeof PrincipalKind]
/** Organization roles understood by product authorization policy. */
export const MembershipRole = { Admin: "admin", Member: "member" } as const
export type MembershipRole = (typeof MembershipRole)[keyof typeof MembershipRole]
/** Membership availability. Disabled membership prevents access even when credential evidence is valid. */
export const MembershipState = { Active: "active", Disabled: "disabled" } as const
export type MembershipState = (typeof MembershipState)[keyof typeof MembershipState]
/** Structured WebSocket close reason. The SDK derives retry policy from the numeric close code and accepts matching, bounded server delay hints. */
export interface ConnectionEnded {
  /** Product reason corresponding to the WebSocket close code. */
  code: ConnectionCloseReason
  /** Whether the reason permits connection recovery; cannot override numeric-code policy. */
  retryable: boolean
  /** Optional server delay hint in milliseconds, bounded to 60,000. */
  retryAfterMs?: number
}
/** Current invocation status, including unresolved interrupted history. */
export const SessionMessageStatus = {
  Queued: "queued",
  Running: "running",
  Completed: "completed",
  Cancelled: "cancelled",
  Failed: "failed",
  Injected: "injected",
  Unresolved: "unresolved",
} as const
export type SessionMessageStatus =
  (typeof SessionMessageStatus)[keyof typeof SessionMessageStatus]
/** How an admitted input waits for dispatch. */
export const SessionPendingMode = { Queued: "queued", Steering: "steering" } as const
export type SessionPendingMode =
  (typeof SessionPendingMode)[keyof typeof SessionPendingMode]
/** How the gateway accepted or recovered this submission. */
export const SessionDisposition = {
  Queued: "queued",
  Injected: "injected",
  Settled: "settled",
} as const
export type SessionDisposition =
  (typeof SessionDisposition)[keyof typeof SessionDisposition]
/** Current provider attachment state. This is presentation state and grants no operation authority. */
export const SessionLifecyclePhase = {
  Absent: "absent",
  Starting: "starting",
  Attached: "attached",
  Failed: "failed",
} as const
export type SessionLifecyclePhase =
  (typeof SessionLifecyclePhase)[keyof typeof SessionLifecyclePhase]
/** Stable category for a provider attachment failure. agent_unavailable: the gateway does not offer the session's agent right now (see SessionErrorCode agent_unavailable), so it was never started. context_not_restored: the agent refused to reopen the session's saved agent session (it answered session/resume with an error, or offers no resume); and the one new agent session opened in its place failed too; a new message is refused with context_not_restored, and sessions.startFresh goes on in a new agent session. agent_exited: the agent's process ended before it answered initialize; exit says how, and what it printed is in the gateway log only. */
export const SessionStartupFailureCode = {
  Audit: "audit",
  Provider: "provider",
  Storage: "storage",
  Cleanup: "cleanup",
  AgentUnavailable: "agent_unavailable",
  ContextNotRestored: "context_not_restored",
  AgentExited: "agent_exited",
} as const
export type SessionStartupFailureCode =
  (typeof SessionStartupFailureCode)[keyof typeof SessionStartupFailureCode]
/** Bounded presentation of the latest provider attachment failure. It carries no admission or cleanup authority. */
export interface SessionStartupFailure {
  /** Stable failure category. */
  code: SessionStartupFailureCode
  /** Bounded diagnostic suitable for display, at most 2048 UTF-8 bytes. `x-utf8MaxBytes` is the authoritative byte bound; `maxLength` is a coarse code-point bound. */
  message: string
  /** How the agent's process ended. Present exactly when code is agent_exited. */
  exit?: SessionAgentExit
}
/** How an agent's process ended before it answered initialize, as the operating system reported it: an exit code, a signal's number, or neither when it is not known. Also the details of a refusal coded agent_exited. */
export interface SessionAgentExit {
  /** The process's exit code, when it exited on its own. */
  code?: number
  /** The number of the signal that ended it (Unix), when a signal did. */
  signal?: number
}
/** Bounded late failure to acknowledge mandatory attachment audit evidence. It carries no lifecycle authority. */
export interface SessionAttachmentEvidenceFailure {
  /** Mandatory attachment audit was not acknowledged. */
  code: "audit"
  /** Bounded diagnostic suitable for display, at most 2048 UTF-8 bytes. `x-utf8MaxBytes` is the authoritative byte bound; `maxLength` is a coarse code-point bound. */
  message: string
}
/** Current provider attachment lifecycle for this session. */
export interface SessionLifecycle {
  /** Current provider attachment phase. */
  phase: SessionLifecyclePhase
  /** Present exactly when phase is failed. */
  failure?: SessionStartupFailure
  /** Late mandatory attachment-audit failure retained independently of the current phase. It grants no lifecycle authority. */
  evidenceFailure?: SessionAttachmentEvidenceFailure
}
/** Whether Nessa can deliver a deny choice offered by a provider permission review. */
export const PermissionDenialSupport = {
  Unknown: "unknown",
  Unsupported: "unsupported",
  SupportedForOfferedPermissionReviews: "supported_for_offered_permission_reviews",
} as const
export type PermissionDenialSupport =
  (typeof PermissionDenialSupport)[keyof typeof PermissionDenialSupport]
/** Whether suppression of user-configured provider hooks has been verified. */
export const NativeHookSuppressionSupport = {
  Unknown: "unknown",
  Unsupported: "unsupported",
  SupportedForUserConfiguredHooks: "supported_for_user_configured_hooks",
} as const
export type NativeHookSuppressionSupport =
  (typeof NativeHookSuppressionSupport)[keyof typeof NativeHookSuppressionSupport]
/** Whether this launch allows the harness's own hooks. Off asks the harness to leave them off. On means hooks can approve, deny, or change a tool call and its result without Nessa asking, and can run commands when the agent starts. On does not prove a hook ran, and it does not change nativeHookSuppression. */
export const NativeHooksChoice = { Off: "off", On: "on" } as const
export type NativeHooksChoice = (typeof NativeHooksChoice)[keyof typeof NativeHooksChoice]
/** A harness whose own hooks the caller can allow. OpenCode is not in this set and stays suppressed. */
export const NativeHooksAgent = { Claude: "claude", Codex: "codex" } as const
export type NativeHooksAgent = (typeof NativeHooksAgent)[keyof typeof NativeHooksAgent]
/** Whether Nessa reports provider compaction with invocation correlation. */
export const CompactionReportingSupport = {
  UnsupportedNotImplemented: "unsupported_not_implemented",
  SupportedWithInvocationCorrelation: "supported_with_invocation_correlation",
} as const
export type CompactionReportingSupport =
  (typeof CompactionReportingSupport)[keyof typeof CompactionReportingSupport]
/** Whether Nessa reports a provider model switch after validation. */
export const ModelSwitchReportingSupport = {
  UnsupportedNotImplemented: "unsupported_not_implemented",
  SupportedAfterValidatedSwitch: "supported_after_validated_switch",
} as const
export type ModelSwitchReportingSupport =
  (typeof ModelSwitchReportingSupport)[keyof typeof ModelSwitchReportingSupport]
/** Whether a review can be deferred for a later answer. unsupported means this provider cannot defer. unsupported_not_implemented means Nessa has not built deferral for a provider that might. */
export const PermissionDeferralSupport = {
  UnsupportedNotImplemented: "unsupported_not_implemented",
  Unsupported: "unsupported",
  SupportedWithNonterminalOutcome: "supported_with_nonterminal_outcome",
} as const
export type PermissionDeferralSupport =
  (typeof PermissionDeferralSupport)[keyof typeof PermissionDeferralSupport]
/** Whether the provider binding forwards one correlated elicitation round trip. */
export const ElicitationForwardingSupport = {
  Unknown: "unknown",
  Unsupported: "unsupported",
  SupportedWithCorrelatedRoundTrip: "supported_with_correlated_round_trip",
} as const
export type ElicitationForwardingSupport =
  (typeof ElicitationForwardingSupport)[keyof typeof ElicitationForwardingSupport]
/** Whether a configured Nessa policy can deny a tool held at a permission gate. */
export const PreToolPolicySupport = {
  Unknown: "unknown",
  UnsupportedNotImplemented: "unsupported_not_implemented",
  SupportedAtPermissionGate: "supported_at_permission_gate",
} as const
export type PreToolPolicySupport =
  (typeof PreToolPolicySupport)[keyof typeof PreToolPolicySupport]
/** Whether a Nessa policy can end its correlated current invocation. */
export const PolicyEndTurnSupport = {
  Unknown: "unknown",
  Unsupported: "unsupported",
  SupportedForCurrentInvocation: "supported_for_current_invocation",
} as const
export type PolicyEndTurnSupport =
  (typeof PolicyEndTurnSupport)[keyof typeof PolicyEndTurnSupport]
/** Whether a Nessa policy can close its correlated provider session. */
export const PolicyCloseAgentSessionSupport = {
  Unknown: "unknown",
  Unsupported: "unsupported",
  SupportedForSession: "supported_for_session",
} as const
export type PolicyCloseAgentSessionSupport =
  (typeof PolicyCloseAgentSessionSupport)[keyof typeof PolicyCloseAgentSessionSupport]
/** Whether the negotiated agent can ask and receive a correlated answer through Nessa. */
export const IncomingElicitationSupport = {
  Unknown: "unknown",
  Unsupported: "unsupported",
  SupportedWithCorrelatedRoundTrip: "supported_with_correlated_round_trip",
} as const
export type IncomingElicitationSupport =
  (typeof IncomingElicitationSupport)[keyof typeof IncomingElicitationSupport]
/** Scoped provider transport facts and effective Nessa policy integration support. */
export interface SessionAgentFeatures {
  /** Scoped delivery support for a rejecting option offered by a provider review. */
  permissionDenial: PermissionDenialSupport
  /** Verified suppression state for user-configured provider hooks. */
  nativeHookSuppression: NativeHookSuppressionSupport
  /** The hooks choice this session was started with. When on, hooks can approve, deny, or change a tool call and its result without Nessa asking, and can run commands when the agent starts. For Claude, on also applies the repo's .claude settings, including its allow rules and startup hooks. */
  nativeHooks: NativeHooksChoice
  /** Effective Nessa support for correlated compaction reporting. */
  compactionReporting: CompactionReportingSupport
  /** Effective Nessa support for validated model-switch reporting. */
  modelSwitchReporting: ModelSwitchReportingSupport
  /** Effective Nessa support for an explicit nonterminal permission defer outcome. */
  permissionDeferral: PermissionDeferralSupport
  /** Provider forwarding support for a correlated elicitation round trip. */
  elicitationForwarding: ElicitationForwardingSupport
  /** Effective Nessa support for enforcing configured policy before a held tool runs. */
  preToolPolicy: PreToolPolicySupport
  /** Effective Nessa support for ending a current invocation from policy. */
  policyEndTurn: PolicyEndTurnSupport
  /** Effective Nessa support for closing a provider session from policy. */
  policyCloseAgentSession: PolicyCloseAgentSessionSupport
  /** Effective Nessa support for receiving and resolving incoming elicitation. */
  incomingElicitation: IncomingElicitationSupport
}
/** Operations supported by this configured agent. */
export interface SessionCapabilities {
  /** Can queue input at invocation boundaries. */
  queue: boolean
  /** Can submit supported steering input. */
  steer: boolean
  /** Can restore the provider context. */
  resume: boolean
  /** Can review provider permission requests. */
  permissions: boolean
  /** The connected agent advertised image input. False until an agent has been opened, and whenever it advertised none. */
  imageInput: boolean
  /** Scoped transport and effective application support for agent features. */
  agentFeatures: SessionAgentFeatures
}
/** One uploaded image a message refers to. The bytes travel on the upload path, never in a socket message. */
export interface ImageAttachment {
  /** SHA-256 of the image bytes: `sha256:` and 64 lowercase hexadecimal digits. */
  digest: string
  /** Image encoding. */
  mediaType: "image/png" | "image/jpeg" | "image/gif" | "image/webp"
  /** Image length in bytes, at most 5 MiB. */
  size: number
}
/** One original stored file input. Placement is resolved where the agent executes; the original reference is retained for retries and restoration. */
export interface UploadedFileAttachment {
  /** SHA-256 of the bytes to be uploaded; the upload is refused unless the received bytes hash to it. */
  digest: string
  /** Declared lowercase media type without parameters. Storage accepts any; what a message may refer to is narrower. */
  mediaType: string
  /** Exact length in bytes, at most 64 MiB, which admits a camera RAW file; the upload is refused unless it is exactly this long. */
  size: number
  /** Original filename, at most 255 UTF-8 bytes. No separators or control characters; not a destination path. */
  name: string
}
/** One file a message points the agent at. The gateway, the agent and the panel run on one machine, so the path travels and the bytes never do; the agent opens the file itself, with the reader's approval, or does not open it at all. */
export interface LinkedFile {
  /** Absolute path on the machine the gateway runs on, at most 4096 UTF-8 bytes (`x-utf8MaxBytes`; the `maxLength` beside it counts code points and is only a coarse upper bound, since a path within the byte limit always has fewer code points than bytes). Every component below the root is a name: no control character (C0 or C1), none empty, and none `.` or `..`. A component that is empty or a dot does not survive being written as a URI, which would make the link name a different path; a control character makes a path nobody can be shown before they approve the read. Nothing here is a rule about markdown — the gateway hands the path to the agent inside a link and encodes both halves of it down to an allowlist, so a bracket or a backslash in a name is the encoder's business and not the caller's. */
  path: string
}
/** Ask to upload one file into a session. Repeating it for bytes the session already holds needs no upload. */
export interface AttachmentsBeginUploadParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** SHA-256 of the bytes to be uploaded; the upload is refused unless the received bytes hash to it. */
  digest: string
  /** Declared lowercase media type without parameters. Storage accepts any; what a message may refer to is narrower. */
  mediaType: string
  /** Exact length in bytes, at most 64 MiB, which admits a camera RAW file; the upload is refused unless it is exactly this long. */
  size: number
}
/** Read one range of a file a session holds (an artifact it shows, or an image uploaded into it) or of a version of an artifact, whichever chats show it. Name the file exactly as the session's view does. A surface reads the whole file range by range and checks its size and digest itself. */
export interface ArtifactsReadParams {
  /** The session that holds the file. Absent when artifactId is given. */
  sessionId?: string
  /** The artifact one of whose versions is this file, when no session is named. Exactly one of sessionId and artifactId is given; anything else is refused invalid_request. */
  artifactId?: ArtifactId
  /** SHA-256 of the held file, as the view names it. */
  digest: string
  /** Media type the file is held as, as the view names it. The same bytes held as another type are another file. */
  mediaType: string
  /** Exact length of the held file in bytes. */
  size: number
  /** First byte of the range; less than size. */
  offset: number
  /** Most bytes to answer with. The answer carries fewer only at the end of the file. */
  maxBytes: number
}
/** One artifact in a session: 128 random bits as 32 lowercase hexadecimal digits, minted by the first record of a published name and kept by every later version of it. Never reused: a name published again after its artifact was removed is another artifact. */
export type ArtifactId = string
/** One version of an artifact: 1 for the record that minted its id, then one more for each later record, at most 200 (version_limit_reached refuses another). */
export type ArtifactVersion = number
/** lease: published by the session's agent, or a command, under a lease. person: written by a person from a surface of theirs (artifacts.addVersion). plugin: written by an installed app for the person who set it up (artifacts.create or artifacts.addVersion on the app's own connection); the actor is that person and the app is named beside them. */
export const ArtifactSourceKind = {
  Lease: "lease",
  Person: "person",
  Plugin: "plugin",
} as const
export type ArtifactSourceKind =
  (typeof ArtifactSourceKind)[keyof typeof ArtifactSourceKind]
/** Where a version came from. */
export interface ArtifactSource {
  /** Which kind of source. */
  kind: ArtifactSourceKind
  /** The lease it was published under, present exactly when kind is lease. Which identities are valid is the SDK domain's rule (LeaseId); only its byte bound is repeated here. */
  lease?: string
  /** The installed app that saved it, by app id, present exactly when kind is plugin. */
  plugin?: string
}
/** person: someone acting from a surface of theirs. agent: the session's agent, acting under a turn's lease for the person that turn ran for. */
export const ArtifactActorKind = { Person: "person", Agent: "agent" } as const
export type ArtifactActorKind = (typeof ArtifactActorKind)[keyof typeof ArtifactActorKind]
/** Who wrote a version, a comment or a reply. */
export interface ArtifactActor {
  /** A person, or the agent for one. */
  kind: ArtifactActorKind
  /** The person, by principal id: who acted, or whom the agent acted for. */
  person: string
  /** The verified surface they acted from. */
  surface: string
  /** That person's display name, read from the reader's organization registry as this was read. Absent when the registry holds no name for them. */
  personName?: string
  /** The turn the agent acted in, when kind is agent and a turn was running. */
  turnId?: string
  /** The installed plugin that wrote it for that person, by plugin id. Only on a comment or a reply; a version names its plugin in source. */
  plugin?: string
}
/** Read the newest version of one artifact by its id, for an artifact the session's view no longer lists among its newest. */
export interface ArtifactsGetParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** The artifact. */
  artifactId: ArtifactId
}
/** The artifact's newest version. A removed artifact is refused artifact_not_found. */
export interface ArtifactsGetResult {
  /** Its newest version. */
  artifact: SessionArtifact
  /** The artifact's change number when this was read: the gateway counts every version, comment, name, place and link change, and the removal, of one artifact. A client applies an answer or event only when its change number is higher than the one it shows; a removal is final. */
  revision: number
}
/** What kind of file an artifact is, as the Library groups them, derived by the gateway from its media type (publish_file.rs artifact_kind) and never stored. document is Markdown, page is HTML and dashboard is a Nessa dashboard (application/vnd.nessa.dashboard+json, a .dashboard.json file), as the chat's artifact chip means them; a type the table does not name is other. */
export const ArtifactKind = {
  Document: "document",
  Page: "page",
  Dashboard: "dashboard",
  Text: "text",
  Word: "word",
  Spreadsheet: "spreadsheet",
  Slides: "slides",
  Pdf: "pdf",
  Image: "image",
  Video: "video",
  Audio: "audio",
  Code: "code",
  Data: "data",
  Archive: "archive",
  Other: "other",
} as const
export type ArtifactKind = (typeof ArtifactKind)[keyof typeof ArtifactKind]
/** How the caller reaches the chat an artifact is in: own, a chat the caller owns; group, a chat a team the caller is in owns; share, a chat someone shared with the caller or a team of theirs, or that is in a project shared so. */
export const ArtifactReach = { Own: "own", Group: "group", Share: "share" } as const
export type ArtifactReach = (typeof ArtifactReach)[keyof typeof ArtifactReach]
/** newest: the most recently published or changed artifacts first, by the listing's sequence. recent: the artifacts the caller opened or that were published most recently first, by the later of the caller's opened mark and the row's own time, the listing's sequence breaking ties. */
export const ArtifactLibrarySort = { Newest: "newest", Recent: "recent" } as const
export type ArtifactLibrarySort =
  (typeof ArtifactLibrarySort)[keyof typeof ArtifactLibrarySort]
/** Where the next page starts: the artifact store the walk began in, the sequence of the last row given and, for sort recent, its place in that order. A restore from a backup makes the store another one; a cursor from another store is refused with invalid_request, and the reader starts again from the first page. A cursor with at for sort newest, or without it for sort recent, is refused with invalid_request. */
export interface ArtifactLibraryCursor {
  /** The artifact store's identity. */
  incarnation: string
  /** The last row's sequence; the next page gives rows below it. */
  seq: number
  /** Sort recent only: the last row's place in the order, in milliseconds since the Unix epoch; the next page gives rows below it and seq. */
  atMs?: number
}
/** One page of the artifacts in every chat the caller may read, across chats and projects, in the order sort names. Each chat is admitted as the walk meets it, by the access policy's artifacts.read; nothing about a chat the caller may not read is counted or paged. A page can hold fewer than limit rows while next is present: page on next, never on the row count. */
export interface ArtifactsListParams {
  /** The order of the rows. */
  sort: ArtifactLibrarySort
  /** The previous page's next; absent for the first page. */
  after?: ArtifactLibraryCursor
  /** The most rows this page holds; 50 when absent. A page also stops before its rows pass 48 KiB. */
  limit?: number
  /** Only artifacts in this project, in a folder or not; default is outside any project. An artifact another person shared counts where its chat is. */
  projectId?: string
  /** Only artifacts directly in this folder. */
  folderId?: ArtifactFolderId
  /** Only artifacts of chats the caller reaches this way. */
  reach?: ArtifactReach
  /** Only artifacts of this kind. */
  kind?: ArtifactKind
  /** Only artifacts whose newest version the installed app with this id saved (source app). */
  plugin?: string
  /** Only artifacts whose name holds this text, case folded; at most 128 characters. */
  query?: string
}
/** One artifact as the Library lists it: its newest version. */
export interface ArtifactLibraryRow {
  /** A chat of the caller's that shows the artifact: the one it was made in while it still does. Absent when no chat they can read shows it, as after its chat was deleted. */
  sessionId?: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The file name its newest version was published under. */
  name: string
  /** The title its newest version's first heading gives it, as plain text. Absent when its title is its name: nobody wrote a heading, or someone gave it the name. */
  title?: string
  /** Its newest version's media type. */
  mediaType: string
  /** Its kind, from mediaType. */
  kind: ArtifactKind
  /** Its newest version's length in bytes. */
  size: number
  /** Its newest version. */
  version: ArtifactVersion
  /** SHA-256 of its newest version's bytes. */
  digest: string
  /** When its newest version was recorded, in milliseconds since the Unix epoch. */
  recordedAtMs: number
  /** Who recorded its newest version. */
  publisher: ArtifactActorKind
  /** The installed app that saved its newest version for the person, by app id (its source app); publisher is then person. Absent for any other source. */
  plugin?: string
  /** How the caller reaches its chat. */
  reach: ArtifactReach
  /** The project it is in, or, for one another person shared, the project its chat is in. Absent outside any project. */
  projectId?: string
  /** Where it is. Absent for one another person shared, which the caller can't move. */
  place?: ArtifactPlace
  /** The artifact's change number. An answer with a lower one is older. */
  revision: number
  /** Its chat's title. Absent when none is on record. */
  sessionTitle?: string
  /** When the caller last opened it, as artifacts.markOpened recorded it on the gateway's clock, in milliseconds since the Unix epoch. Absent when the caller has not opened it. */
  openedAtMs?: number
  /** Sort recent only: the row's place in the order, in milliseconds since the Unix epoch, the key the page is ordered by. A client that merges recent pages from several gateways merges by it. Absent for sort newest. */
  recentAtMs?: number
}
/** One page of the Library, in the order the params asked for. */
export interface ArtifactsListResult {
  /** This page's artifacts, in order, at most limit of them. */
  items: ArtifactLibraryRow[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ArtifactLibraryCursor
  /** False when the gateway could not decide whether the caller may read a chat this page met, so its artifacts are left out; true otherwise. Rows already given stay right either way. */
  whole: boolean
  /** The kinds of artifact that pass every filter of this ask but kind, in ArtifactKind order: what a kind filter can usefully offer. Only on a first page (no cursor), counted per chat over every chat the caller may read, and only when the gateway lists at most 65536 artifacts in all and has at most 4096 chats holding a listed artifact that matches the query and 65536 distinct owners, chats, media types and apps among them, readable or not, and the policy decided each of them; absent otherwise, and then nothing is known about which kinds exist. */
  kinds?: ArtifactKind[]
  /** The ids of the installed apps that saved an artifact passing every filter of this ask but app, in id order: what an app filter can usefully offer. Counted as kinds is and named when kinds is, unless more than 64 apps would be named; absent means nothing is known about which apps saved artifacts. */
  plugins?: string[]
}
/** Say that the caller opened one artifact, so the Library's recent order puts it first. Admitted by the access policy's artifacts.read for the caller. The gateway records the time on its own clock, only when the caller has no mark of it yet or the mark moves forward by at least the limit artifact.opened_mark_forward, and only while the artifact is listed. */
export interface ArtifactsMarkOpenedParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** The artifact opened. */
  artifactId: ArtifactId
}
/** Whether a mark was written. */
export interface ArtifactsMarkOpenedResult {
  /** True when the mark was written; false when it would not move the caller's mark forward by artifact.opened_mark_forward, or the artifact is not listed (yet, or any more). */
  marked: boolean
}
/** List the versions of one artifact, a page at a time. */
export interface ArtifactsListVersionsParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Start after this version: the last one of the page before. Absent, start at the first. */
  after?: ArtifactVersion
}
/** One page of the versions of the artifact, oldest first. */
export interface ArtifactsListVersionsResult {
  /** The artifact. */
  artifactId: ArtifactId
  /** This page's versions, oldest first; versions are dense (1, 2, 3...). Empty only when no version is later than after. */
  items: SessionArtifact[]
  /** Whether later versions remain: ask again with after set to the last version here. A page has the name and title of its own moment, so after a rename only the last page's are current. */
  more: boolean
  /** The artifact's change number when this was read: the gateway counts every version, comment, name, place and link change, and the removal, of one artifact. A client applies an answer or event only when its change number is higher than the one it shows; a removal is final. */
  revision: number
}
/** Bytes already sent through attachments.beginUpload and attachments.writeUpload, held for this request until it is decided and let go of when it is refused. */
export interface ArtifactUpload {
  /** SHA-256 of the uploaded bytes. */
  digest: string
  /** Exact length of the uploaded bytes. */
  size: number
}
/** Record a new version of a markdown or HTML artifact, by a person or by an installed app with artifacts.change for its person. ifVersion must be the newest version (revision_moved otherwise). replace is true only when the person chose to keep their own text over blocks someone else changed since their base; the gateway records such a version as an audited replacement listing the blocks it overrides. Bytes equal to the newest add no version. */
export interface ArtifactsAddVersionParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The version the person's text was built on. */
  ifVersion: ArtifactVersion
  /** The new version's bytes. */
  upload: ArtifactUpload
  /** Whether the person chose to override someone else's changes. */
  replace: boolean
}
/** The version a write made, or found already made for the same request. */
export interface ArtifactsAddVersionResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Its newest version after the write. */
  version: ArtifactVersion
  /** The artifact's change number when this was read: the gateway counts every version, comment, name, place and link change, and the removal, of one artifact. A client applies an answer or event only when its change number is higher than the one it shows; a removal is final. */
  revision: number
}
/** Save a small text file as a new artifact, from an installed app's own connection only: the gateway starts a chat in the named project for it, owned by the person who set the app up, and records the file there as version 1, written by the app for that person. Admitted by the app_call.right policy while the person leaves artifacts.change on. In a project that is not the app's own it needs artifacts.change.everywhere, and sessions.change.everywhere for the chat it starts (app_call.shape). A person's connection is refused not_allowed. */
export interface ArtifactsCreateParams {
  /** The project it is saved in: the app's own, as nessa/app-context names it, or another of the person's. */
  projectId: string
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The file name it is saved under, for people only. Which names are valid is the SDK's rule (ArtifactName: no `/` and no control character). */
  name: string
  /** What the content is. */
  mediaType: "text/markdown" | "text/plain"
  /** The file's text, at most 8 KiB of UTF-8, so the whole request fits one 64 KiB frame however its JSON is escaped. */
  content: string
}
/** The chat the app's file was saved in, and the artifact it is. */
export interface ArtifactsCreateResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The chat in the app's own project the file was saved in. */
  sessionId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Its version: 1. */
  version: ArtifactVersion
}
/** Where a comment points: a text-quote selector against the commented version's stored bytes, found again in newer versions, else shown as outdated. */
export interface ArtifactAnchor {
  /** The exact text commented on. */
  quote: string
  /** Up to 32 characters right before it. */
  prefix: string
  /** Up to 32 characters right after it. */
  suffix: string
}
/** One comment thread or reply: 128 random bits as 32 lowercase hexadecimal digits. */
export type ArtifactCommentId = string
/** One reply in a comment thread. */
export interface ArtifactCommentReply {
  /** The reply. */
  replyId: ArtifactCommentId
  /** Who wrote it. */
  author: ArtifactActor
  /** What it says. */
  text: string
  /** When it was written, in milliseconds since the Unix epoch. */
  createdAtMs: number
}
/** One comment thread on an artifact. */
export interface ArtifactComment {
  /** The thread. */
  commentId: ArtifactCommentId
  /** The artifact it is on. */
  artifactId: ArtifactId
  /** The version it was written on. */
  version: ArtifactVersion
  /** What it points at; absent for a comment on the whole artifact (always, on an HTML page). */
  anchor?: ArtifactAnchor
  /** True for a thread anchored on an older version when the newest version no longer holds its quote, or cannot take an anchor (not Markdown, or over 4 MiB). Never true for a thread on the newest version or one with no anchor. */
  outdated: boolean
  /** Who wrote it. */
  author: ArtifactActor
  /** What it says. */
  text: string
  /** When it was written, in milliseconds since the Unix epoch. */
  createdAtMs: number
  /** Its newest replies that fit the page, oldest first. A write's answer carries only the reply it wrote. */
  replies: ArtifactCommentReply[]
  /** How many replies the thread has. */
  replyCount: number
  /** Present when the thread has replies older than those carried: pass it to artifacts.listReplies as before. */
  earlier?: ArtifactCommentCursor
  /** Whether it was resolved. */
  resolved: boolean
}
/** A position in creation order. Threads and replies are only added until their artifact goes, so a cursor stays valid; a reader whose pages carry different change numbers starts again from the first page. */
export type ArtifactCommentCursor = string
/** List the comment threads on one artifact, a page at a time, each page filled up to 48 KiB. */
export interface ArtifactsListCommentsParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The previous page's next; absent for the first page. */
  after?: ArtifactCommentCursor
}
/** One page of the artifact's comment threads, oldest first. */
export interface ArtifactsListCommentsResult {
  /** The artifact. */
  artifactId: ArtifactId
  /** This page's threads, oldest first, at most 32. */
  items: ArtifactComment[]
  /** Present when later threads remain: pass it as cursor for the next page. */
  next?: ArtifactCommentCursor
  /** The artifact's change number when this was read: the gateway counts every version, comment, name, place and link change, and the removal, of one artifact. A client applies an answer or event only when its change number is higher than the one it shows; a removal is final. Later pages of one listing carry the same number and extend the view; pages whose numbers differ mean the threads changed between them, and the reader starts again from the first page. */
  revision: number
}
/** List a comment thread's replies older than a cursor, a page at a time, each page filled up to 48 KiB. */
export interface ArtifactsListRepliesParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The thread. */
  commentId: ArtifactCommentId
  /** The thread's or the previous page's earlier. */
  after: ArtifactCommentCursor
}
/** One page of a thread's replies, oldest first. */
export interface ArtifactsListRepliesResult {
  /** The artifact. */
  artifactId: ArtifactId
  /** The thread. */
  commentId: ArtifactCommentId
  /** The newest replies before the cursor that fit the page, oldest first. */
  items: ArtifactCommentReply[]
  /** Present when older replies remain: pass it as before for the next page. */
  next?: ArtifactCommentCursor
  /** The artifact's change number when this was read: the gateway counts every version, comment, name, place and link change, and the removal, of one artifact. A client applies an answer or event only when its change number is higher than the one it shows; a removal is final. A replies page at the number the view shows, or higher, adds its replies to the thread it names; a higher number also means the reader lists the threads again. */
  revision: number
}
/** Start a comment thread on one version of an artifact. At most 20 comment writes per author per 60 seconds (rate_limited) and 500 threads per artifact (quota). */
export interface ArtifactsAddCommentParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The version the comment is written on. */
  version: ArtifactVersion
  /** What it points at, against that version's stored bytes; absent for the whole artifact. */
  anchor?: ArtifactAnchor
  /** What it says. */
  text: string
}
/** Reply in a comment thread, at most 50 replies per thread (quota). */
export interface ArtifactsAddReplyParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The thread. */
  commentId: ArtifactCommentId
  /** What it says. */
  text: string
}
/** Resolve a comment thread, or open it again. */
export interface ArtifactsResolveCommentParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The thread. */
  commentId: ArtifactCommentId
  /** Resolved after the request. */
  resolved: boolean
}
/** The thread as the write left it. */
export interface ArtifactCommentResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The thread after the write. */
  comment: ArtifactComment
  /** The artifact's change number when this was read: the gateway counts every version, comment, name, place and link change, and the removal, of one artifact. A client applies an answer or event only when its change number is higher than the one it shows; a removal is final. A write's answer acknowledges the write, the retry of one included; it is not merged into a view. A reader whose shown number is lower lists the threads again. */
  revision: number
}
/** A message the person wrote in the chat an agent sent from, copied word for word by the gateway when the agent attached it to its own message. */
export interface SessionPersonWords {
  /** The turn the person wrote it in, in the sending agent's chat. */
  turnId: string
  /** The person's words. Shortened only where the turn says it is clipped. */
  text: string
}
/** An artifact a message asks the agent about (Ask agent): stored with the turn and given to the agent each time the turn's prompt is built, never copied into the message's text. */
export interface SessionArtifactReference {
  /** The artifact. */
  artifactId: ArtifactId
  /** The version the person was looking at. */
  version: ArtifactVersion
  /** The text selected in it, when the person asked about a passage. */
  quote?: string
  /** The comment thread asked about, when the person asked from one. */
  commentId?: ArtifactCommentId
}
/** One range of the held file. Nothing in it is verified: assemble the ranges, then check the whole against the file's size and digest before showing or keeping it. */
export interface ArtifactsReadResult {
  /** First byte of this range, as asked. */
  offset: number
  /** The range's bytes, standard base64 with padding: at most maxBytes, and fewer only when the file ends first. */
  data: string
}
/** Identity of one listing of a change: lowercase hex SHA-256 of root, the repository fields, truncated, and the sorted (path, oldPath, status, oldMode, newMode, oldBlob, newBlob) rows, plus (size, mtime) for files too large to hash. Two listings with the same version are the same answer apart from paging. Versions are hashes, so they say nothing about which listing is newer. */
export type ChangesVersion = string
/** Path of the file relative to the repository root, with / between folders, as git names it: no leading or trailing /, no empty, . or .. segment. A file whose path is over 1,024 bytes, is not UTF-8, or holds a backslash is not listed and makes the listing truncated. */
export type ChangesPath = string
/** How one file differs from the base. added: not in the base (an untracked file included). modified: contents, type or mode changed, or a path git deletes from the index that is still on disk. deleted: in the base and gone. renamed: a tracked file git paired with a base file at 50% similarity or more; an unstaged move of a file is a delete and an add. submodule: a gitlink on either side (added, deleted, changed or moved), or an untracked nested repository; it has no text. */
export const ChangedStatus = {
  Added: "added",
  Modified: "modified",
  Deleted: "deleted",
  Renamed: "renamed",
  Submodule: "submodule",
} as const
export type ChangedStatus = (typeof ChangedStatus)[keyof typeof ChangedStatus]
/** Why the gateway refused a changes method. invalid_request: a value the method cannot take, or one that does not fit the listing it names: a page offset at or past its last row, a changes.readFile row that is not in that listing, a side the row does not have, or an offset at or past the side's size. session_not_found: no session by that id for this caller. not_a_repository: the session's folder is not in a git repository on this machine (elsewhere, missing, or not a repository); changes.list says which as its state. changes_git_unavailable: git 2.44 or newer is not installed where the folder is. changes_git_failed: git exited with an error; the message beside the code is git's first line of stderr. revision_moved: the guide's version is not the current listing's; the message names the current version. guide_unknown_path: a path the guide names is not a file of that version. guide_incomplete: a listed file is in no part and no group, and smaller has no rest; the message names at most 20 of them. guide_parts_out_of_range: fewer than 1 or more than 6 core parts. guide_bad_range: a line range ends before it starts, is outside its file (the old side for a deleted file), or points into a side over 524,288 bytes, the changes.readFile limit, which the app cannot read as text. The checks run in this order: revision_moved, guide_unknown_path, guide_incomplete, guide_parts_out_of_range, guide_bad_range, guide_bad_sequence, guide_too_large. guide_bad_sequence: a sequence step names an actor the sequence does not declare. guide_too_large: the changes.getGuide answer that would carry the guide is over 61,440 bytes as JSON, so it could not be read back in one frame. */
export const ChangesErrorCode = {
  InvalidRequest: "invalid_request",
  SessionNotFound: "session_not_found",
  NotARepository: "not_a_repository",
  ChangesGitUnavailable: "changes_git_unavailable",
  ChangesGitFailed: "changes_git_failed",
  RevisionMoved: "revision_moved",
  GuideUnknownPath: "guide_unknown_path",
  GuideIncomplete: "guide_incomplete",
  GuidePartsOutOfRange: "guide_parts_out_of_range",
  GuideBadRange: "guide_bad_range",
  GuideBadSequence: "guide_bad_sequence",
  GuideTooLarge: "guide_too_large",
} as const
export type ChangesErrorCode = (typeof ChangesErrorCode)[keyof typeof ChangesErrorCode]
/** What to fix, beside the code of a refused changes method. */
export interface ChangesErrorDetails {
  /** What went wrong, in a sentence for a person or an agent. For changes_git_failed, git's first line of stderr. */
  message: string
}
/** Read the change in the repository that holds a session's folder: every file that differs between the merge base and the working tree, one page at a time. Without page, git lists the change afresh, the gateway keeps that listing, and its first page is answered. With page, the next rows are answered from the kept listing with that version and the session's current root, or moved when the gateway keeps no such listing. Owner only. */
export interface ChangesListParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Absent for a fresh listing. Later pages name the version and the next offset the previous page answered. */
  page?: ChangesReadPage
}
/** Where a later page of one listing starts. */
export interface ChangesReadPage {
  /** The listing's version, as its first page answered it. */
  version: ChangesVersion
  /** Index of the first row to answer: the next the previous page answered. */
  offset: number
}
/** The repository the change is in, and what it is compared with. */
export interface ChangesRepository {
  /** The repository folder's name. */
  name: string
  /** The checked-out branch, or null when HEAD is detached. */
  branch: string | null
  /** The ref the base was found from (refs/remotes/origin/HEAD, origin/main, origin/master, main or master, the first that exists), or null when none exists or HEAD is unborn. */
  baseRef: string | null
  /** The merge base of HEAD and baseRef, or null when the change is compared with the empty tree. */
  baseCommit: string | null
}
/** One file of the change. A path appears at most once in a listing: when git deletes a path from the index and the same path is untracked on disk, the two are one modified row, its old side from the base and its new side from disk. */
export interface ChangedFile {
  /** Where the file is now, or was for a deleted file. */
  path: ChangesPath
  /** Where a renamed file, or a moved submodule, was; null for every other file. */
  oldPath: string | null
  /** How the file differs from the base. */
  status: ChangedStatus
  /** Lines added. 0 for binary, submodule and too-large files. */
  additions: number
  /** Lines removed. 0 for binary, submodule and too-large files. */
  deletions: number
  /** git's binary guess for the file (a NUL byte in either side, as git diff --numstat reports it; for an untracked file, the same guess over its bytes). A file not marked binary can still be answered binary by changes.readFile when a side is not UTF-8. */
  binary: boolean
  /** Git blob id of the working-tree bytes (of the link text for a symlink; the nested HEAD commit for a submodule). Null for a deleted file, a deleted submodule, a nested repository with no commit yet, and an untracked working-tree side over 1 MiB, which carries largeStamp instead. */
  newBlob: string | null
  /** Git blob id in the base (the gitlink's commit for a submodule). Null for an added file, and for a submodule that is not in the base. */
  oldBlob: string | null
  /** For a file over 1 MiB whose working-tree side is untracked, which is not hashed (an added file, or a modified row a path deleted from the index but still on disk became): its size in bytes and modification time in nanoseconds since the epoch, as size:mtime. Null for every other file. It stands in for newBlob wherever the file's contents must be identified (the version, reviewed marks). */
  largeStamp: string | null
}
/** Sums over every listed file of the listing, not only this page. */
export interface ChangesTotals {
  /** Files listed. */
  files: number
  /** Lines added. */
  additions: number
  /** Lines removed. */
  deletions: number
}
/** One page of the change as it stands. ready: the folder is in a git repository and the rest is present. moved: the gateway no longer keeps a listing with the version asked for; read again without page. notRepository: the folder is not in one. elsewhere: the session's folder is on another machine. folderMissing: the folder no longer exists. Only ready carries anything else. The gateway ends a page before its JSON would pass 61,440 bytes, and every page holds at least one row unless the listing is empty. */
export interface ChangesListResult {
  /** Whether there is a change to show. */
  state: "ready" | "moved" | "notRepository" | "elsewhere" | "folderMissing"
  /** This listing's version. Present exactly when ready. */
  version?: ChangesVersion
  /** Absolute path of the repository's top folder (git rev-parse --show-toplevel). Every path is relative to it, and guides and reviewed marks are kept by it. Present exactly when ready. */
  root?: string
  /** The repository and its base. Present exactly when ready. */
  repository?: ChangesRepository
  /** This page's rows, in path order: at most 256, and a whole listing holds at most 2,000 files, of them at most 500 untracked. Present exactly when ready. */
  items?: ChangedFile[]
  /** Index in the listing of this page's first row. Present exactly when ready. */
  offset?: number
  /** Index of the first row of the next page; absent when this page ends the listing, or when the state is not ready. */
  next?: number
  /** Sums over files. Present exactly when ready. */
  totals?: ChangesTotals
  /** Not every changed file is listed: more than 2,000 changed, more than 500 untracked, or a path is over 1,024 bytes, not UTF-8, or holds a backslash. Present exactly when ready. */
  truncated?: boolean
}
/** Read one range of one side of a file of a kept listing, to show its diff. version, path, oldBlob and newBlob name a row of that listing, which must be for the session's current root, and the gateway answers from the row it keeps, not from what the request says. A reader asks the ranges in order from offset 0 and joins them; every range is checked against the row, so the joined bytes are one side's bytes. */
export interface ChangesReadFileParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The listing the file is shown in. */
  version: ChangesVersion
  /** The file, as the listing names it. */
  path: ChangesPath
  /** old: the base side, read by oldBlob. new: the working tree, read from path and checked against newBlob. */
  side: "old" | "new"
  /** The listing's oldBlob for the file. */
  oldBlob: string | null
  /** The listing's newBlob for the file. */
  newBlob: string | null
  /** First byte of the range; 0 for the first range, and less than the side's size after it. */
  offset: number
  /** Most bytes to answer with. The answer carries fewer only at the end of the side. */
  maxBytes: number
}
/** One range of one side of a file. The new side's identity is checked first: if the file on disk no longer hashes to the row's newBlob (or no longer has its size:mtime stamp), the answer is changed and nothing else is said about it. Only a side that matches is answered ready, binary or tooLarge. ready: the side is UTF-8 text and the range is here. binary: the side is not UTF-8 text, or the row is a submodule, which is answered from the kept row with no identity check. tooLarge: the side is over limit bytes. changed: read the listing again. missing: the old side's blob is no longer in the repository; the view says so and does not ask again for this version. moved: the gateway no longer keeps the listing; read it again. */
export interface ChangesReadFileResult {
  /** Whether the range is here. */
  state: "ready" | "binary" | "tooLarge" | "changed" | "missing" | "moved"
  /** Bytes in the whole side. Present exactly when ready. */
  size?: number
  /** First byte of this range, as asked. Present exactly when ready. */
  offset?: number
  /** The range's bytes, standard base64 with padding: at most maxBytes, fewer only when the side ends first, and empty for an empty side. Present exactly when ready. */
  data?: string
  /** The most bytes one side may have. Present exactly when tooLarge. */
  limit?: 524288
}
/** A range of lines, 1-based and inclusive. */
export interface FileLines {
  /** First line. */
  start: number
  /** Last line, not before start; a range that ends before it starts is refused as guide_bad_range. */
  end: number
}
/** A file of the change, and optionally the lines a reader should look at. */
export interface FileRef {
  /** A file of the guide's version. */
  path: ChangesPath
  /** Lines in the new side (the old side for a deleted file). Absent: the whole file. */
  lines?: FileLines
}
/** One participant of a sequence diagram. */
export interface SequenceActor {
  /** Name steps use for it. */
  id: string
  /** What the diagram shows. */
  label: string
  /** The change adds or removes this participant. Absent: it is in both. */
  mark?: "new" | "removed"
}
/** One message of a sequence diagram. */
export interface SequenceStep {
  /** The sender's id. */
  from: string
  /** The receiver's id. */
  to: string
  /** What is sent. */
  label: string
  /** Drawn as a reply. Absent: false. */
  reply?: boolean
}
/** A sequence diagram: participants in order, then steps in order. */
export interface Sequence {
  /** Participants, left to right. */
  actors: SequenceActor[]
  /** Messages, top to bottom. Each names declared actors. */
  steps: SequenceStep[]
}
/** How the change moves the flow: before and after diagrams, or a sentence saying the flow did not change. Either before and after are both present, or unchanged is. */
export interface ChangeFlow {
  /** The flow before the change. */
  before?: Sequence
  /** The flow after the change. */
  after?: Sequence
  /** Why there is no flow to compare. */
  unchanged?: string
}
/** What the change is, for the Overview. */
export interface ChangeOverview {
  /** The change in one line. */
  title: string
  /** Plain-text summary. */
  summary: string
  /** The points a reviewer should know. */
  points: string[]
  /** The flow before and after. */
  flow: ChangeFlow
}
/** One step of the story: what it does, and the files that do it. */
export interface GuidePart {
  /** The part in one line. */
  title: string
  /** Plain-text explanation. */
  body: string
  /** The files of this part, in reading order. */
  files: FileRef[]
}
/** Smaller changes under one label. */
export interface ChangeSmallerGroup {
  /** What these files have in common. */
  label: string
  /** The files. */
  files: FileRef[]
}
/** Every listed file no part or group names, so a guide for a change of hundreds of files still reads back in one frame. */
export interface ChangeSmallerRest {
  /** What to call the rest, for example Other files. */
  label: string
}
/** Files outside the core parts, shown last as Smaller changes. */
export interface ChangeSmaller {
  /** Plain-text summary. */
  summary: string
  /** Groups, in order. At least one unless rest is present. */
  groups: ChangeSmallerGroup[]
  /** Optional catch-all: when present, every listed file that no part or group names belongs here, and the guide is complete without naming them. The app lists those files under its label in path order, after the named groups. */
  rest?: ChangeSmallerRest
}
/** The agent's explanation of a change, written for one version. Every listed file is in at least one part or group, or covered by smaller.rest. The gateway refuses a guide whose changes.getGuide answer would pass 61,440 bytes of JSON (guide_too_large), so it is always read back in one frame. */
export interface ChangeGuide {
  /** What the change is. */
  overview: ChangeOverview
  /** The core parts, in reading order. The gateway's check (guide_parts_out_of_range) owns the 1 to 6 rule; 64 only bounds the payload. */
  parts: GuidePart[]
  /** Smaller changes. Absent: none. */
  smaller?: ChangeSmaller
}
/** Read the guide stored for the repository that holds a session's folder. */
export interface ChangesGetGuideParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** The repository that holds the session's folder now, and the latest guide written for it with the version it was written for. root is absent when the folder is not in a git repository on this machine; guide and version are both present or both absent, and only with root. Whether the guide is current is the reader's comparison with the listing it shows, for the same root. */
export interface ChangesGetGuideResult {
  /** Absolute path of the repository's top folder, as changes.list names it. A reader applies the guide only to the listing of this root. */
  root?: string
  /** The guide. */
  guide?: ChangeGuide
  /** The listing it was written for. */
  version?: ChangesVersion
}
/** Store a guide for the repository that holds a session's folder. It replaces the one stored before. */
export interface ChangesSetGuideParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The listing it was written for; must be the current one. */
  ifVersion: ChangesVersion
  /** The guide. */
  guide: ChangeGuide
}
/** The guide is stored. */
export interface ChangesSetGuideResult {
  /** The repository the guide is stored for. */
  root: string
  /** The version it was stored for. */
  version: ChangesVersion
}
/** Either the session already holds this upload, with the reference a message uses for it, or a single-use ticket to upload it. A successful `PUT /attachments` answers with the same reference shape. */
export interface AttachmentsBeginUploadResult {
  /** The action this answers. */
  requestId: string
  /** `stored` needs nothing further; `upload_required` carries a ticket. */
  state: "stored" | "upload_required"
  /** Secret single-use upload ticket, sent as the `x-nessa-upload-ticket` header of one `PUT /attachments`. Null when stored. Do not log it. */
  ticket: string | null
  /** Unix milliseconds after which the ticket is refused. Null when stored. */
  expiresAtMs: number | null
  /** When stored: digest of what the session holds, which is what a message refers to. The gateway may have converted or compressed the upload, so this can differ from the uploaded digest. Null when an upload is required. */
  digest: string | null
  /** When stored: media type of what the session holds. Null when an upload is required. */
  mediaType: string | null
  /** When stored: length in bytes of what the session holds. Null when an upload is required. */
  size: number | null
}
/** Send one piece of an upload over the connection itself, for a surface that cannot reach `PUT /attachments`, such as a phone over its native link. Pieces go in order, one at a time, each starting where the last ended: the piece at offset 0 starts the upload, and the one marked `last` ends it and answers with what the session now keeps. As with `PUT /attachments`, the ticket is the whole authority and the first piece spends it. An upload whose pieces stop for longer than the upload deadline is refused. A refused piece ends its upload: begin again for a new ticket. */
export interface AttachmentsWriteUploadParams {
  /** The secret single-use ticket `attachments.beginUpload` answered with. Do not log it. */
  ticket: string
  /** First byte of this piece: 0 for the first, then the bytes of every piece before it. */
  offset: number
  /** This piece's bytes, standard base64 with padding: at most 32768 bytes. Only a last piece may be empty. */
  data: string
  /** Whether this piece ends the upload. Its answer carries the stored file. */
  last: boolean
}
/** How much of the upload the gateway has taken, and after the last piece the file the session now keeps, which is what `sessions.send` refers to. As with `PUT /attachments`, for an image that is the normalized image, so its digest, type and size can differ from what was sent. */
export interface AttachmentsWriteUploadResult {
  /** Bytes taken so far: where the next piece starts. */
  received: number
  /** After the last piece: digest of what the session holds. Null before it. */
  digest: string | null
  /** After the last piece: media type of what the session holds. Null before it. */
  mediaType: string | null
  /** After the last piece: length in bytes of what the session holds. Null before it. */
  size: number | null
}
/** A provider usage limit on a failed turn. resetsAtMs is present only for a timed reset whose instant parsed. autoResuming is present only when this gateway has accepted a one-shot continuation for the turn. */
export interface SessionUsageLimit {
  /** The harness that reported the limit. Agents that report no usage limits are not values. */
  provider: "claude" | "codex" | "antigravity"
  /** How the limit can end. timed_reset carries resetsAtMs. user_action needs the person and never carries a reset. unknown is a usage limit with no trustworthy reset. */
  recovery: "timed_reset" | "user_action" | "unknown"
  /** Absolute Unix milliseconds when a timed reset ends, kept only inside 2024-01-01 through 2100-01-01 UTC. */
  resetsAtMs?: number
  /** True only when a continuation for this turn is scheduled or being delivered and the gateway preference is on. */
  autoResuming?: boolean
  /** The plan of the account that hit the limit, as the agent reported it (AGENT-021). */
  planName?: string
  /** Where the person can upgrade that plan: an https URL with a host, printable ASCII only. This pattern is the one rule; the SDK's AccountPlan::upgrade_url_kept matches it (cases in protocol/product/samples/upgrade-urls.json). Present only with planName. */
  upgradeUrl?: string
}
/** One bounded session turn; omitted older text is indicated by the enclosing truncated flag. */
export interface SessionMessage {
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** Where this turn sits in the session's history: how many turns came before it. A client lays out turns it has not read yet by it. */
  turn: number
  /** User input text, whole; empty for a message of images alone. Its only bound is the frame's. */
  userText: string
  /** Sent again for the person after a restart or a failure cut its first try short. userText is still the person's own words, never the notice the agent was given. Absent for a first try. */
  retried?: boolean
  /** The turnId of the turn this one carries on, for a turn the gateway sent again. A person's view folds the chain into one message. Absent for a first try. */
  resumedFrom?: string
  /** How many tries came before this one in its chain, read from its own identity, for a turn the gateway sent again (with resumedFrom). A view that lists only part of a chain still counts its tries. Absent for a first try. */
  resumeAttempt?: number
  /** True when this turn ended and the gateway's retry loop will send it again by itself: its history still owes the work, its chain has a try left, and the loop has not left it to the next opening. Absent otherwise. */
  retryOwed?: boolean
  /** True when the host stopped this turn before the agent was given its words, no earlier try of its chain gave them either, and a newer message or a usage limit left it behind, so nothing will send it. Never with retryOwed, or when it was stopped or declined while it was still owed. Absent otherwise. */
  notSent?: boolean
  /** When the gateway's next failure retry for this session is due, in Unix milliseconds, on the message whose retry is owed. Absent when no retry is scheduled, as after a restart until the gateway reopens the session. */
  retryAtMs?: number
  /** Images the user sent with this turn, in attachment order. */
  attachments: ImageAttachment[]
  /** Original stored file inputs, in order; at most 64 MiB together. Omitted means none. */
  uploads?: UploadedFileAttachment[]
  /** Files the user pointed this turn at, in attachment order. No bytes were ever carried for them. */
  files: LinkedFile[]
  /** The artifact the person asked the agent about with this turn (Ask agent), as sent. Absent when it named none. */
  artifact?: SessionArtifactReference
  /** What the person wrote in the sending agent's chat, attached to this message by the agent that wrote it. Absent when it attached nothing. */
  personWords?: SessionPersonWords[]
  /** The app that wrote this turn on the person's behalf; absent when the person wrote it. */
  mcpApp?: SessionMessageMcpApp
  /** The verified source turn whose agent wrote this input; absent for a person or app. */
  agent?: SessionAgentSource
  /** The installed plugin that wrote this input, by its app id. Absent when none did. */
  plugin?: string
  /** Current invocation state. */
  status: SessionMessageStatus
  /** Bounded diagnostic for this invocation. */
  error?: string
  /** The provider adapter explicitly requires authentication for this failed turn. Generic provider codes and diagnostic text do not establish this fact. */
  authenticationRequired?: boolean
  /** This failed turn also failed independent required work, beside an authentication refusal or a usage limit. The person-facing diagnostic stays in error. Absent for a pure refusal or a pure usage limit. */
  requiredWorkFailed?: boolean
  /** A provider usage limit on this failed turn. Absent when the turn did not end in one. autoResuming is present only after a continuation has been scheduled. */
  usageLimit?: SessionUsageLimit
  /** A cost-limit refusal on this failed turn. Absent otherwise. Sibling of usageLimit. */
  budgetExhausted?: SessionBudgetExhausted
  /** The turn record's facts. Present on the messages of a turn in a group-owned session. */
  turnFacts?: SessionTurnFacts
  /** Execution that consumed this injected steering input; its shared reply answers this input. */
  steeringTarget?: string
  /** Provider observations in execution order; offsets address the retained SDK event sequence. */
  parts: SessionPart[]
  /** Target event count when steering was admitted locally; does not imply provider consumption timing. */
  steeringOffset?: number
  /** Where the first listed part starts in the whole turn, when the view begins partway through it. The person's message and the parts before it are read with sessions.getEarlier. Absent when the turn is listed from its start. */
  startsAt?: SessionPartPosition
  /** This turn's last accepted plan: the plan as its agent left it, whatever came after, with running saying whether this turn still runs. Listed with the turn's end, so a turn whose start is on an earlier page carries it on the piece listed here, never on the earlier piece. Absent when the turn never set one or its last call cleared it. */
  plan?: SessionAgentPlan
}
/** A waiting input that may be removed before dispatch. */
export interface SessionPending {
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** Waiting user input; empty for a message of images alone. */
  text: string
  /** Images waiting with this input, in attachment order. */
  attachments: ImageAttachment[]
  /** Original stored file inputs, in order; at most 64 MiB together. Omitted means none. */
  uploads?: UploadedFileAttachment[]
  /** Files the waiting input points at, in attachment order. */
  files: LinkedFile[]
  /** The app that wrote this waiting input on the person's behalf; absent when the person wrote it. */
  mcpApp?: SessionMessageMcpApp
  /** The verified source turn whose agent wrote this waiting input. */
  agent?: SessionAgentSource
  /** The installed plugin that wrote this input, by its app id. Absent when none did. */
  plugin?: string
  /** Queue or steering admission. */
  mode: SessionPendingMode
}
/** The source session and turn whose agent wrote a message or note. Origin does not grant owner authority. */
export interface SessionAgentSource {
  /** Canonical ID of the session in which the sending agent ran. */
  sessionId: string
  /** ID of the source turn or the child turn a report concerns. */
  turnId: string
}
/** The MCP App that wrote a turn on the person's behalf (mcpApps.sendMessage): the tool call whose UI it is, and the MCP server and tool that call was to. */
export interface SessionMessageMcpApp {
  /** The execution the app's tool call belongs to. */
  turnId: string
  /** The app's tool call. */
  toolId: string
  /** The app's MCP server. */
  server: string
  /** The tool whose UI the app is. */
  tool: string
}
/** An exact option offered by the provider. */
export interface SessionPermissionOption {
  /** Opaque offered option identifier. */
  id: string
  /** Provider label for this option. */
  label: string
  /** What choosing this option decides for the reviewed request, as the gateway's domain classified the provider's offer: allow it, or deny it. A surface picks an option by this, never by its label or identifier. */
  effect: SessionPermissionOptionEffect
  /** Whether choosing it is remembered past the reviewed request: Nessa's rule for the project, trust in the app that asks, or the agent's own "don't ask again". A surface offers it as an always choice by this, never by its identifier. */
  remembers: boolean
}
/** Whether a permission option allows or denies the reviewed request. Only options that decide that one request are offered: the gateway offers no review with a choice that reaches further. */
export const SessionPermissionOptionEffect = { Allow: "allow", Deny: "deny" } as const
export type SessionPermissionOptionEffect =
  (typeof SessionPermissionOptionEffect)[keyof typeof SessionPermissionOptionEffect]
/** What happens if nobody answers this review, and when. Absent on a review that waits for a person. */
export interface SessionPermissionDeadline {
  /** How many milliseconds the review waits before this outcome is taken, measured when the review was armed. */
  waitMs: number
  /** Unix milliseconds on the gateway's clock when the deadline decides. A reloaded client counts down from this rather than starting waitMs again, measured from the view's serverNowMs rather than its own clock. */
  dueAtMs: number
  /** The outcome taken when the wait ends with no answer. */
  effect: SessionPermissionOptionEffect
  /** Past-tense reason recorded if the deadline wins: not blank, and free of control characters. A pending review does not show this sentence; it builds a line from the outcome and the wait. */
  reason: string
  /** True when the only refusal this agent offered stops the turn; never true for an allow. The pending line and the notice say that, rather than that the turn continues without the tool. */
  stopsTurn: boolean
}
/** What an agent asks to publish, as the gateway checked it. Allowing it publishes exactly this and nothing else. */
export interface SessionPublishAsk {
  /** The artifact. */
  artifactId: ArtifactId
  /** The version it publishes. */
  version: ArtifactVersion
  /** The artifact's name. */
  title: string
  /** What the page is. */
  kind: PageKind
  /** Who can open it. For an update, what the page already is. */
  access: PageAccess
  /** The first part of its address. Present for a first public publish. */
  name?: string
  /** Whether people use it together, live. */
  together: boolean
  /** The page it updates. Absent for a first publish. */
  pageId?: CloudPageId
  /** Where it opens. For a first public publish, where it is expected to: the answer names the real one. Absent for a first private publish. */
  url?: string
  /** Whether the page is taken down now, so that allowing it puts the page online again. */
  takenDown: boolean
  /** What the agent says changed. It is kept with the release and shown in the page's releases here. */
  note?: string
}
/** A pending review with all it shows, as reviews.read reads it for one entry of a view. */
export interface SessionPermission {
  /** The key the view lists it under. An answer names it, so a review whose identities are reused is never answered by mistake. */
  reviewId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** Permission identity within the execution. */
  permissionId: string
  /** Tool being reviewed. */
  toolId: string
  /** Provider tool title. */
  title: string
  /** Complete offered choices; never silently shortened. */
  options: SessionPermissionOption[]
  /** Exact reviewed tool name. */
  toolName: string
  /** Who asked for this review: the agent or an MCP App. */
  origin: SessionPermissionOrigin
  /** What the review asks the person to allow. */
  ask: SessionPermissionAsk
  /** The reviewed input, exactly as the agent or the app gave it. */
  argumentsJson: string
  /** Present when the review answers itself if nobody does. Absent for a review that waits for a person, including an app review. */
  deadline?: SessionPermissionDeadline
  /** Present for a review of one of Nessa's browser tools: what it would read, open or do, as the gateway checks it. A surface words the card from this, never from argumentsJson. */
  browser?: SessionBrowserAsk
  /** Present for an agent's request to publish a page: exactly what allowing it publishes. A surface words the card from this, never from argumentsJson. */
  publish?: SessionPublishAsk
}
/** One review waiting on a person, as a view lists it: its key, who asked, and the start of the tool's name. A view never leaves one out for its size. Read what it shows with reviews.read, and offer no answer until that has loaded. */
export interface SessionReviewEntry {
  /** The review's own key: new for every review opened, so a review whose identities are reused is a new entry. */
  reviewId: string
  /** Who asked: the agent, or an MCP App. */
  origin: "harness" | "mcpApp"
  /** The start of the reviewed tool's name, to say what the review is while the rest is read. */
  toolName: string
}
/** One question waiting on a person, as a view lists it: its key and the start of the agent's message. A view never leaves one out for its size. Read all it asks with questions.read, and offer no answer until that has loaded. */
export interface SessionQuestionEntry {
  /** The question's own key: new for every question asked, so a question whose identities are reused is a new entry. */
  questionSetId: string
  /** The start of the agent's message, to say what the question is while the rest is read. */
  message: string
}
/** Bounded presentation of an observed tool call. */
export interface SessionTool {
  /** Gateway-owned background task bound to this original native call. Its running status remains authoritative after the provider turn ends. */
  backgroundTaskId?: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** Tool call identity within the execution. */
  toolId: string
  /** Provider tool title. */
  title: string
  /** What the call does, as the provider categorised it. Empty until the provider has said, which is why a panel counts kinds it knows rather than assuming the rest are reads. */
  kind:
    | ""
    | "read"
    | "edit"
    | "search"
    | "fetch"
    | "execute"
    | "think"
    | "delete"
    | "move"
    | "switch_mode"
    | "other"
  /** Current provider tool status. */
  status: string
  /** Bounded provider-observed tool output and file changes; omitted content is marked. */
  details: string
  /** The call's input, one JSON object encoded: the arguments the agent reported with the call, or those its permission request asked with, whichever came last and fit. Empty when none was reported or none fit — never cut. */
  input: string
  /** The MCP server and tool the call went to, as the agent's harness named them (Claude's harness replaces characters outside [A-Za-z0-9_-] in a tool name with _); absent for a harness's own tools and where the harness does not say which server. */
  mcp?: SessionMcpTool
  /** The call's structured result (MCP structuredContent) as JSON text, when the harness passed it on and it fits; absent otherwise. The result's text stays in details either way. */
  structuredContent?: string
  /** The hooks choice of the process start this tool call ran under, saved with the call so it survives a gateway restart. Absent when that start recorded none: a harness without the choice, or a call saved before it was recorded. Recorded input and output are what the model proposed or the tool returned, and a hook may have changed or approved them when this is on. */
  nativeHooks?: NativeHooksChoice
  /** When the gateway first heard of the call, in Unix milliseconds, saved with the call so it survives a restart. Absent for a call saved before the time was recorded. */
  startedAtMs?: number
  /** When the gateway heard the call completed or failed, in Unix milliseconds. Absent while the call runs, for a call that never settled, and for a call saved before the time was recorded. */
  endedAtMs?: number
  /** The files the call changed, as the agent reported them and in its order, at most 16. The same changes are written into details as text; these are for a reader that draws them, and the first a view gives up for room, before any turn. Absent when the call reported none. */
  changes?: SessionToolChange[]
  /** The call changed files changes does not list: more than 16, one whose path is past its bound, or the list was given up for room. A reader totalling changes knows the total is not the call's. Absent when changes lists every file the call reported. */
  changesCut?: boolean
  /** Subagent tool calls attributed to this parent tool step, in the order they were observed, at most 32. Absent when none were observed. */
  steps?: SessionToolStep[]
  /** This parent tool step had more subagent tool calls than steps lists, or the list was given up for room. Absent when steps lists every subagent tool call observed. */
  stepsCut?: boolean
}
/** One subagent tool call attributed to a parent tool step. */
export interface SessionToolStep {
  /** Subagent tool call identity. */
  toolId: string
  /** Provider tool title. */
  title: string
  /** What the subagent call does, as the provider categorised it. */
  kind:
    | ""
    | "read"
    | "edit"
    | "search"
    | "fetch"
    | "execute"
    | "think"
    | "delete"
    | "move"
    | "switch_mode"
    | "other"
  /** Current subagent tool status. */
  status: string
  /** When the gateway first heard of the subagent call, in Unix milliseconds. */
  startedAtMs?: number
  /** When the gateway heard the subagent call completed or failed, in Unix milliseconds. */
  endedAtMs?: number
}
/** One file a tool call changed: its path, and its text before and after. */
export interface SessionToolChange {
  /** The file's path as the agent named it, unresolved. A change to a file whose path is longer than 4096 bytes is not listed, and changesCut says so. */
  path: string
  /** The text before the change, cut past 7000 bytes. Absent when the agent did not say — a file it created reads that way — which differs from an empty file. */
  before?: string
  /** The text after the change, which may be empty, cut past 7000 bytes. */
  after: string
  /** A side was longer than 7000 bytes and is cut, so the two sides do not say the whole change. */
  cut: boolean
}
/** An MCP tool's identity: the server by the name it was configured under, and the tool on it; the UI the tool declared, when known; and the arguments the gateway's connection saw for the call, when it could match them. */
export interface SessionMcpTool {
  /** The MCP server's configured name. Which names are valid is the SDK domain's rule (McpTool); only its byte bound is repeated here, generated for both sides. */
  server: string
  /** The tool's name on that server, under the same rule. */
  tool: string
  /** The ui:// resource of the tool's MCP App, as the gateway's own connection to the server last listed the tool (no harness passes it through ACP); absent when the tool declared none or it is not known. Which URIs are valid is the SDK domain's rule (UiResourceUri); only its byte bound is repeated here. */
  resourceUri?: string
  /** The call's arguments, one JSON object encoded, as the gateway's MCP connection saw them. The same bound as a review and an app's own call (maxMcpArgumentsBytes). Absent when the call did not go through that connection, the harness named no call id it could match, or the arguments did not fit — never cut. */
  argumentsJson?: string
}
/** Which of a view's lent tools an agent may use: all, only those whose call needs a right that reads, or none. */
export const CompanionLends = {
  Everything: "everything",
  Reading: "reading",
  Nothing: "nothing",
} as const
export type CompanionLends = (typeof CompanionLends)[keyof typeof CompanionLends]
/** One view that stands beside a session now. The window shows a button for it and opens it large, with the session at its side. */
export interface SessionCompanion {
  /** The plugin whose view it is. Absent for a view of Nessa's own. */
  pluginId?: string
  /** Which of its views. */
  view: string
  /** What the page shows, in the plugin's own words. The page is told it in nessa/app-context. */
  at?: string
  /** What it is called, such as a phone's name. */
  title: string
  /** How it is doing now, in a few words. Absent when there is nothing to say. */
  status?: string
  /** How much of what the view lends the session's agent may use. */
  lends: CompanionLends
}
/** One opening of a session's cloud machine: each step it took, while it runs and once it ended. */
export interface SessionSetup {
  /** running: a step is under way. ready: the agent started. failed: the machine or the agent did not start; the send or turn that waited says why. */
  state: "running" | "ready" | "failed"
  /** The message whose send this opening served, when a send started it. Absent for an opening nothing sent. */
  turnId?: string
  /** The steps in the order they began. Only the last can still be under way. */
  steps: SessionSetupStep[]
}
/** One step of getting a cloud machine ready. */
export interface SessionSetupStep {
  /** creating: a new machine is being made. waking: a resting machine is being started. installing: this build of Nessa is being put on it. connecting: the gateway is reaching it. starting: the agent is being started there. */
  step: "creating" | "waking" | "installing" | "connecting" | "starting"
  /** Unix milliseconds on the gateway's clock when the step began; measure against the view's serverNowMs. */
  startedAtMs: number
  /** Unix milliseconds on the gateway's clock when the step ended. Absent while it runs. */
  endedAtMs?: number
}
/** Bounded full replacement of the current live session view. Polling never implies cancellation or durable streaming storage. */
export interface SessionView {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Opaque revision; compare for equality, never numeric ordering. */
  revision: string
  /** The gateway's Unix milliseconds when it made this view. A client measures each deadline's dueAtMs against this, not against its own clock, so a clock on another machine that is ahead or behind does not move the countdown. */
  serverNowMs: number
  /** Recent turns with current streamed output. */
  messages: SessionMessage[]
  /** Current removable queue entries. */
  pending: SessionPending[]
  /** Every review waiting on a person now, oldest first: the agent's (the SDK holds at most MAX_OPEN_REVIEWS open) and then the MCP Apps'. Each entry is small and of fixed size, and a bounded view gives up everything else before any of them, so none is ever left out. */
  permissions: SessionReviewEntry[]
  /** Recent tool states. */
  tools: SessionTool[]
  /** The plan the person is following now: the agent's newest accepted update_plan call on the nessa-agents server, while no later turn the person started has begun and it is not finished with nothing from its turn on running. Those calls stay listed in tools (every tool part has its row); a reader draws them as plans, not as steps. Sent whole, never given up for the view's size. Absent when the newest accepted call cleared the plan, when a later turn the person started has begun, when it is finished and nothing from its turn on runs, or before any. */
  plan?: SessionAgentPlan
  /** Agent operation support. */
  capabilities: SessionCapabilities
  /** Current provider attachment lifecycle. */
  lifecycle: SessionLifecycle
  /** Something no read gives back was omitted to bound this response: a gap between the turns listed, notes, artifacts, or whole interactions; interactionViewError explains omitted actionable units. Older turns that only come before the first one listed are earlier instead. */
  truncated: boolean
  /** Turns, or the start of the first turn listed, came before what this view lists. They are read with sessions.getEarlier, before the first message's start. */
  earlier: boolean
  /** Why complete pending reviews or questions cannot safely be shown; do not infer omitted choices or question fields. */
  interactionViewError?: string
  /** All currently pending execution IDs are represented, so an exact reorder may be attempted. */
  queueComplete: boolean
  /** Committed physical transcript completeness and freshness, independent of display truncation. */
  transcriptState:
    "not_loaded" | "partial" | "complete_empty" | "complete" | "stale" | "unknown"
  /** Configured provider, model and working directory for this session. */
  runtime?: SessionRuntime
  /** Getting a cloud machine ready for this session's agent, as this gateway saw it since it started, oldest first: the opening under way, if any, and the last one that finished. Held in memory only, so absent after a restart and for a session that runs on no cloud machine. */
  setup?: SessionSetup[]
  /** What stands beside this session now, the one put there first first. Held in memory only, so absent after a restart and while there is none. */
  companions?: SessionCompanion[]
  /** The session's latest lease: where its agent runs and under what limits, or why it could not. Absent before any lease was recorded. */
  lease?: SessionLease
  /** The newest version of each artifact the session records, whether its agent published it under a lease the session held or a person wrote it, the newest 64 in the order they were recorded; empty before any was. A record is history and stays when the hold is let go, as closing the session does; whether the bytes are still held is asked when they are fetched. An older one is left out of the list, not out of the session, and the list may give up its oldest entries to bound the response. */
  artifacts: SessionArtifact[]
  /** How many artifacts the session shows in all, of which artifacts lists the newest. */
  artifactsTotal: number
  /** True when the gateway could not read the session's artifacts for this answer: artifacts is empty and artifactsTotal 0, and nothing is known about which it has. Absent otherwise. */
  artifactsUnread?: boolean
  /** Notes left in the session (sessions.addNote), the newest 64 in the order they were left; empty before any was. An older one is left out of the list, not out of the session, and the list may give up its oldest entries to bound the response. */
  notes: SessionNote[]
  /** Switches to another agent or model, and the fork the session began as, in the order they were recorded; empty before any. */
  handoffs: SessionHandoff[]
  /** Records this read could not apply, oldest first, at most 32. Empty when every record could be read. A chat with no turns may still list these. Each is one line in the transcript. The line is where a future report action attaches; this view carries no report control. */
  unreadable: SessionUnreadable[]
  /** True when more records could not be read than the 32 lines in unreadable. Those records were still skipped. The transcript ends with one line: More parts of this session couldn't be read. */
  unreadableTruncated: boolean
  /** Name the gateway derived from the session's first message, or the one a person renamed it to, the same one sessions.list shows; null before anything was said. */
  title: string | null
  /** Every question the agent is waiting on now, oldest first (the SDK holds at most MAX_OPEN_QUESTIONS open). Each entry is small and of fixed size, and a bounded view gives up everything else before any of them, so none is ever left out. */
  questions: SessionQuestionEntry[]
  /** Last durably committed preset. */
  approvalMode: ApprovalMode
  /** Presets supported by this model. */
  approvalModes: ApprovalModeChoice[]
  /** Present while a change is in progress or recovery is required. */
  approvalModeChange?: ApprovalModeChange
  /** Pending correlated model change; the confirmed selection remains authoritative. */
  modelChange?: ModelChange
  /** Whether this gateway schedules one continuation when a usage limit resets. The preference is the gateway's, shared by every session, and defaults to false. The card copies Auto-resuming only when a schedule for that turn has been accepted. */
  usageLimitAutoContinue?: boolean
  /** Native effect boundary of the last confirmed model change. */
  modelChangeEffect?: ModelChangeEffect
  /** The session's agent, present whether or not one is open and whether or not `model` is still offered. */
  agent: string
  /** The session's selected catalog model, present whether or not an agent is open. */
  model: string
  /** The session this one is a side chat of (sessions.fork with `side`). Its agent was given that session's newest turns, as many as a copy holds, and `handoffs` does not list them. Absent for any other session. */
  sideOf?: string
  /** The session shows only what its agent posts (`post_message`): each turn's `parts` hold its posts, and its last reply when it is not another agent's work, or the person wrote into it, and no post came after what they wrote. `tools` lists only the calls of a turn that ended without a word. sessions.getTranscript reads all of it. Absent for a session that shows everything. */
  postsOnly?: true
  /** The org sandbox this session runs in, carried by its view. Absent for a session that does not run in an org sandbox. */
  sandbox?: SessionSandbox
}
/** One version of an artifact its session records: a file read, verified by its digest, held, and recorded with its source as its cause. The record outlives the hold. The bytes are never in the view. */
export interface SessionArtifact {
  /** The artifact it is a version of. */
  artifactId: ArtifactId
  /** Which version of it. */
  version: ArtifactVersion
  /** Where it came from. */
  source: ArtifactSource
  /** Who asked for it. */
  actor: ArtifactActor
  /** When it was recorded, in milliseconds since the Unix epoch. */
  recordedAtMs: number
  /** The turn that was running when it was recorded; absent when none was. */
  turnId?: string
  /** The file name it was published under, for people only: it names no place on any machine. Which names are valid is the SDK's rule (ArtifactName: no `/` and no control character); only its byte bound is repeated here. */
  name: string
  /** The title its newest version's first heading gives it, as plain text. Absent when its title is its name: nobody wrote a heading, or someone gave it the name. */
  title?: string
  /** SHA-256 of its bytes: `sha256:` and 64 lowercase hexadecimal digits. */
  digest: string
  /** The media type it was declared as, lowercase without parameters. Which types are valid is the SDK domain's rule (MediaType); only its byte bound is repeated here. */
  mediaType: string
  /** Its length in bytes, at most 64 MiB. */
  size: number
  /** The comment thread the agent made this version for, when its edit named one (edit_artifact's commentId); the thread's Edited rows are read from it. Absent for every other version. */
  commentId?: ArtifactCommentId
}
/** Idempotently create or reopen one named session. */
export interface SessionsCreateParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Coding agent this session runs on for its whole life. Omitted takes the gateway's configured default. Ignored when the session already exists, which is reopened on the agent it was created with. */
  agent?: string
  /** Initial catalog model identifier; ignored on reopen. Use sessions.setModel to change an existing chat. */
  model?: string
  /** Initial preset, default ask; ignored on reopen. */
  approvalMode?: ApprovalMode
  /** Where this session's agent runs: here, the only place there is, since every gateway runs only its own agents (ADR 1417). Any other name is refused environment_not_configured; omitted runs it here. */
  environment?: string
  /** The project the session is in for its whole life, one projects.list returns: its agent works in that project's folder and is told the project's notes and resources. Omitted, or default, puts the session in no project: it works in the gateway's configured workspace. A project other than default runs on the gateway's own machine, so it is refused invalid_request beside an environment. project_not_found when the caller has no such project. Ignored when the session already exists, which stays in the project it was created in. */
  projectId?: string
}
/** Session ready for read and admission. */
export interface SessionCreateResult {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Inspect the selected Nessa session without opening an agent. */
export interface SessionsGetIdentityParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Committed session settings and visible direct delegation relationships. The selected model is not provider attestation. */
export interface SessionIdentity {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Display title of the session, if one has been set. */
  title?: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  rootSessionId: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  parentSessionId?: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  delegatedBy?: string
  /** Committed agent harness name assigned to the session, if selected. */
  agent?: string
  /** Committed model identifier selected for the session. */
  model: string
  /** Committed tool approval mode configured for the session. */
  approvalMode: string
  /** Identifier of the currently active turn execution, if one is running. */
  activeTurnId?: string
  /** Direct child subagent sessions visible to the caller. */
  subagents: SessionChild[]
  /** Whether additional child subagent records exist beyond this page. */
  truncated: boolean
  /** Whether delegation ownership and child lifetime records were available. */
  ownershipKnown: boolean
  /** Short guidance naming the transcript and delegation tools available for this session. */
  guidance: string
}
/** A direct child visible to this reader. */
export interface SessionChild {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Display title of the child session, if one has been set. */
  title?: string
  /** Committed agent harness name assigned to the child session, if selected. */
  agent?: string
  /** Committed model identifier selected for the child session. */
  model: string
  /** Whether the child session lifetime is currently open. */
  open: boolean
}
/** Page earlier session turns without opening an agent. */
export interface SessionsGetTranscriptParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Exclusive turn index returned as next. */
  before?: number
  /** Maximum number of turns to return in this page. */
  limit?: number
  /** Whether to include reported tool inputs and results on each returned turn. */
  includeTools?: boolean
}
/** Literal case-insensitive search in messages and reported tool activity. */
export interface SessionsSearchTranscriptParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Exclusive turn index returned as next. */
  before?: number
  /** Maximum number of matching turns to return in this page. */
  limit?: number
  /** Non-empty literal search query matched case-insensitively against messages and tool activity. */
  query: string
}
/** Read a range of an upload referenced by this session. */
export interface AttachmentsReadParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** SHA-256 digest identifier of the upload returned by read_transcript. */
  attachmentId: string
  /** Zero-based byte offset within the stored upload from which to read. */
  offset?: number
}
/** A stored upload referenced by a message. */
export interface TranscriptAttachment {
  /** SHA-256 digest identifier of the stored upload. */
  attachmentId: string
  /** MIME media type of the stored upload. */
  mediaType: string
  /** Total size of the stored upload in bytes. */
  size: number
  /** Original filename of the upload, if supplied. */
  name?: string
}
/** Public tool activity as reported by the agent. */
export interface TranscriptTool {
  /** Identifier of the reported tool call within the turn. */
  toolId: string
  /** Human-readable title describing the tool invocation. */
  title: string
  /** Reported execution status of the tool call. */
  status: string
  /** Formatted input summary reported for the tool call. */
  input: string
  /** Formatted output or detail text reported for the tool call. */
  details: string
}
/** A saved turn or copied fork text. Clipped indicates that details were shortened for this page. */
export interface TranscriptTurn {
  /** Zero-based ordinal index of this turn in the session transcript. */
  turn: number
  /** Execution identifier of the saved turn, omitted for copied fork text. */
  turnId?: string
  /** User prompt text recorded for this turn. */
  said: string
  /** Assistant text reply recorded for this turn. */
  reply: string
  /** Reported tool activity for this saved turn when includeTools was requested or during transcript search. */
  tools?: TranscriptTool[]
  /** Uploads referenced by the user message in this turn, if any. */
  attachments?: TranscriptAttachment[]
  /** What the person wrote in the sending agent's chat, attached to this turn's message by that agent. Absent when it attached nothing. */
  personWords?: SessionPersonWords[]
  /** Whether message text, attachments, or tool activity were shortened to fit the page budget. */
  clipped: boolean
}
/** Newest first. Parent names the immediate fork source. Omitted turns count older turns excluded when copying a fork. */
export interface TranscriptPage {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  rootSessionId: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  parentSessionId?: string
  /** Number of older turns excluded when this session copied a fork history. */
  omittedTurns: number
  /** Transcript turns returned in newest-first order. */
  items: TranscriptTurn[]
  /** Exclusive turn index to pass as before to fetch older turns, omitted when no older turns remain. */
  next?: number
}
/** Base64 bytes at offset. Continue at nextOffset until absent. */
export interface TranscriptAttachmentRange {
  /** SHA-256 digest identifier of the stored upload. */
  attachmentId: string
  /** MIME media type of the stored upload. */
  mediaType: string
  /** Total size of the stored upload in bytes. */
  size: number
  /** Byte offset at which this chunk starts. */
  offset: number
  /** Base64-encoded bytes read from the stored upload starting at offset. */
  data: string
  /** Next byte offset to request if unread bytes remain, omitted at end of upload. */
  nextOffset?: number
}
/** Capture the locally active execution without opening a provider. Null means no active execution; bounded transcript views are not used to select it. */
export interface SessionsGetActiveTurnResult {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  turnId: string | null
}
/** A place in a turn: the part, counted from the turn's first, and the byte within that part's text. */
export interface SessionPartPosition {
  /** The part, counted from the turn's first part. */
  part: number
  /** The UTF-8 byte within that part's text where the place falls; 0 at the part's start. */
  byte: number
}
/** A place in a session's history: the start of a turn, before the person's message, when at is absent; otherwise a place among the turn's parts, after the person's message. */
export interface SessionPoint {
  /** The turn the point is in. */
  turnId: string
  /** A place among the turn's parts, after the person's message; absent for the turn's start, before it. */
  at?: SessionPartPosition
}
/** Read what came before a point in the session's history: the turns nearest it that fit one frame. Its end is a point (before) or the start of a turn named by its place (beforeTurn), exactly one of the two. With after or fromTurn, at most one of them, only what comes after that point or from that turn's start, to fill a gap. */
export interface SessionsGetEarlierParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Where what is read ends: the first point the reader already holds. */
  before?: SessionPoint
  /** Where what is read ends: the start of the turn at this place in the history, its turn. */
  beforeTurn?: number
  /** Where what is read starts, when the reader holds what comes before it; absent to read back toward the first turn. */
  after?: SessionPoint
  /** Where what is read starts: the start of the turn at this place in the history. */
  fromTurn?: number
}
/** What came before a point, oldest first, ending where the point is. The first message starts partway through its turn when it carries startsAt. */
export interface SessionEarlier {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The turns before the point, oldest first; the first may start partway (startsAt) and the last may end partway, where the point falls. */
  messages: SessionMessage[]
  /** The calls the messages made. */
  tools: SessionTool[]
  /** The fork the session began as, with its copied turns, on the page that reaches the start; empty otherwise. */
  handoffs: SessionHandoff[]
  /** Something comes before the first message's start (after the after point, when one was given). */
  more: boolean
  /** The page left out something no read gives back, as a view's truncated says. */
  truncated: boolean
}
/** Read the current bounded projection. */
export interface SessionsGetParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Which of the caller's sessions to list: those not archived, unless archived ones are asked for. */
export interface SessionsListParams {
  /** List only archived sessions when true; only unarchived ones when false or absent. */
  archived?: boolean
}
/** A decision an agent asked its session's owner to make: one short question, two to four choices that each say what happens if picked, and the one the agent recommends with why. A client shows it as a card whose choice sends the label as the person's own message, and may post a notice for it. */
export interface OwnerAsk {
  /** New for every ask: a notice or tab is for one ask, and a second ask in the same session is a new one. */
  askId: string
  /** The question, one line of at most 20 words. */
  question: string
  /** The choices, in the order the agent gave them; labels differ. */
  choices: OwnerAskChoice[]
  /** Index into choices of the one the agent recommends. */
  recommended: number
  /** Why the agent recommends it, in one line. */
  reason: string
  /** When it was asked, in Unix milliseconds. */
  askedAtMs: number
  /** When it was shown to the person, in Unix milliseconds; auto-pick's wait counts from here. Absent while it is not shown yet. */
  shownAtMs?: number
  /** When a Decisions voice session lease last ended or expired while this ask was open, in Unix milliseconds. Auto-pick due time counts from max(shownAtMs, callPauseEndedAtMs). */
  callPauseEndedAtMs?: number
  /** Present when the ask is an agent's request to raise the chat's access (request_access). The question and the choices are Nessa's own: Approve, which a client carries out as the person's own sessions.setApprovalMode to mode before sending the label, and Not now, the recommended one. A client draws it as the red access card, and nothing may pick for the person. */
  access?: OwnerAskAccess
  /** One line under the question with what the card is about. */
  summary?: string
  /** Whether the recommended choice may be picked for the person when nobody answers in time. Only allowed when that choice's undo is easy and it picks nothing; absent is never. */
  autoPick?: "allowed" | "never"
  /** What the person needs to know to decide, in Markdown (mermaid fences allowed): what the agent found and the evidence. A client shows it as the Context section of the decision page. */
  background?: string
  /** What the agent did to get to the question, one line each, in order. */
  steps?: string[]
  /** What the agent took for granted in asking, each with where it comes from. A client lists them so the person can say one is not true and send the ask back (Rethink). */
  assumptions?: OwnerAskAssumption[]
  /** In a group's session, the person the ask is for: who started the turn that asked it. Only that person is shown it. Absent in a person's own session. */
  askedOf?: string
  /** Present as rule when this ask is a project rule question rather than a blocking agent decision. */
  kind?: "rule"
  /** When an ask still in decision-helper screening will be surfaced automatically by the gateway clock, in Unix milliseconds. */
  screeningDeadlineMs?: number
  /** Stakes level assigned by the decision helper when surfacing the ask. */
  stakes?: "low" | "medium" | "high"
  /** One-line explanation from the decision helper of why this ask needs the person. */
  whyYou?: string
}
/** Confirmed project rule cited by an ask assumption. */
export interface OwnerAskRuleRef {
  /** Identifier of the cited project rule. */
  id: string
  /** Exact revision of the cited project rule when the ask was created. */
  revision: number
}
/** One thing an agent assumed when it asked. */
export interface OwnerAskAssumption {
  /** The assumption, in one line. */
  text: string
  /** guess when the agent supposed it; fact when it found it (a file, a setting, a log); rule when it rested on a confirmed project rule. */
  basis: "guess" | "fact" | "rule"
  /** Cited project rule and revision when basis is rule; omitted for guess or fact. */
  rule?: OwnerAskRuleRef
}
/** The access an agent asked to raise a chat to, and what approving allows. */
export interface OwnerAskAccess {
  /** The approval mode approving sets. */
  mode: "auto" | "full"
  /** What approving allows, one plain line each, in Nessa's words; shown once the person approves. */
  grants: string[]
}
/** One choice an ask offers. */
export interface OwnerAskChoice {
  /** What the choice is called; picking it sends this as the person's message. */
  label: string
  /** What happens if the person picks it, in one line. */
  consequence: string
  /** How hard the choice is to take back. */
  undo?: "easy" | "costly" | "no"
  /** How much work the choice is. */
  effort?: "small" | "medium" | "large"
  /** Up to two lines for it. */
  pros?: string[]
  /** Up to two lines against it. */
  cons?: string[]
  /** The option written out, in Markdown (mermaid fences allowed): what it changes, how, and why or why not. A client shows it as the option's section of the decision page. */
  detail?: string
  /** What the person picks to complete the choice. folder: a client opens its folder window and sends the label, then ". " and the folder's path with the computer it is on. Nothing may send such a choice for the person. A client without a folder window lets the person write the path, with or without the label. */
  picks?: "folder"
}
/** One question an agent asked its session's owner with ask_owner, and what became of it: still waiting (no outcome), answered by the owner's next message, or replaced by a newer ask before anyone answered. */
export interface OwnerDecision {
  /** What the agent asked, as it asked it. */
  ask: OwnerAsk
  /** How it stopped waiting; absent while it waits. */
  outcome?: OwnerDecisionOutcome
  /** While it waits: the owner paused its auto-pick (decisions.setAutoPick). Absent otherwise. */
  autoPickPaused?: true
  /** While it waits: when auto-pick sends the recommended choice for the owner, in Unix milliseconds. Absent when it will not: the agent did not allow it, the owner turned auto-pick off, or paused it. */
  autoPickDueAtMs?: number
  /** Whether decisions.showAnyway can still reopen this ask: the decision helper sent it back and nobody has reopened it. Absent otherwise. */
  canShowAnyway?: true
}
/** How an ask stopped waiting: decided, returned to the agent by the person (Rethink) because the question rests on something that is not so, replaced by a newer ask before anyone answered, or withdrawn because the person it was for could no longer use the session. */
export const OwnerDecisionState = {
  Decided: "decided",
  Returned: "returned",
  Replaced: "replaced",
  Withdrawn: "withdrawn",
} as const
export type OwnerDecisionState =
  (typeof OwnerDecisionState)[keyof typeof OwnerDecisionState]
/** How an ask stopped waiting. A decided one carries the answer as text, choice when it names one, and settledBy; a returned one carries the person's words as reason and settledBy; a replaced one carries by; a withdrawn one carries none of them. */
export interface OwnerDecisionOutcome {
  /** Decided, returned, replaced or withdrawn. */
  state: OwnerDecisionState
  /** The answer as sent, trimmed and cut on a character boundary to 1024 bytes. The whole message is in the session. */
  text?: string
  /** Returned: the person's message sending it back, trimmed and cut on a character boundary to 1024 bytes. */
  reason?: string
  /** Decided: index into the ask's choices of the one the message names, its label or its label then ". " and a note. Absent when the message is the owner's own words. */
  choice?: number
  /** Replaced: the askId of the ask that took its place. */
  by?: string
  /** Decided or returned: who settled it through decision.settle; pill and helper may return. chat is a message typed in the chat; pill and voice an answer naming its ask from the decision page or a voice call; auto_pick the recommended choice sent once the wait was over; helper the decision helper. */
  settledBy?: "session" | "pill" | "voice" | "auto_pick" | "helper"
  /** When it stopped waiting, in Unix milliseconds. */
  atMs: number
}
/** Attach or replace a short reason on a settled decision within 10 minutes of confirmation. */
export interface DecisionsExplainParams {
  /** Ask identifier in the project decision log. */
  askId: string
  /** Why the person decided as they did. */
  reason: string
  /** Optional session UUID where the ask originated. */
  sessionId?: string
}
/** Recorded explanation on a settled decision. */
export interface DecisionsExplainResult {
  /** Ask identifier in the project decision log. */
  askId: string
  /** Recorded reason for the decision. */
  reason: string
  /** Unix epoch milliseconds when the reason was recorded. */
  explainedAtMs: number
}
/** A follow-up change note attached to a confirmed decision. */
export interface DecisionChangeNote {
  /** The follow-up message, cut to 240 bytes. The whole message is in the session. */
  text: string
  /** Unix epoch milliseconds when the change note was recorded. */
  atMs: number
}
/** Page the caller's project decision log, newest first. */
export interface DecisionsListSettledParams {
  /** Optional project identifier to filter log rows. */
  projectId?: string
  /** Opaque cursor from the previous page of log rows. */
  after?: string
  /** Maximum number of log rows to return. */
  limit?: number
}
/** One row in the project decision log. */
export interface DecisionLogRow {
  /** Ask identifier in the project decision log. */
  askId: string
  /** Project identifier that owns this decision. */
  projectId: string
  /** Session UUID where the ask originated, if still available. */
  sessionId?: string
  /** The owner ask presented for this decision. */
  ask: OwnerAsk
  /** Recorded settlement outcome, if settled. */
  outcome?: OwnerDecisionOutcome
  /** Whether the settled choice went against the agent's recommendation. */
  againstRecommendation: boolean
  /** Optional reason recorded by the person who settled the decision. */
  reason?: string
  /** Unix epoch milliseconds when the reason was recorded. */
  explainedAtMs?: number
  /** Why the decision helper answered this ask, when it did. */
  helperReason?: string
  /** The newest changes sent to the agent after the decision, oldest first. */
  changes: DecisionChangeNote[]
  /** Unix epoch milliseconds when the agent asked. */
  askedAtMs: number
  /** Unix epoch milliseconds when the ask was surfaced to the person. */
  shownAtMs?: number
  /** Unix epoch milliseconds when the decision was settled. */
  decidedAtMs?: number
}
/** One page of the caller's project decision log. */
export interface DecisionsListSettledResult {
  /** Decision log rows ordered newest first. */
  items: DecisionLogRow[]
  /** Opaque cursor to fetch the next older page, omitted at the end. */
  next?: string
}
/** Compute Overview statistics across all projects or one project directly from the project decision log. */
export interface DecisionsGetOverviewParams {
  /** Optional project identifier to scope overview statistics. */
  projectId?: string
}
/** Aggregate decision counts for an overview scope. */
export interface DecisionOverviewTotals {
  /** Total settled decisions. */
  decided: number
  /** Decisions settled by the person. */
  byYou: number
  /** Decisions settled by the helper or auto-pick. */
  byHelper: number
  /** Decisions settled against the agent's recommendation. */
  against: number
  /** Asks returned to the agent without settling. */
  sentBack: number
  /** Decisions where the helper's prediction matched the person's choice. */
  guessed: number
  /** Decisions with a recorded helper prediction. */
  predicted: number
  /** Confirmed project rules in scope. */
  rules: number
}
/** Daily settled decision counts in the overview window. */
export interface DecisionDayBucket {
  /** UTC midnight Unix epoch milliseconds for the day bucket. */
  dayMs: number
  /** Decisions settled by the person on this day. */
  byYou: number
  /** Decisions settled by the helper or auto-pick on this day. */
  byHelper: number
}
/** Per-project decision totals shown in the overview. */
export interface DecisionProjectSummary {
  /** Project identifier. */
  projectId: string
  /** Display name of the project. */
  name: string
  /** Aggregate decision counts for this project. */
  totals: DecisionOverviewTotals
  /** Whether the project has a vision document configured. */
  vision: boolean
}
/** Actor category for a recent overview decision row. */
export const DecisionRecentActor = {
  You: "you",
  Helper: "helper",
  SentBack: "sent-back",
} as const
export type DecisionRecentActor =
  (typeof DecisionRecentActor)[keyof typeof DecisionRecentActor]
/** Summary of one recent settled decision in the overview. */
export interface DecisionRecentRow {
  /** Ask identifier in the project decision log. */
  askId: string
  /** Question text of the ask. */
  question: string
  /** Chosen answer label or text. */
  answer: string
  /** Actor category that settled or returned the ask. */
  by: DecisionRecentActor
  /** Whether the settled choice went against the agent's recommendation. */
  against: boolean
  /** Short summary of what the decision taught, if a reason was given. */
  taught?: string
  /** Session holding this decision. */
  sessionId?: string
  /** Whether decisions.showAnyway can still reopen this ask: the decision helper sent it back and nobody has reopened it. */
  canShowAnyway: boolean
}
/** Overview statistics computed from the caller's project decision log. */
export interface DecisionsGetOverviewResult {
  /** Scoped project identifier, or omitted for all projects. */
  projectId?: string
  /** Daily decision counts across the overview window. */
  days: DecisionDayBucket[]
  /** Aggregate decision counts for the requested scope. */
  totals: DecisionOverviewTotals
  /** Per-project decision summaries. */
  projects: DecisionProjectSummary[]
  /** Most recent settled decisions in the requested scope. */
  recent: DecisionRecentRow[]
  /** Open project rule proposals waiting for a person's review. */
  proposals: ProjectRuleProposal[]
  /** Most common guess assumptions agents still make in the requested scope. */
  guesses: DecisionAgentGuess[]
  /** Currently open rule question for the requested scope, if one is waiting. */
  nextQuestion?: DecisionRuleQuestion
  /** Persisted helper settings for the requested scope. */
  helper: DecisionHelperSettingsState
  /** Notes the decision helper keeps about how the person decides in this scope. */
  notes: DecisionHelperNote[]
  /** Whether projects, recent rows, proposals, or guesses were capped to the protocol limit. */
  truncated: boolean
  /** Whether more helper notes exist in this scope than notes carries. */
  notesTruncated: boolean
}
/** Structured origin of a project rule or proposal; never carries a person's private decision reason. */
export interface ProjectRuleSource {
  /** Category of origin that produced the rule or proposal. */
  kind:
    | "vision_doc"
    | "decision_ask"
    | "confirmed_assumption"
    | "rule_question"
    | "helper_note"
    | "manual"
  /** Short human-readable source label shown next to the rule. */
  label: string
  /** Decision or rule-question ask identifier when originated from an ask. */
  askId?: string
  /** Zero-based assumption index when originated from a confirmed assumption. */
  assumption?: number
  /** Link to the vision document when originated from a vision document. */
  visionUrl?: string
  /** Content digest of the referenced vision document. */
  contentHash?: string
}
/** One committed revision entry in a project rule's append-only history. */
export interface ProjectRuleHistoryEntry {
  /** Revision number assigned by this change. */
  revision: number
  /** Transition recorded at this revision. */
  action: "confirm" | "edit" | "retire" | "decline"
  /** Principal identifier of the person who made this change. */
  actor: string
  /** Unix timestamp in milliseconds when the change committed. */
  atMs: number
  /** Rule statement recorded at this revision. */
  text: string
}
/** One project rule record with its state, current revision, origin, and optional history. */
export interface ProjectRuleRecord {
  /** Stable identifier of the rule within the project. */
  ruleId: string
  /** Project identifier owning this rule. */
  projectId: string
  /** Short statement agents follow without asking. */
  text: string
  /** Lifecycle state of the rule. */
  state: "confirmed" | "retired" | "declined"
  /** Monotonic revision incremented on every committed change. */
  revision: number
  /** Structured origin of this rule. */
  source: ProjectRuleSource
  /** Unix timestamp in milliseconds of the latest revision. */
  updatedAtMs: number
  /** Append-only history of committed revisions when requested. */
  history?: ProjectRuleHistoryEntry[]
}
/** Proposed project rule waiting for a person to confirm or dismiss. */
export interface ProjectRuleProposal {
  /** Stable identifier of the proposal. */
  proposalId: string
  /** Project identifier the proposal belongs to. */
  projectId: string
  /** Proposed rule statement. */
  text: string
  /** Actor who proposed the rule. */
  proposer: string
  /** Structured origin of the proposal. */
  source: ProjectRuleSource
  /** Existing rule identifier when proposing an update to a rule. */
  ruleId?: string
  /** Rule revision this proposal was based on (0 for a new rule). */
  baseRevision: number
  /** True when the targeted rule moved past baseRevision or is no longer confirmed. */
  stale: boolean
  /** Unix timestamp in milliseconds when the proposal was created. */
  createdAtMs: number
}
/** Parameters for reading a project's rules and pending proposals. */
export interface ProjectsListRulesParams {
  /** Project identifier (project id or default). */
  projectId: string
  /** Filter the response to one rule identifier and its matching proposals. */
  ruleId?: string
  /** Include per-rule revision history when true. */
  includeHistory?: boolean
  /** Include retired and declined rules in addition to confirmed rules when true. */
  includeInactive?: boolean
}
/** Rules and open proposals for one project. */
export interface ProjectsListRulesResult {
  /** Project identifier. */
  projectId: string
  /** Matching project rules at their current revisions. */
  items: ProjectRuleRecord[]
  /** Open proposals waiting for review in this project. */
  proposals: ProjectRuleProposal[]
  /** Whether rules, proposals, or per-rule history entries were capped to the protocol payload limit. */
  truncated: boolean
}
/** Operation requested through projects.changeRule. */
export const RuleChangeAction = {
  Propose: "propose",
  Confirm: "confirm",
  Reject: "reject",
  Edit: "edit",
  Retire: "retire",
  Decline: "decline",
  AskQuestion: "ask_question",
} as const
export type RuleChangeAction = (typeof RuleChangeAction)[keyof typeof RuleChangeAction]
/** Parameters for changing a project rule, proposal, or opening a rule question. */
export interface ProjectsChangeRuleParams {
  /** Project identifier (project id or default). */
  projectId: string
  /** Mutation to perform under Cedar action projects.changeRule. */
  action: RuleChangeAction
  /** Target rule identifier for edit, retire, decline, or updating proposals. */
  ruleId?: string
  /** Target proposal identifier when confirming or rejecting a proposal. */
  proposalId?: string
  /** Expected current rule revision for compare-and-set edits, retires, declines, and proposal confirmation. */
  ifRevision?: number
  /** Rule or proposal text. */
  text?: string
  /** Structured origin of the rule, proposal, or rule question. */
  source?: ProjectRuleSource
}
/** Outcome of a committed projects.changeRule request. */
export interface ProjectsChangeRuleResult {
  /** Project identifier. */
  projectId: string
  /** Updated rule record when the change committed a rule transition. */
  rule?: ProjectRuleRecord
  /** Created or resolved proposal when the change touched a proposal. */
  proposal?: ProjectRuleProposal
  /** Ask identifier when action ask_question opened a rule question. */
  askId?: string
  /** Whether rule history entries were capped to the protocol payload limit. */
  truncated: boolean
}
/** Persisted helper preference flags and optional model choice for decisions and project rules. */
export interface DecisionHelperFlags {
  /** Whether the decision helper screens new asks before showing them in Decisions. */
  screen: boolean
  /** Whether the decision helper may return asks to the coding agent (off by default). */
  sendBack: boolean
  /** Who settles an easy-to-undo ask: you (it waits for the person), wait (the recommended choice is picked after easyAfterSeconds, when the agent allowed it), or helper (the decision helper may answer at once; the wait applies when it does not). */
  easyChoices: "you" | "wait" | "helper"
  /** How long an easy-to-undo ask waits for an answer before its recommended choice is picked, from when it was shown. */
  easyAfterSeconds: number
  /** Whether the decision page asks for a short reason after a correction. */
  askWhy: boolean
  /** Whether rule questions and post-reason rule offers are enabled. */
  ruleQuestions: boolean
  /** Optional agent identifier chosen for the decision helper; omitted uses the gateway default. */
  agent?: string
  /** Optional model identifier chosen for the decision helper; omitted uses the agent default. */
  model?: string
}
/** Persisted helper defaults, optional project override, and CAS revision. */
export interface DecisionHelperSettingsState {
  /** All-projects default helper settings for this person. */
  defaults: DecisionHelperFlags
  /** Project-specific override when this project does not inherit defaults. */
  own?: DecisionHelperFlags
  /** Current compare-and-set revision for helper settings in this scope. */
  revision: number
}
/** Keyed change to helper settings applied with compare-and-set on ifRevision. */
export interface DecisionHelperChange {
  /** set updates one boolean flag; setEasyChoices sets who settles easy-to-undo asks and the wait; inherit drops a project override; own forks defaults into a project override; setModel sets helper agent and model; clearModel resets helper model to gateway default. */
  kind: "set" | "setEasyChoices" | "inherit" | "own" | "setModel" | "clearModel"
  /** Setting key to update when kind is set. */
  key?: "screen" | "sendBack" | "askWhy" | "ruleQuestions"
  /** New boolean value when kind is set. */
  value?: boolean
  /** Who settles easy-to-undo asks, when kind is setEasyChoices. */
  easyChoices?: "you" | "wait" | "helper"
  /** The wait before the recommended choice is picked, when kind is setEasyChoices. */
  easyAfterSeconds?: number
  /** Agent identifier when kind is setModel. */
  agent?: string
  /** Model identifier when kind is setModel. */
  model?: string
}
/** Parameters for updating helper settings with compare-and-set on ifRevision. */
export interface DecisionsSetHelperParams {
  /** Project identifier for a project-level override, or omitted for all-projects defaults. */
  projectId?: string
  /** Keyed change to apply. */
  change: DecisionHelperChange
  /** Expected helper settings revision for compare-and-set. */
  ifRevision: number
}
/** Read the caller's decision helper settings. */
export interface DecisionsGetHelperParams {
  /** Project whose settings to read, or omitted for the all-projects defaults. */
  projectId?: string
}
/** Updated helper settings after a committed decisions.setHelper call. */
export interface DecisionsSetHelperResult {
  /** Latest helper settings and incremented revision. */
  helper: DecisionHelperSettingsState
}
/** One note the decision helper keeps about how the person decides. */
export interface DecisionHelperNote {
  /** Unique identifier of the helper note. */
  noteId: string
  /** Note text or pointer to a confirmed project rule. */
  text: string
  /** Short label of where this note was learned. */
  source: string
  /** Project identifier owning this note. */
  projectId?: string
  /** Confirmed project rule identifier when this note became a rule pointer. */
  ruleId?: string
  /** Revision of the confirmed rule pointed to by this note. */
  ruleRev?: number
}
/** One ask returned to a coding agent by the decision helper. */
export interface DecisionHelperReturn {
  /** Session where the ask was returned. */
  sessionId: string
  /** Identifier of the returned ask. */
  askId: string
  /** Question text of the returned ask. */
  question: string
  /** Reason the decision helper sent the ask back. */
  why: string
  /** When the ask was returned, in Unix milliseconds. */
  atMs: number
}
/** One ask answered by the decision helper. */
export interface DecisionHelperAnswered {
  /** Session where the ask was answered. */
  sessionId: string
  /** Identifier of the answered ask. */
  askId: string
  /** Question text of the answered ask. */
  question: string
  /** Choice label picked by the decision helper. */
  choice: string
  /** One-line reason for the helper's choice. */
  reason: string
  /** When the ask was answered, in Unix milliseconds. */
  atMs: number
}
/** Parameters for reading the caller's live decision helper queue. */
export interface DecisionsGetHelperQueueParams {
  /** Optional project identifier filter; omitted returns across all projects. */
  projectId?: string
}
/** Live screening count and helper-returned asks for the caller. */
export interface DecisionsGetHelperQueueResult {
  /** Number of open asks currently being screened by the helper. */
  screening: number
  /** Asks returned by the helper that have not been re-shown anyway. */
  returned: DecisionHelperReturn[]
  /** Asks the helper answered in the last seven days that the person has not changed. */
  answered: DecisionHelperAnswered[]
  /** Whether more returned or answered asks exist than the lists carry. */
  truncated: boolean
}
/** Parameters for re-surfacing a helper-returned ask to the person. */
export interface DecisionsShowAnywayParams {
  /** Session that held the returned ask. */
  sessionId: string
  /** Ask identifier of the helper-returned ask. */
  askId: string
}
/** Freshly surfaced ask re-opened for the person after Show me anyway. */
export interface DecisionsShowAnywayResult {
  /** Re-surfaced ask waiting in Decisions with shownAtMs set. */
  ask: OwnerAsk
}
/** Parameters for deleting one decision helper note owned by the caller. */
export interface DecisionsDeleteHelperNoteParams {
  /** Identifier of the helper note to delete. */
  noteId: string
}
/** Result of deleting a decision helper note. */
export interface DecisionsDeleteHelperNoteResult {
  /** Whether the named note existed and was removed. */
  deleted: boolean
}
/** Recurring guess assumption agents made across settled decisions. */
export interface DecisionAgentGuess {
  /** Guess assumption statement. */
  text: string
  /** Number of settled decisions that relied on this guess. */
  count: number
}
/** Currently open rule question waiting for a person's answer. */
export interface DecisionRuleQuestion {
  /** Session holding the open rule question. */
  sessionId: string
  /** Ask identifier of the open rule question. */
  askId: string
  /** Question text shown to the person. */
  question: string
}
/** Push notification emitted when a project's rules, proposals, or helper settings change so open views refresh. */
export interface RuleChanged {
  /** Project identifier whose rules or proposals changed. */
  projectId: string
  /** Rule identifier affected by the change, when applicable. */
  ruleId?: string
  /** Current revision after the change, or 0 for proposal-only changes. */
  revision: number
}
/** Step counts of an agent's own plan. Only counts are carried, never the steps' text. */
export interface SessionPlanProgress {
  /** Steps the agent has finished. */
  completed: number
  /** Steps the agent is working on now. */
  inProgress: number
  /** Every step in the plan; at least `completed` plus `inProgress`. */
  total: number
}
/** One session as a list row: what it is called, the last thing said in it, and when. Read from stored summaries and live state; listing never opens or resumes a provider. */
export interface SessionSummary {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Name the gateway derived from the session's first message, or the one a person renamed it to, the same one its view carries; null when none is on record. */
  title: string | null
  /** The last thing said in the session, as one line of plain text, or null when there is none on record. */
  preview: string | null
  /** When the session was created, in Unix milliseconds, as its creator requested it. */
  createdAtMs: number
  /** When something was last said in the session, in Unix milliseconds; the creation time until then. */
  updatedAtMs: number
  /** The session is open on this gateway and an invocation is in progress. */
  running: boolean
  /** When the running turn started, in Unix milliseconds on the gateway's clock. Present exactly while `running` is true; read from the same scheduling edge. Move it onto the reader's clock with the list's `serverNowMs`. */
  runningSinceMs?: number
  /** How far the agent is through the plan it published for its newest turn. Absent until it publishes one for that turn, and while the session is not open on this gateway. */
  plan?: SessionPlanProgress
  /** Somebody archived the session and nothing has been said in it since. */
  archived: boolean
  /** The project the session was created in, one projects.list returns. Absent for a session in no project. */
  projectId?: string
  /** The question an agent in the session asked its owner with ask_owner, waiting for an answer. A person's next message in the session is the answer and removes it; a later ask replaces it. Absent when nothing is asked. */
  ask?: OwnerAsk
  /** The questions the session's live agent waits on its owner to answer, oldest first: the same entries its view lists. Read what each asks with questions.read. Absent or empty while the session is not open on this gateway, and for a reader who is not its owner. */
  questions?: SessionQuestionEntry[]
}
/** Sessions the authenticated caller owns, newest first, at most 500, and whether that is all of them. */
export interface SessionsListResult {
  /** The caller's sessions, most recently updated first. Ownership is applied before the bound, so another principal's sessions never take a place in it. */
  items: SessionSummary[]
  /** True when `items` names every session the caller has under this list's filter. False when the 500 bound left some out, or when a stored record or summary of the caller's own cannot be read back, which lasts until an operator repairs it. Nobody else's sessions are read to answer a list, so nobody else's damage makes it false. A session missing from a complete list is not there under that filter: deleted, listed under the other filter, or one the gateway has no summary for (nothing was said in it, or its summary was never written). */
  complete: boolean
  /** The gateway's clock when the list was read, in Unix milliseconds. Pair it with when the list arrived to move `runningSinceMs` onto the reader's clock. */
  serverNowMs: number
  /** The shared chats this filter includes, when the peer cache was read. It names every one of them, including when `items` is an incomplete page of the local catalogue. Absent when the cache was not read or could not be read: a shared chat missing from `items` is not then a withdrawal. */
  sharedSessionIds?: string[]
}
/** Where an observation pass resumes: the same incarnation and boundary, then the next descriptor after this creation revision and identity. */
export interface SessionObserveCursor {
  /** Catalogue database incarnation captured with this pass. A later pass starts again when it no longer matches. */
  incarnation: string
  /** Fixed owner head captured when this pass began. A session created after it waits for the next pass. */
  boundary: string
  /** Creation revision of the last descriptor this pass has already returned. */
  creation: string
  /** Session identity of that last descriptor. Compared only when the creation revision is the same. */
  id: string
  /** Whose catalogue this pass is in. Absent is the caller's own. A pass walks the caller's own catalogue, then each group the caller is in, in id order. A cursor naming an owner with boundary 0 starts that owner's catalogue. */
  owner?: WorkOwner
}
/** One page of the caller's session catalogue. Opens no provider. Does not raise the 500-row list. */
export interface SessionsListAllParams {
  /** Observe only archived sessions when true; only unarchived ones when false or absent. The same filter as sessions.list. */
  archived?: boolean
  /** Absent on the first page. Later pages echo the cursor the previous page returned. */
  after?: SessionObserveCursor
}
/** One catalogue page of the caller's summaries, and whether the pass is finished. The page size is the catalogue bound, not a larger sessions.list. */
export interface SessionsListAllResult {
  /** Summaries from this catalogue page whose archived flag is the one asked for, creation order. At most one catalogue page. Deleted rows, rows with no summary, and the other archived flag are left out of this array and still advance the cursor. Ownership is applied before the page is returned. */
  items: SessionSummary[]
  /** True only when this page finishes the pass: every stored summary under the filter, up to the captured head, was returned across the pages. False when further descriptors remain, or when this page cannot say where to resume. A false page is not every stored summary, including when it has no cursor. */
  complete: boolean
  /** Present when complete is false and another page can be asked. Absent when the pass is finished, or when this page cannot resume. */
  next?: SessionObserveCursor
}
/** Submit one input; execution and request IDs stay fixed across retries. */
export interface SessionSendParams {
  /** The artifact this message asks the agent about (Ask agent). Kept with the turn and given to the agent each time its prompt is built, with what the chat lists for it then; an artifact the chat no longer lists is given as removed. */
  artifact?: SessionArtifactReference
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** User message, at most 8 KiB UTF-8; gateway enforces the byte bound. May be blank only when attachments are present. */
  text: string
  /** Images already uploaded into this session, in attachment order; at most 10 MiB in total. Empty for a message of text alone. */
  attachments: ImageAttachment[]
  /** Original stored file inputs, in order; at most 64 MiB together. Omitted means none. */
  uploads?: UploadedFileAttachment[]
  /** Files on this machine the message points the agent at, in attachment order. Nothing is uploaded for them and nothing is read here. Empty for a message that points at none. */
  files: LinkedFile[]
  /** The person said this message aloud and it was transcribed, rather than typed. Kept on the turn's origin audit record as the client's claim; it changes nothing about how the message is handled. Omitted means typed. */
  spoken?: boolean
  /** The exact waiting question this message answers. A stale or unaddressed question refuses a new submission with stale_permission. Repeat the ID on retries and submit or steer receipt lookup. */
  ifAskId?: string
  /** With ifAskId: the message sends that question back to the agent (Rethink) instead of answering it, and the decision is recorded as returned with the message as its reason. Only a person's answer from the decision page may; refused without ifAskId. Repeat it on retries and receipt lookup. */
  returnsAsk?: true
  /** The already decided question this message follows up on, such as a change of plan. The message settles no waiting question, and is kept as a change on that decision. Refused with ask_not_settled when that question was not decided in this session, and with ifAskId. Repeat it on retries and receipt lookup. */
  followUpOf?: string
  /** With ifAskId and spoken: the live Decisions voice session grant minted by voice.startCall({place: "decisions"}). Cedar decision.settle verifies it is live for this caller. */
  voiceGrantId?: string
  /** Refuse a new send or steer with selection_changed if this selection no longer matches. */
  ifSelection?: SessionExpectedSelection
}
/** Remove an input that has not dispatched. */
export interface TurnsRemoveParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
}
/** Stop one captured turn. A queued turn is withdrawn. The active turn is cancelled without closing the attachment. A finished turn records that nothing was sent. */
export interface TurnsStopParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The captured turn. Stop never substitutes a newer one. */
  turnId: string
}
/** Which command family a read-only receipt lookup names. The lookup does not admit that command. */
export const SessionCommandOperation = {
  Create: "create",
  Submit: "submit",
  Steer: "steer",
  Stop: "stop",
} as const
export type SessionCommandOperation =
  (typeof SessionCommandOperation)[keyof typeof SessionCommandOperation]
/** Durable progress. Attempted means the original effect was authorized and its success was not saved. Ready is creation's terminal. Settled is a submit or stop terminal. */
export const SessionCommandStage = {
  Accepted: "accepted",
  Attempted: "attempted",
  Ready: "ready",
  Settled: "settled",
} as const
export type SessionCommandStage =
  (typeof SessionCommandStage)[keyof typeof SessionCommandStage]
/** What a settled submit or stop did. Absent until the stage is settled. Already final means nothing was sent. No effect means the submit was refused before anything was enqueued or injected; retrying that request answers the same refusal and does not dispatch. Refused after save means the submit saved the turn and then refused before injection; retrying that request answers revoked_after_save and does not inject. Unavailable after save means the submit saved the turn and then could not decide before injection; retrying that request answers unavailable_after_save and does not inject. */
export const SessionCommandOutcome = {
  Dispatched: "dispatched",
  Withdrawn: "withdrawn",
  Cancelled: "cancelled",
  AlreadyFinal: "already_final",
  NoEffect: "no_effect",
  RefusedAfterSave: "refused_after_save",
  UnavailableAfterSave: "unavailable_after_save",
} as const
export type SessionCommandOutcome =
  (typeof SessionCommandOutcome)[keyof typeof SessionCommandOutcome]
/** Non-content progress of one creation, submit, or stop. The request identity, not this object, is the idempotency key. */
export interface SessionCommandReceipt {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Acknowledged progress of that command. */
  stage: SessionCommandStage
  /** Present only when stage is settled. */
  outcome?: SessionCommandOutcome
}
/** Read one command receipt. This writes nothing and does not enqueue, open, withdraw, or cancel. Submit and steer must repeat the original bytes so the fingerprint matches. Create repeats the original selection hints. */
export interface SessionsGetReceiptParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  ofRequestId: string
  /** Command family to read. A different family under this request is a conflict. */
  operation: SessionCommandOperation
  /** Required for submit, steer, and stop. The captured turn. */
  turnId?: string
  /** The exact waiting question this message answers. A stale or unaddressed question refuses a new submission with stale_permission. Repeat the ID on retries and submit or steer receipt lookup. */
  ifAskId?: string
  /** With ifAskId: the message sends that question back to the agent (Rethink) instead of answering it, and the decision is recorded as returned with the message as its reason. Only a person's answer from the decision page may; refused without ifAskId. Repeat it on retries and receipt lookup. */
  returnsAsk?: true
  /** The already decided question this message follows up on, such as a change of plan. The message settles no waiting question, and is kept as a change on that decision. Refused with ask_not_settled when that question was not decided in this session, and with ifAskId. Repeat it on retries and receipt lookup. */
  followUpOf?: string
  /** Original submit or steer text. Required for those operations, omitted for create and stop. */
  text?: string
  /** Original submit or steer images, in attachment order. Omitted means an empty list, the same fingerprint as a send that carried none. */
  attachments?: ImageAttachment[]
  /** Original stored file inputs, in order; at most 64 MiB together. Omitted means none. */
  uploads?: UploadedFileAttachment[]
  /** Original submit or steer file paths, in attachment order. Omitted means an empty list, the same fingerprint as a send that carried none. */
  files?: LinkedFile[]
  /** The original submit or steer artifact reference. Omitted means the send named none. */
  artifact?: SessionArtifactReference
  /** Creation hint. Omitted when the original creation named no agent. */
  agent?: string
  /** Creation hint. Omitted when the original creation named no model. */
  model?: string
  /** Creation hint. Omitted when the original creation named no preset. */
  approvalMode?: ApprovalMode
  /** Creation hint. Omitted when the original creation named no environment. */
  environment?: string
  /** Creation hint. Omitted when the original creation named no project. */
  projectId?: string
}
/** Whether a receipt for that request is saved. Found is false when the principal has no such request. A deleted session is refused instead of answering found. */
export interface SessionsGetReceiptResult {
  /** True when this request has saved progress. */
  found: boolean
  /** The request that was looked up. */
  ofRequestId: string
  /** Present when found is true. */
  stage?: SessionCommandStage
  /** Present when the saved stage is settled. */
  outcome?: SessionCommandOutcome
}
/** Attached to grants.set refused capabilities_refused. */
export interface SessionCapabilitiesRefusedDetails {
  /** The ids of the policies that refused; empty when no permit matched. */
  policies: string[]
}
/** A settled refusal of sessions.setModel or sessions.setAgent, independent of the diagnostic error code. An unresolved selection carries no such evidence. */
export interface SessionSelectionErrorDetails {
  /** The outcome saved against this selection request. */
  selectionOutcome: SessionSelectionOutcome
}
/** The selection did not apply and the same request will return the saved refusal. */
export const SessionSelectionOutcome = { NotApplied: "notApplied" } as const
export type SessionSelectionOutcome =
  (typeof SessionSelectionOutcome)[keyof typeof SessionSelectionOutcome]
/** Whether a failed permission answer left the domain review pending, consumed it, or could not prove either state. */
export const SessionPermissionSelectionState = {
  Pending: "pending",
  Consumed: "consumed",
  Unknown: "unknown",
} as const
export type SessionPermissionSelectionState =
  (typeof SessionPermissionSelectionState)[keyof typeof SessionPermissionSelectionState]
/** Typed review state attached to a failed reviews.answer response. This state is independent of the diagnostic error code. */
export interface SessionPermissionAnswerErrorDetails {
  /** Authoritative knowledge of whether the reviewed option was selected. */
  selectionState: SessionPermissionSelectionState
}
/** Choose one option from the exact pending permission. */
export interface ReviewsAnswerParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** The review's key, as the view lists it. Refused with stale_permission when the review waiting under these identities has another. */
  reviewId: string
  /** Pending permission identity. */
  permissionId: string
  /** Exact provider-offered option identity. */
  optionId: string
}
/** Read one range of what a waiting review shows: the UTF-8 JSON of its SessionPermission, from the live owner of the review. A surface reads from 0 until totalBytes, checks the whole is that long, and offers no answer until it has. Refused with stale_permission once the view no longer lists the review. */
export interface ReviewsReadParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The review's key, as the view lists it. */
  reviewId: string
  /** First byte of the range: 0, or less than the review's length. */
  offset: number
  /** Most bytes to answer with. The answer carries fewer only at the end of the review. */
  maxBytes: number
}
/** Read one range of all a waiting question asks: the UTF-8 JSON of its SessionQuestion, from the agent's live invocation. A surface reads from 0 until totalBytes, checks the whole is that long, and offers no answer until it has. Refused with stale_permission once the view no longer lists the question. */
export interface QuestionsReadParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The question's key, as the view lists it. */
  questionSetId: string
  /** First byte of the range: 0, or less than the question's length. */
  offset: number
  /** Most bytes to answer with. The answer carries fewer only at the end of the question. */
  maxBytes: number
}
/** One range of what a waiting review shows. Assemble the ranges, check the whole is totalBytes long, is UTF-8 and is the SessionPermission of the review asked for, then show it. */
export interface ReviewsReadResult {
  /** First byte of this range, as asked. */
  offset: number
  /** Length of the whole review, in UTF-8 bytes. */
  totalBytes: number
  /** The range's bytes, standard base64 with padding: at most maxBytes, and fewer only when the review ends first. */
  data: string
}
/** One range of all a waiting question asks. Assemble the ranges, check the whole is totalBytes long, is UTF-8 and is the SessionQuestion of the question asked for, then show it. */
export interface QuestionsReadResult {
  /** First byte of this range, as asked. */
  offset: number
  /** Length of the whole question, in UTF-8 bytes. */
  totalBytes: number
  /** The range's bytes, standard base64 with padding: at most maxBytes, and fewer only when the question ends first. */
  data: string
}
/** Cancel one permission review with a caller reason. */
export interface ReviewsCancelParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** The review's key, as the view lists it. Refused with stale_permission when the review waiting under these identities has another. */
  reviewId: string
  /** Pending permission identity. */
  permissionId: string
  /** Reason recorded with authenticated caller attribution. */
  reason: string
}
/** Close the live provider context while retaining session history. */
export interface SessionsCloseParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** Archive or unarchive a session: whether sessions.list shows it by default. Nothing is stopped or removed, and a new message unarchives it. */
export interface SessionsArchiveParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** Put a view beside a session, or change what is said of the one there. A plugin puts one of its own there, which must name the place focus in its manifest. A person puts one of Nessa's own there: simulator, with the simulator's id as at. Any other view is answered not_supported. A session has at most 8, and one more is refused plugin_limit_reached. applied is false when it already said the same. Kept in memory: a gateway that starts again has none. */
export interface SessionsSetCompanionParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Which of the plugin's views. */
  view: string
  /** What the page shows, in the plugin's own words. The page is told it in nessa/app-context. */
  at?: string
  /** What it is called, such as a phone's name. */
  title: string
  /** How it is doing now, in a few words. Absent when there is nothing to say. */
  status?: string
  /** How much of what the view lends the session's agent may use. Absent is everything. */
  lends?: CompanionLends
}
/** Take a view away from beside a session. applied is false when it was not there, or showed something else than at. A plugin takes away only its own. */
export interface SessionsRemoveCompanionParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The plugin whose view it is. A plugin leaves it out, since it can name only itself. A person leaves it out for a view of Nessa's own. */
  pluginId?: string
  /** Which view. */
  view: string
  /** Take it away only while this is what it shows. Leave it out to take it away whatever it shows. */
  at?: string
}
/** Rename a session: the title sessions.list and a read show from now on. A later message does not rename it back. applied is false when it already has that title, and for a session nothing was said in, which has no title to change. */
export interface SessionsRenameParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The new title: one line, with no whitespace at either end and no run of more than one whitespace character. Anything else is refused invalid_request; normalize before sending. */
  title: string
}
/** Read what a session's agents asked its owner with ask_owner, and what became of each: the owner's alone, as the ask on a list row is. */
export interface SessionsListDecisionsParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Pause, or resume, auto-pick on one waiting decision: the owner's alone. A paused one waits for the owner however long it takes. */
export interface DecisionsSetAutoPickParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The waiting ask. */
  askId: string
  /** True pauses it, false resumes it, counting from when it was shown. */
  paused: boolean
}
/** Whether it changed: false when the ask is no longer waiting, or was already so. */
export interface DecisionsSetAutoPickResult {
  /** True when the pause or resume was kept. */
  applied: boolean
}
/** A session's decisions asked of the caller, newest first: read from the newest 100 the gateway keeps. Every decision is kept until the session is deleted. */
export interface SessionsListDecisionsResult {
  /** Newest first, by when each was asked. */
  items: OwnerDecision[]
  /** False when the session keeps older decisions than this answer read. */
  complete: boolean
}
/** Delete a session permanently: stop it, ask its agent to delete the agent's own session, record who deleted it, and erase its history, uploads and summary. The artifacts made in it stay unless deleteArtifacts is true. Audit evidence is retained. The identity is never reused: its owner's later commands on it answer session_deleted, except deleting it again, and anyone else is told session_not_found. A repeat of the deciding request — the same principal, surface and requestId — is answered applied true, any other delete by its owner applied false, and the deciding request asked again with another deleteArtifacts is refused request_reused; either repeat first carries on an erasure that has not finished. session_erase_incomplete and audit_unavailable mean the session is deleted and its erasure did not finish; deleting again, and each gateway start, tries again. Any other error from a delete means only that it is not known whether the session was deleted: list it, or delete again. */
export interface SessionsDeleteParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether the artifacts of the session's owner that no other session shows are deleted with it. Absent is false: they stay in the Library. */
  deleteArtifacts?: boolean
}
/** One capability a session grant may include. read: list, read and follow the session's records. comment: leave notes with sessions.addNote and ask where its own note stands with sessions.getNote. drive: start, steer and stop turns, answer or cancel their permission requests, answer their questions and look up those commands' receipts (sessions.send, steer, stop, answer, answerQuestion, cancel, receipt), with text only and under the grant's constraints. The only sets are read; read and comment; and read, comment and drive. Comment and drive are refused for a gateway principal. No capability deletes, archives, exports, re-shares or changes the model: those stay the owner's. */
export const SessionCapability = {
  Read: "read",
  Comment: "comment",
  Drive: "drive",
} as const
export type SessionCapability = (typeof SessionCapability)[keyof typeof SessionCapability]
/** A named tool policy. read_only_tools: only tools that read. no_shell: every tool except shell commands. ask_everything: every tool, each one asked for. all: every tool, asked as the session's approval mode asks. */
export const SessionToolPreset = {
  ReadOnlyTools: "read_only_tools",
  NoShell: "no_shell",
  AskEverything: "ask_everything",
  All: "all",
} as const
export type SessionToolPreset = (typeof SessionToolPreset)[keyof typeof SessionToolPreset]
/** The tool policy a drive grant's turns run under: either preset alone, or allow and deny together. Allow and deny each hold at most 16 patterns, and at least one of the two holds one (both empty is refused); each pattern is 1 to 48 UTF-8 bytes with no surrounding whitespace and no control character; anything else is refused invalid_request. A pattern's * matches any run of characters and every other character is itself; a pattern matches a tool's name as the agent or the gateway names it (Read, read, run), and a deny wins over an allow. Every tool call a drive turn's agent asks permission for, and the gateway's own run, artifacts_publish and artifacts_fetch, is checked against the policy at the revision the turn was admitted under; a refused call is answered as refused and the turn goes on. One thing a policy does not limit: what the agent does in the ask approval mode without asking (Claude reads files; Codex runs commands in its read-only, offline sandbox), so a deny pattern naming a read tool does not stop those reads. */
export interface SessionToolPolicy {
  /** A named policy. Present alone, without allow or deny. */
  preset?: SessionToolPreset
  /** Tools the holder's turns may call. Present with deny, without preset. */
  allow?: string[]
  /** Tools the holder's turns may never call. Present with allow, without preset. */
  deny?: string[]
}
/** Grant (grants.set) one paired device or peer gateway a capability set on one of the caller's sessions, or change the capabilities and constraints it already holds there. Nothing is granted by default or by list: a paired party sees only the sessions granted to it, one grant per session, and an ungranted one is not listed, not readable and cannot be followed. The only sets are read; read and comment; and read, comment and drive. drive needs a policy and the others take none, and either mistake is refused invalid_request. Comment and drive are written only when Cedar permits grant.comment and grant.drive for the target principal. A denial writes nothing and is refused capabilities_refused; details.policies are the Cedar policy ids, empty when no permit matched. The share does not decide by the principal's kind. A grant is refused device_not_paired unless the credential is an active paired device or peer gateway of the session's owner that holds sessions.get (an environment's credential never does), and session_deleted on a deleted session. The result names the grant's revision, the grant epoch, once the share is made; applied is false when nothing changed: granting the capabilities and constraints already held, whose epoch is kept. With ifRevision, a grant that is no longer at that epoch (changed or revoked since) is refused revision_moved, and nothing is changed. A session holds at most 64 grants, and at most 8 drive grants; one more is refused invalid_request. A retried requestId answers what it answered the first time, its policyRevision included, before ifRevision is compared, so a share retried after a later unshare grants nothing; the same requestId naming another device, another capability set or policy, or the other change is refused invalid_request. A retried share is checked like a new one first, so once the session is deleted or the device unpaired it is refused session_deleted or device_not_paired and changes nothing. */
export interface GrantsSetParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The paired device's credential, as credentials.list names it. */
  credentialId: string
  /** The capabilities to grant, in any order. read; or read and comment; or read, comment and drive. */
  capabilities: SessionCapability[]
  /** The constraints: the tool policy. Present exactly when capabilities includes drive. */
  policy?: SessionToolPolicy
  /** The revision of the grant this change was made from, as grants.list or an earlier share's result named it. When given, the change is made only while the device's grant is still at that revision, decided in the same transaction that writes it; otherwise it is refused revision_moved and nothing is changed. 0 names no grant held (revisions start at 1): a first grant built on a list without one is refused once another lands. Absent, the change is made whatever the device holds. */
  ifRevision?: number
}
/** Revoke (grants.revoke) one paired party's grant on one of the caller's sessions, whatever its capabilities. A revoke needs only ownership, so it works on a deleted session and for a party since unpaired. Revoking ends the party's next read; a read already admitted may finish. applied is false when no grant was held. Either way the party holds no grant afterwards, so the result names no revision: the revoked grant's row is gone, and a later grant takes an epoch of its own. With ifRevision, a grant that is no longer at that epoch (changed or revoked since) is refused revision_moved, and nothing is changed. A retried requestId answers what it answered the first time; the same requestId naming another device or the other change is refused invalid_request. */
export interface GrantsRevokeParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The paired device's credential, as credentials.list names it. */
  credentialId: string
  /** The revision of the grant this change was made from, as grants.list or an earlier share's result named it. When given, the change is made only while the device's grant is still at that revision, decided in the same transaction that writes it; otherwise it is refused revision_moved and nothing is changed. 0 names no grant held (revisions start at 1): a first grant built on a list without one is refused once another lands. Absent, the change is made whatever the device holds. */
  ifRevision?: number
}
/** Where a grants.list page resumes: the last grant the previous page returned. The next page is the grants after it in oldest-first order, grantedAtMs then credentialId. */
export interface SessionSharesCursor {
  /** When that grant was made, Unix milliseconds, as the previous page listed it. */
  grantedAtMs: number
  /** The paired device's credential, as the previous page listed it. */
  credentialId: string
}
/** One page of the grants on one of the caller's sessions, oldest first. The first page names no cursor. A later page echoes the cursor the previous page returned, and is the grants after that one. */
export interface GrantsListParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Absent on the first page. Later pages echo the cursor the previous page returned. */
  after?: SessionSharesCursor
  /** How many grants this page may hold, from 1 through the published page size. A page of that many grants, each at its largest, fits one frame. */
  limit: number
}
/** One grant on a session. */
export interface SessionShare {
  /** The paired device's credential, as credentials.list names it. */
  credentialId: string
  /** What the grant allows: read; or read and comment; or read, comment and drive. */
  capabilities: SessionCapability[]
  /** The constraints. Present exactly when capabilities includes drive. */
  policy?: SessionToolPolicy
  /** The grant epoch. Moves each time the owner changes this grant's capabilities or constraints, and never otherwise. A drive turn is checked at the epoch it was admitted under. */
  revision: number
  /** When the grant was made, Unix milliseconds. */
  grantedAtMs: number
}
/** One page of grants.list: this page's grants, oldest first, the session's catalogue revision when they were read, and a cursor when further grants remain. A later page belongs to the same read only when it names the same revision. A session holds at most 64 grants; one page holds at most its page size. */
export interface GrantsListResult {
  /** This page's grants, oldest first, at most the page size asked for. A session's grants may take more than one page. */
  items: SessionShare[]
  /** The session's catalogue revision when this page was read, with its grants. A grant or a revoke moves it; a change of capabilities or constraints does not. A later page belongs to the same read only when it names this revision. */
  changeRevision: number
  /** Present when further grants remain after this page. Absent when this page finishes the list. The next page echoes it. */
  next?: SessionSharesCursor
}
/** Result of grants.set: whether it changed anything, and the grant's policy revision once it was made. */
export interface GrantsSetResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether the capabilities or constraints changed. False when the grant already held them. */
  applied: boolean
  /** The grant's revision once this share was made: the new revision when applied, the one it kept when not. A retry answers the revision its first answer named. The ifRevision a later change to this grant names. */
  revision: number
}
/** Stable acknowledgement of one submitted input. */
export interface SessionReceipt {
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** Accepted or recovered submission state. */
  disposition: SessionDisposition
}
/** Acknowledgement for a control action. */
export interface SessionMutationResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether the requested change was applied or already acknowledged. */
  applied: boolean
}
/** Atomically replace the complete waiting order. All current waiting execution IDs must appear once; steering retains priority over ordinary queued input. */
export interface SessionsReorderTurnsParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Identity of this deliberate control action; an uncertain acknowledgement requires a fresh read, not replay. */
  requestId: string
  /** Exact desired full waiting order, including steering inputs. Running invocations are excluded. */
  turnIds: string[]
}
/** Applied or unchanged order, or a rejected stale queue/steering-priority conflict. Rejections leave the queue unchanged. */
export const SessionReorderOutcome = {
  Applied: "applied",
  Unchanged: "unchanged",
  QueueChanged: "queue_changed",
  PriorityConflict: "priority_conflict",
} as const
export type SessionReorderOutcome =
  (typeof SessionReorderOutcome)[keyof typeof SessionReorderOutcome]
/** Acknowledgement of one atomic queue reorder control. */
export interface SessionsReorderTurnsResult {
  /** Identity of this deliberate control action; an uncertain acknowledgement requires a fresh read, not replay. */
  requestId: string
  /** Whether the whole requested order was accepted. */
  outcome: SessionReorderOutcome
}
/** The session's latest lease as its records fold. A lease is the recorded permission for one environment to run this session's agent with named limits; every run of the agent has one. A lease this gateway cannot read is shown as unreadable with nothing else claimed about it. */
export interface SessionLease {
  /** live: the agent may run. ending: an end was decided and cleanup is awaited. ended: cleanup was confirmed. interrupted: cleanup was not confirmed within its deadline, so the agent's environment is not known to be released. refused: no lease was granted and nothing ran; refusal says why. unreadable: a record of this lease is of a kind this gateway cannot read. */
  state: "live" | "ending" | "ended" | "interrupted" | "refused" | "unreadable"
  /** Which issuance of this session's leases this is, counting refused ones; absent when not known. */
  revision?: number
  /** Where the agent runs. here: the gateway's own machine, the only place this build grants a lease (ADR 1417). ssh and peer are leases an older build granted on another computer, an SSH host or a paired machine, and are read only in a lease's history. org_sandbox: the team chat's own sandbox in its organization's cloud (ADR 1705); one lease is one turn there. */
  environment?: "here" | "ssh" | "peer" | "boat" | "org_sandbox"
  /** The machine the agent runs on: for ssh, the OpenSSH destination as config.json names it; for peer, `peer:` and the paired environment's device key in lowercase hex. Present exactly when environment is ssh or peer. */
  host?: string
  /** The sandbox granted, or for a refused lease the one asked for. harness_default: whatever the agent's harness encloses by default, configured by nothing Nessa sets, and nothing more. none: nothing encloses what runs beyond the account the environment runs as. */
  sandbox?: "harness_default" | "none"
  /** Why the lease is ending or ended: the first cause recorded. revoked: the grant it ran under was withdrawn, including this gateway's enablement of the launch its agent was started for (the agent was retired, disabled, or enabled for a changed launch), which ends the agent once idle. lost: the environment no longer held it, for example because the gateway started again or the connection to it was lost. idle: the agent sat idle with nobody following the session, past limits.agentIdleSeconds, and the gateway stopped it; the session stays open and the next message starts the agent again, resuming its provider session. */
  cause?: "stopped" | "closed" | "revoked" | "expired" | "lost" | "idle"
  /** What the environment reported releasing, once it has: confirmed, released cooperatively; forced, released by forced termination; not_held, the environment holds nothing for the lease, though whether something started under it before the environment last started outlived it is not known. On an interrupted lease this is the evidence that arrived after its deadline. */
  cleanup?: "confirmed" | "forced" | "not_held"
  /** Why the lease was refused. sandbox_unavailable: the sandbox asked for is not one both the agent's binding and the environment can enforce. environment_unreachable: the environment could not be reached, or did not answer in time. environment_version_mismatch: the copy of this build the environment holds, where the gateway installs it, speaks another lease protocol, so nothing was sent to it. environment_busy: the environment is serving another connection, or the organization's paired environments already run as many agent leases or commands as config.json limits.organizationLeases and limits.organizationCommands allow. agent_unavailable: the environment cannot run this session's agent. environment_platform_unsupported: the environment had no copy of this build, and runs on a system or processor this build has no copy for (its own executable, or the release build of it for that platform), so nothing was installed or sent. environment_install_failed: the environment had no copy of this build, and installing one failed: the release build for its platform could not be downloaded or was not the one pinned, or what arrived did not match what was sent, did not run there, or could not be stored; nothing was sent. */
  refusal?:
    | "sandbox_unavailable"
    | "environment_unreachable"
    | "environment_version_mismatch"
    | "environment_busy"
    | "agent_unavailable"
    | "environment_platform_unsupported"
    | "environment_install_failed"
  /** Events that arrived after the lease ended and were dropped rather than applied. */
  droppedEvents: number
  /** Commands the agent started under this lease that have not yet ended; absent when none. Present only on a live or ending lease. */
  commands?: number
}
/** Runtime configuration selected by the gateway composition for this session. */
export interface SessionRuntime {
  /** Configured model identifier. */
  model: string
  /** Configured agent provider name. */
  provider: string
  /** Working directory on the gateway host, not the client filesystem. */
  workspace: string
  /** Session agent identity. */
  agent: string
  /** Catalog display name. */
  modelName: string
  /** Catalog context-window ceiling. */
  contextWindowTokens: number
  /** Catalog reasoning capability. */
  reasoning: boolean
}
/** Which local decision a notice records. review is a declined review. hook is a permission-review hook that stopped the turn or closed the session. deadline is a deadline that settled its review. The three may share one decimal id. */
export const SessionNoticeKind = {
  Review: "review",
  Hook: "hook",
  Deadline: "deadline",
} as const
export type SessionNoticeKind = (typeof SessionNoticeKind)[keyof typeof SessionNoticeKind]
/** One ordered observation fragment in a bounded execution projection; offsets may have gaps. */
export interface SessionPart {
  /** Zero-based SDK observation offset within the owning execution, used to preserve order. */
  offset: number
  /** Text, exposed thought content, a tool call, or a Nessa-owned runtime notice. A tool call is one part however many updates it has, at its first update's offset; its current state is its entry in tools. */
  kind: "text" | "thought" | "tool" | "local_notice"
  /** Exact text for text, thought, or local notice observations; empty for a tool call. Adjacent streamed chunks of one kind are joined into one part, so its only bound is the frame's. */
  text: string
  /** The tool call's identity, which names its entry in tools; empty otherwise. */
  toolId: string
  /** Decimal identity of a local notice; empty otherwise. A review notice uses the declined-review id. A hook notice and a deadline notice use the permission id. Those identities are independent, so one decimal may name each of them; noticeKind says which decision it is. */
  noticeId: string
  /** Which local decision this notice is. Absent on every part that is not a local notice. */
  noticeKind?: SessionNoticeKind
  /** Opaque provider message identity; only fragments with the same identity may be combined. */
  messageId?: string
}
/** What a review asks the person to allow: running a tool (tool) — the agent's tool call, or a tool an MCP App asked to call on its own server — or an MCP App sending one message in the session as them (message; mcpApps.sendMessage, where toolName is the app's own tool and argumentsJson is {"text": …}, the message exactly as it would be sent). The agent's reviews are always tool. */
export const SessionPermissionAsk = { Tool: "tool", Message: "message" } as const
export type SessionPermissionAsk =
  (typeof SessionPermissionAsk)[keyof typeof SessionPermissionAsk]
/** What a browser review asks. site is the site a remembered allow would cover, exactly as the gateway saves it. sites lists, for browser_tabs, the sites whose tabs the agent would see. tab and document name the tab and the page the step is checked against. url is the page browser_navigate would open, without query or fragment. steps are browser_act's steps in order. */
export interface SessionBrowserAsk {
  /** The browser tool asked for. */
  tool: SessionBrowserTool
  /** The site a remembered allow would cover. */
  site?: string
  /** For browser_tabs: the sites whose tabs would be shown. */
  sites?: string[]
  /** The tab the step is about. */
  tab?: string
  /** The page the step is checked against. */
  document?: string
  /** For browser_navigate and browser_act: the effect's request id, under which the host keeps what the card showed. */
  request?: string
  /** For browser_navigate: the page to open, without query or fragment. */
  url?: string
  /** For browser_act: the steps, in order. */
  steps?: SessionBrowserStep[]
  /** For browser_read, browser_screenshot and browser_tabs: the tabs the agent would be shown, as the gateway's tab listing gives them. */
  tabs?: SessionBrowserTab[]
  /** Tabs the agent would also be shown that tabs leaves out. */
  tabsOmitted?: number
}
/** One tab a browser card shows: its cleaned title, at most 120 characters, and its site. */
export interface SessionBrowserTab {
  /** The tab's cleaned title, clipped. */
  title: string
  /** The tab's site. */
  site: string
}
/** One of Nessa's browser tools. */
export const SessionBrowserTool = {
  BrowserTabs: "browser_tabs",
  BrowserRead: "browser_read",
  BrowserScreenshot: "browser_screenshot",
  BrowserNavigate: "browser_navigate",
  BrowserAct: "browser_act",
} as const
export type SessionBrowserTool =
  (typeof SessionBrowserTool)[keyof typeof SessionBrowserTool]
/** One browser_act step. element is the element number from the agent's last read. text is what would be typed or chosen, at most 120 characters, omitted counting the characters left out. key is the key a press sends. deltaY is a scroll's pixels, positive down. */
export interface SessionBrowserStep {
  /** What the step does. */
  kind: SessionBrowserStepKind
  /** The element number from the last read. */
  element?: number
  /** What would be typed or chosen, clipped. */
  text?: string
  /** Characters of text left out. */
  omitted?: number
  /** The key a press sends. */
  key?: string
  /** A scroll's pixels, positive down. */
  deltaY?: number
}
/** What a browser_act step does. */
export const SessionBrowserStepKind = {
  Click: "click",
  Type: "type",
  Press: "press",
  Scroll: "scroll",
  Select: "select",
  WaitForLoad: "waitForLoad",
} as const
export type SessionBrowserStepKind =
  (typeof SessionBrowserStepKind)[keyof typeof SessionBrowserStepKind]
/** Who asked for a review: the session's agent (harness), or an MCP App (app), asking to call a tool of its own server or to send a message as the person (ask). The agent's approval mode never applies to an app's review. */
export const SessionPermissionOriginKind = {
  Harness: "harness",
  McpApp: "mcpApp",
} as const
export type SessionPermissionOriginKind =
  (typeof SessionPermissionOriginKind)[keyof typeof SessionPermissionOriginKind]
/** Who asked for this review. For harness, the review's turnId and toolId are the agent's tool call being reviewed. For mcpApp, they are the app's identity — the tool call whose UI it is, which has normally finished — and server and tool name the tool the app asked to call, or for a message (ask: message) the app's own server and tool (required for mcpApp, absent for harness). A harness review is shown only while its execution runs; an app review while the app waits on it, whatever its tool call's state. Answer either kind with reviews.answer or reviews.cancel. */
export interface SessionPermissionOrigin {
  /** Who asked. */
  kind: SessionPermissionOriginKind
  /** For mcpApp: the app's server, on which the tool would be called. */
  server?: string
  /** For mcpApp: the tool the app asked to call, the review's toolName. */
  tool?: string
}
/** An MCP App, by the tool call whose UI it is, in its session. The gateway checks it is an MCP call of the server the request names, and that its result carried a resourceUri. It is not authenticated beyond the caller's credential: the call is recorded as the app's, on the person's behalf. instanceId names which mount of it is asking. */
export interface McpAppReference {
  /** The execution the app's tool call belongs to. */
  turnId: string
  /** The app's tool call. */
  toolId: string
  /** The host's own UUID for this mount of the app. One tool call can be mounted more than once (inline, in a pane) and again after it was torn down; reviews and tickets are kept per mount, and mcpApps.release releases only that one. Policy and audit name the app by turnId and toolId. */
  instanceId: string
}
/** The host tore an app's mount down (mcpApps.release): every review that mount has open is withdrawn and its waiting call answered mcp_cancelled, and every resource ticket issued to it is released. Releasing a mount with nothing open succeeds too. Answered with SessionMutationResult. It travels on the control lane, never the app lane, so held calls can never stop an app being released. */
export interface McpAppsReleaseParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The mount torn down. */
  mountId: McpAppReference
}
/** An MCP App sends a message into its session (mcpApps.sendMessage, MCP Apps ui/message): the person's turn, written by the app on their behalf and shown in the transcript as the app's (SessionMessage.mcpApp). Every message waits for the person's approval in the session's permissions, origin {kind: app}, answered with reviews.answer or reviews.cancel whatever the approval mode. Refused turn_running while a turn runs or input waits, so it is never queued behind the person's own; any other refusal of the message is its own session code. The same requestId again, from the same mount, is the same turn: one the agent has already is not asked again, and the agent settles it, the same text answering the first delivery and other text request_reused; one sent again while the first is still in review or being sent is refused busy. It travels on the app lane. */
export interface McpAppsSendMessageParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app sending it. */
  mountId: McpAppReference
  /** The MCP server's configured name: the app's own server. Any other is refused mcp_server_mismatch. */
  server: string
  /** The message, as text: at most 8192 UTF-8 bytes, what sessions.send takes (invalid_request past it, refused before anything is recorded), and not empty (invalid_request, refused before anything is recorded). Blank text, whitespace only, is invalid_request too, refused on record by the session. Past the session's own input bound, which is never larger, it is refused mcp_request_too_large. It is shown whole in its review, which must fit the 16 000 bytes an app's review may take of the view, encoded; text heavy in quotes or control characters can be past that while within 8192 bytes (mcp_request_too_large, and no review is opened). */
  text: string
}
/** The session's agent took the message. */
export interface McpAppsSendMessageResult {
  /** The turn the message became, as the transcript names it. */
  turnId: string
}
/** An MCP App gives the model context (mcpApps.setModelContext, MCP Apps ui/update-model-context), in place of what this mount gave before; an update with neither text nor structuredContentJson, or with only an empty text, clears it. It is held for the mount until the next message admitted into the session while nothing runs and no input waits, the person's or an app's, carries it ahead of what the message says; it is not shown in the transcript. That message takes it as it is read, and it is held no longer. If the message is then refused, it is lost, recorded as dropped not_sent; if its turn fails, it is lost; either way the app may give it again. A message queued behind a running turn, or steered into one, carries none and leaves it held. A release of the mount (mcpApps.release) or the end of the session's opening drops it unsent while it is still held. A session's updates are taken one at a time, each recorded before it is held. Each part takes at most 8192 UTF-8 bytes (invalid_request past it, refused before anything is recorded), and text and structured content together at most 8192 (mcp_request_too_large past it); at most 4 mounts of a session hold a context at once (busy for another). Answered with SessionMutationResult. It travels on the app lane. */
export interface McpAppsSetModelContextParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app giving it. */
  mountId: McpAppReference
  /** The MCP server's configured name: the app's own server. Any other is refused mcp_server_mismatch. */
  server: string
  /** The context as text: at most 8192 UTF-8 bytes (invalid_request past it). Empty is none. */
  text?: string
  /** The context's structured content: one JSON object, encoded (invalid_request if it is not one, or past 8192 UTF-8 bytes), held exactly as given. Absent is none. */
  structuredContentJson?: string
}
/** An MCP App calls a tool of its own server (mcpApps.callTool). Allowed only for a tool its session's own agent session last listed with visibility including app. A tool that is destructive — readOnlyHint is not true and destructiveHint is not false, so a tool with no annotations is — first waits for the person's approval in the session's permissions, whatever the approval mode; the call is answered when they answer, when the review expires (x-mcpAppCallTiming.reviewDeadlineMs), or when it is withdrawn. App calls travel on a lane of their own, 4 at once per socket, at most 3 of them from one mount, so one app's waiting reviews cannot take the lane; past either they are refused busy. */
export interface McpAppsCallToolParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app asking. */
  mountId: McpAppReference
  /** The MCP server's configured name: the app's own server. A call naming any other is refused mcp_server_mismatch. */
  server: string
  /** The tool to call on that server. */
  tool: string
  /** The tool's arguments: one JSON object, encoded, at most 32 KiB (mcp_request_too_large past it, invalid_request if it is not an object), sent as parsed — re-encoded, a duplicate key's last value kept — and shown so in a destructive tool's review, which may take at most 16 000 bytes of the view (mcp_request_too_large past it). Absent is none. */
  argumentsJson?: string
}
/** The tool's answer. */
export interface McpAppsCallToolResult {
  /** The MCP CallToolResult the server answered — content, structuredContent, isError, _meta — re-encoded as one JSON object, at most 56 KiB measured as the JSON string this field is (past it, the call is refused mcp_result_too_large instead). isError true is a result for the app, not a refusal. */
  resultJson: string
}
/** An MCP App reads a resource of its own server (mcpApps.getResource). The gateway reads it once, holds those bytes, and answers what they are and a ticket that serves exactly them over HTTP (GET /mcp-resources, the ticket in the x-nessa-resource-ticket header): the bytes never travel on the socket. App calls share their own lane, as mcpApps.callTool's. */
export interface McpAppsGetResourceParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app asking. */
  mountId: McpAppReference
  /** The MCP server's configured name: the app's own server. A call naming any other is refused mcp_server_mismatch. */
  server: string
  /** The resource's URI on that server. */
  uri: string
}
/** The CSP the app asked for (_meta.ui.csp): origins only, each list at most 64 of at most 512 bytes. No network when empty. */
export interface McpUiCsp {
  /** connect-src origins. */
  connectDomains: string[]
  /** Origins for scripts, styles, images, fonts and media. */
  resourceDomains: string[]
  /** frame-src origins. */
  frameDomains: string[]
  /** base-uri origins. */
  baseUriDomains: string[]
}
/** What the app asked of the host (_meta.ui.permissions). Each is true only when asked for as {} or true; nothing else is ever granted. */
export interface McpUiPermissions {
  /** Asked for camera. */
  camera: boolean
  /** Asked for microphone. */
  microphone: boolean
  /** Asked for geolocation. */
  geolocation: boolean
  /** Asked for clipboardWrite. */
  clipboardWrite: boolean
}
/** What the gateway read, and the ticket for its bytes. The host fetches GET /mcp-resources with the ticket in the x-nessa-resource-ticket header — never in a URL — checks the bytes' SHA-256 against sha256 before rendering, and treats a mismatch as a failure to load. */
export interface McpAppsGetResourceResult {
  /** The resource read. */
  uri: string
  /** An MCP App's HTML; any other resource is refused mcp_app_unknown. */
  mediaType: "text/html;profile=mcp-app"
  /** The bytes' length: at most 4 MiB. */
  size: number
  /** Lowercase hex SHA-256 of exactly the bytes the ticket serves. */
  sha256: string
  /** Single use, 256 random bits (base64url), valid for expiresInMs, bound to the session and the app. It is the whole authority to fetch the bytes, as an upload ticket is: keep it out of URLs and logs. */
  ticket: string
  /** How long the ticket can be redeemed. */
  expiresInMs: 60000
  /** The CSP the app asked for. */
  csp: McpUiCsp
  /** What the app asked of the host. */
  permissions: McpUiPermissions
  /** The dedicated origin the app asked for, when it did. */
  domain?: string
  /** Whether the app asked for a border, when it said. */
  prefersBorder?: boolean
}
/** The server's own JSON-RPC error, attached to a refusal coded mcp_remote_error, or mcp_server_remote_error from mcpServers.check. */
export interface McpRemoteErrorDetails {
  /** The JSON-RPC error code. */
  code: number
  /** The server's message, at most 512 characters, control characters as spaces. */
  message: string
}
/** How a configured MCP server is reached. stdio: the gateway starts it as a local process and speaks MCP over its standard input and output. remote: the gateway connects to an HTTP endpoint. A remote entry has id and url, and no command, args, or env. */
export const McpServerKind = { Stdio: "stdio", Remote: "remote" } as const
export type McpServerKind = (typeof McpServerKind)[keyof typeof McpServerKind]
/** One server as config.json stores it now, which mcpServers.list reads: the stored file, not the live set. A hand edit to the file is listed at once and reaches the live set, and new sessions, at the next save or remove or the next start. Variable values never leave the gateway; only their names are listed. A stdio entry includes command, args and envNames. A remote entry includes id and url, and none of those three. */
export interface McpServerListEntry {
  /** How the server is reached. */
  kind: McpServerKind
  /** The server's name, unique among the configured servers. */
  name: string
  /** The absolute path of the executable the gateway starts. */
  command?: string
  /** The arguments it is started with, in order. */
  args?: string[]
  /** The names of the variables it is given over the gateway's own, sorted by name. Never their values. */
  envNames?: string[]
  /** Whether it is stored turned on. A server saved on is given to new sessions from that save; one turned on by hand in the file, from the next save or remove or the next start. A server turned off stays stored, and can be inspected. */
  enabled: boolean
  /** Nessa's own server: listed, never saved or removed through these methods. */
  managed: boolean
  /** The remote server's durable id. Present exactly when kind is remote. A rename does not change it. A save cannot choose it. */
  mcpServerId?: string
  /** The remote endpoint. Present exactly when kind is remote. */
  url?: string
  /** Redacted authorization facts for a remote server. Absent for stdio, and for a remote with no record yet. Never a token. */
  authorization?: McpServerAuthorization
}
/** Where a remote server's authorization stands. unauthenticated: the endpoint accepted a probe with no credentials. consent_needed: a person must authorize, or discovery has not finished. pending_consent: a consent URL is outstanding. ready: a usable token is stored. scope_required: the last call was refused for scope and was not retried. authorization_incomplete: an exchange or refresh was not settled. revoking: revoke is in progress. revocation_incomplete: local cleanup or its evidence did not finish. */
export const McpAuthorizationPhase = {
  Unauthenticated: "unauthenticated",
  ConsentNeeded: "consent_needed",
  PendingConsent: "pending_consent",
  Ready: "ready",
  ScopeRequired: "scope_required",
  AuthorizationIncomplete: "authorization_incomplete",
  Revoking: "revoking",
  RevocationIncomplete: "revocation_incomplete",
} as const
export type McpAuthorizationPhase =
  (typeof McpAuthorizationPhase)[keyof typeof McpAuthorizationPhase]
/** What the authorization server did with a revocation. acknowledged: its revocation endpoint answered success. unsupported: it advertised no revocation endpoint. unconfirmed: the call was sent and the answer was not retained, or it failed. */
export const McpRemoteObservation = {
  Acknowledged: "acknowledged",
  Unsupported: "unsupported",
  Unconfirmed: "unconfirmed",
} as const
export type McpRemoteObservation =
  (typeof McpRemoteObservation)[keyof typeof McpRemoteObservation]
/** Redacted authorization facts mcpServers.list may attach to a remote server. No token, refresh secret, or authorization code is included. */
export interface McpServerAuthorization {
  /** Where authorization stands. */
  phase: McpAuthorizationPhase
  /** The token generation. A refresh that published a replacement increments it. */
  generation: number
  /** Whether the stored access token is past its expiry or was marked unavailable. */
  tokenExpired: boolean
  /** Whether a refresh is in flight, or the last refresh was not settled. */
  refreshFailing: boolean
  /** Whether the last call was refused for scope. The call was not retried. */
  scopeRequired: boolean
  /** The last revocation's remote observation, when a revoke has been asked. */
  remoteObservation?: McpRemoteObservation
  /** The domain-set digest a person acknowledged for this server, when one has been. */
  domainsDigest?: string
}
/** Wire input for mcpServers.authorize: begin consent for the remote server id at the listed revision. A stdio server cannot be authorized. Status and list reads do not open a browser; this method returns a consent URL when one is required. */
export interface McpServersAuthorizeParams {
  /** The revision the caller last listed. */
  ifRevision: string
  /** The remote server's durable id. */
  mcpServerId: string
}
/** Result of mcpServers.authorize. No token is included. pending_consent carries the URL the host opens and the deadline of that attempt. ready means a token is already usable. not_required means the endpoint accepted a probe with no credentials. */
export interface McpServersAuthorizeResult {
  /** What authorize settled to. */
  status: "not_required" | "pending_consent" | "ready"
  /** The consent attempt, present for pending_consent. */
  attemptId?: string
  /** The authorization URL, present for pending_consent. It carries no code verifier. */
  consentUrl?: string
  /** When the consent attempt expires, as milliseconds since the Unix epoch. Present for pending_consent. */
  deadlineMs?: number
  /** The token generation, present for ready. */
  generation?: number
}
/** The apps the person always allows (plugins.listTrusted): every MCP server whose app was answered "Always allow this app", in name order. An app listed here sends messages as the person without a review. */
export interface PluginsListTrustedResult {
  items: string[]
}
/** Stop always allowing one app (plugins.revokeTrust): its next message is reviewed again. */
export interface PluginsRevokeTrustParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The MCP server whose app it is, by its configured name. */
  server: string
}
/** What plugins.revokeTrust did. applied is false when the app was not always allowed. */
export interface PluginsRevokeTrustResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  applied: boolean
}
/** One file of a static app package, as the manifest declares it. */
export interface PluginPackageAsset {
  /** The file's path inside the package, exactly as the manifest declares it. */
  path: string
  /** The file's bytes, standard base64 with padding. */
  bytes: string
}
/** An app package: its manifest and every file it declares. Up to 2 MiB of decoded bytes and 8 files. Up to 44 KiB it travels inline; a larger one travels as an PluginTransfer holding this object's JSON. Holding a package grants nothing. */
export interface PluginPackage {
  /** The manifest's exact JSON bytes, standard base64 with padding. */
  manifest: string
  /** Every file the manifest declares, each once. */
  assets: PluginPackageAsset[]
}
/** A place inside Nessa a view can be shown: the sidebar's top row, a pane beside chats and terminals, a new tab in the app's own place, instead of Nessa's, or large, with the session it stands beside at its side (sessions.setCompanion). */
export const PluginViewPlace = {
  Sidebar: "sidebar",
  Pane: "pane",
  NewTab: "newTab",
  Focus: "focus",
} as const
export type PluginViewPlace = (typeof PluginViewPlace)[keyof typeof PluginViewPlace]
/** Where a view asks to open among the panes: in the focused pane's place, or beside it where there is room. */
export const PluginViewOpens = { Here: "here", Beside: "beside" } as const
export type PluginViewOpens = (typeof PluginViewOpens)[keyof typeof PluginViewOpens]
/** One page an app shows inside Nessa. A place is a request: the person decides where it goes. */
export interface PluginView {
  /** The view's name within its app, which the page is told. main for an app that declares no views. */
  id: string
  /** What Nessa calls the view. Absent for an app that declares no views, which goes by the app's name. */
  title?: string
  /** Where the view can be shown, the preferred place first. */
  places: PluginViewPlace[]
  /** Where the view asks to open among the panes. */
  opens: PluginViewOpens
}
/** Something a person can do to a thing in Nessa that an app adds. Nessa draws it. Picking it opens the view, whose page is told which thing. It allows the app nothing. */
export interface PluginCommand {
  /** The command's name within its app, which the page is told. */
  id: string
  /** What Nessa calls the command, under the app's name. */
  title: string
  /** The kinds of thing the command is for, as the reference the page is told names it. */
  on: ReferenceKind[]
  /** The app's view that opens, one a pane can show. */
  view: string
}
/** Something an app lends to the agent of a chat its view stands beside. */
export interface PluginTool {
  /** The tool's name within its app, by which the agent uses it. */
  name: string
  /** What the tool does, as the app says it to the person and the agent. */
  description: string
}
/** What the gateway's package verifier found in a package: the facts a person reviews before installing it. Not evidence of who made it. */
export interface PluginReview {
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** The version label the package declares. */
  packageVersion: string
  /** The HTML file the app opens on. */
  entrypoint: string
  /** How many files the package holds. */
  assetCount: number
  /** Lowercase hex SHA-256 of the package's exact manifest bytes. The manifest declares every asset's size and digest, so this names the whole package. */
  digest: string
  /** What the app asks to do in Nessa, in a fixed order. Empty for an app that asks for nothing. Installing the app approves exactly these: plugins.issueCredential issues a credential that holds them and nothing else. */
  requestedCapabilities: PluginRight[]
  /** The program a dynamic app runs on this computer while it is open. Absent for a static app, which runs no program. */
  server?: PluginServer
  /** What the app asks for on this computer, in a fixed order: running its own program (a dynamic app always asks), notifications, a tray item. Asking grants nothing; the setup sheet asks the person once. */
  desktop: PluginDesktopRequest[]
  /** Who vouches for this version, as the gateway decides it. A blocked version can't be set up. */
  trust: PluginTrust
  /** The domain the package says it comes from. Absent for a package that names none, which is a local app. */
  source?: PluginSource
  /** The pages the app shows inside Nessa and where it asks for each. At most one asks for the sidebar; the setup sheet shows that and accepting pins the app. Empty for a dynamic app, which opens in a window of its own. */
  views: PluginView[]
  /** What the agent of a chat can use while the app's view stands beside that chat, each a call the app makes with its own rights. Empty for an app that lends none. */
  tools: PluginTool[]
}
/** A dynamic app's own program. The app runs it with the runtime it names, as the person, while the app is open, and it reaches Nessa only with the app's own credential. */
export interface PluginServer {
  /** The package's script the runtime starts. */
  entry: string
  /** The runtime that starts it. */
  runtime: PluginServerRuntime
}
/** Who vouches for an app version: made by Nessa, approved by the person's team, a local app nobody checked, or blocked by the team. */
export const PluginTrust = {
  Nessa: "nessa",
  Team: "team",
  Local: "local",
  Blocked: "blocked",
} as const
export type PluginTrust = (typeof PluginTrust)[keyof typeof PluginTrust]
/** Something an app asks for on this computer: running its own program, notifications, or a tray item. */
export const PluginDesktopRequest = {
  LocalCode: "localCode",
  Notifications: "notifications",
  Tray: "tray",
} as const
export type PluginDesktopRequest =
  (typeof PluginDesktopRequest)[keyof typeof PluginDesktopRequest]
/** What runs a dynamic app's program: Node.js or Bun, as installed on this computer. */
export const PluginServerRuntime = { Node: "node", Bun: "bun" } as const
export type PluginServerRuntime =
  (typeof PluginServerRuntime)[keyof typeof PluginServerRuntime]
/** One right an app may hold: a group of methods, whether it may read or change there, and how far it reaches. Which methods a group holds is the right each method names in manifest.json. A right to change includes reading. Without everywhere a right covers the app's own work: the chats it started and those in its project, its project's issues, and its own records. With everywhere it covers all of that kind its person has. A group with nothing that is the app's own, such as usage, reaches only everywhere. Such a right is critical: off until the person turns it on. sessions.change.everywhere includes chats whose agent has full access to this computer, and starting one so. */
export const PluginRight = {
  SessionsRead: "sessions.read",
  SessionsChange: "sessions.change",
  SessionsReadEverywhere: "sessions.read.everywhere",
  SessionsChangeEverywhere: "sessions.change.everywhere",
  IssuesRead: "issues.read",
  IssuesChange: "issues.change",
  IssuesReadEverywhere: "issues.read.everywhere",
  IssuesChangeEverywhere: "issues.change.everywhere",
  ArtifactsRead: "artifacts.read",
  ArtifactsChange: "artifacts.change",
  ArtifactsReadEverywhere: "artifacts.read.everywhere",
  ArtifactsChangeEverywhere: "artifacts.change.everywhere",
  RecordsRead: "records.read",
  RecordsChange: "records.change",
  WindowChange: "window.change",
  WindowReadEverywhere: "window.read.everywhere",
  WindowChangeEverywhere: "window.change.everywhere",
  MachinesReadEverywhere: "machines.read.everywhere",
  MachinesChangeEverywhere: "machines.change.everywhere",
  TerminalsReadEverywhere: "terminals.read.everywhere",
  TerminalsChangeEverywhere: "terminals.change.everywhere",
  SharingRead: "sharing.read",
  SharingChange: "sharing.change",
  SharingReadEverywhere: "sharing.read.everywhere",
  SharingChangeEverywhere: "sharing.change.everywhere",
  VoiceReadEverywhere: "voice.read.everywhere",
  VoiceChangeEverywhere: "voice.change.everywhere",
  UsageReadEverywhere: "usage.read.everywhere",
  UsageChangeEverywhere: "usage.change.everywhere",
  AgentsRead: "agents.read",
  AgentsChangeEverywhere: "agents.change.everywhere",
  ProjectsRead: "projects.read",
  ProjectsChange: "projects.change",
  ProjectsReadEverywhere: "projects.read.everywhere",
  ProjectsChangeEverywhere: "projects.change.everywhere",
  ComputeReadEverywhere: "compute.read.everywhere",
  ComputeChangeEverywhere: "compute.change.everywhere",
  SimulatorsReadEverywhere: "simulators.read.everywhere",
  SimulatorsChangeEverywhere: "simulators.change.everywhere",
  WorkflowsReadEverywhere: "workflows.read.everywhere",
  WorkflowsChangeEverywhere: "workflows.change.everywhere",
  Everything: "everything",
} as const
export type PluginRight = (typeof PluginRight)[keyof typeof PluginRight]
/** Where a list of an app's records stopped. Give it back as it was answered. */
export interface PluginRecordCursor {
  /** The revision reached. */
  revision: number
  /** How many records the app had deleted. */
  deletions: number
}
/** One record an installed app keeps on this gateway. */
export interface PluginRecord {
  /** The record's key: one to 16 segments joined by `/`, unique in the app. */
  key: string
  /** The record's value, as JSON text. */
  json: string
  /** The app's revision at this write. Each write takes the next one, and none is used twice. */
  revision: number
  /** The chat whose agent wrote this revision. Absent when the app's own page wrote it. */
  sessionId?: string
}
/** Follow the app's records: each one there now, in the order they were last written, then each one as it is written. A deletion begins afresh. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. From an installed app's own connection only, as records.list. */
export interface RecordsFollowParams {
  followId: FollowId
  /** Only records whose key begins with this, whole segments ending in `/`. Absent or empty follows every record. */
  prefix?: string
  /** The place of the last change taken. Without it, or when it no longer counts, the follow begins with a fresh start. */
  after?: FollowPlace
}
/** List the app's records in the order they were last written, so that listing again after the answered cursor answers only what changed since. From an installed app's own connection only, admitted by the app_call.right policy while the person leaves records.read on; a person's connection is refused not_allowed. */
export interface RecordsListParams {
  /** Only records whose key begins with this, whole segments ending in `/`. Absent or empty lists every record. */
  prefix?: string
  /** Go on after this cursor. Absent starts at the first record. */
  after?: PluginRecordCursor
}
/** One page of an app's records. */
export interface RecordsListResult {
  /** The records, oldest write first. */
  items: PluginRecord[]
  /** Go on from here, for the next page now or for what changes later. */
  place: PluginRecordCursor
  /** Whether more records are held after this page now. */
  more: boolean
  /** The cursor given was from before a record was deleted, so this page starts from the first record: forget what earlier pages answered. */
  restarted: boolean
}
/** Read one of the app's records. From an installed app's own connection only, admitted by the app_call.right policy while the person leaves records.read on; a person's connection is refused not_allowed. */
export interface RecordsGetParams {
  /** The record's key: one to 16 segments joined by `/`, unique in the app. */
  key: string
}
/** The record held at the key. */
export interface RecordsGetResult {
  /** The record. Absent when the key holds none. */
  record?: PluginRecord
}
/** Keep a value at a key, in place of what is there. When the answer is lost, read the record to learn whether it landed. From an installed app's own connection only, admitted by the app_call.right policy while the person leaves records.change on; a person's connection is refused not_allowed. */
export interface RecordsSetParams {
  /** The record's key: one to 16 segments joined by `/`, unique in the app. */
  key: string
  /** The value, as JSON text of at most 24 KiB, so that the request fits one 64 KiB frame when each character is escaped. Refused invalid_request when it is not JSON. */
  json: string
  /** Refuse revision_moved unless the key holds this revision now; 0 means that it holds no record. Absent, nothing is expected. */
  ifRevision?: number
}
/** The record was kept. */
export interface RecordsSetResult {
  /** The app's revision at this write. Each write takes the next one, and none is used twice. */
  revision: number
}
/** Delete one of the app's records. It is in the apps audit before it happens and with its outcome. From an installed app's own connection only, admitted by the app_call.right policy while the person leaves records.change on; a person's connection is refused not_allowed. */
export interface RecordsDeleteParams {
  /** The record's key: one to 16 segments joined by `/`, unique in the app. */
  key: string
  /** Refuse revision_moved unless the key holds this revision now; 0 means that it holds no record. Absent, nothing is expected. */
  ifRevision?: number
}
/** The key holds no record now. */
export interface RecordsDeleteResult {
  /** Whether this call deleted a record. False when the key held none. */
  deleted: boolean
}
/** Why nothing is opened. not_found: no such chat, or not one the app may read. */
export const ReferenceErrorCode = { NotFound: "not_found" } as const
export type ReferenceErrorCode =
  (typeof ReferenceErrorCode)[keyof typeof ReferenceErrorCode]
/** What an app's reference may name. session: a session, by sessionId. */
export const ReferenceKind = { Session: "session" } as const
export type ReferenceKind = (typeof ReferenceKind)[keyof typeof ReferenceKind]
/** A thing the app asks the person's window to show. From an installed app's own connection only, admitted by the app_call.right policy while the person leaves window.change on; a person's connection is refused not_allowed. A chat the app may not read and one that does not exist are both path_not_found. */
export interface WindowShowParams {
  /** What kind of thing it names. */
  kind: ReferenceKind
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** The thing the app may have opened. The window that asked opens it; the gateway opens nothing. */
export interface WindowShowResult {
  /** What kind of thing it names. */
  kind: ReferenceKind
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Why the gateway refused a record write or delete. revision_moved: the key does not hold the revision the caller expected, and nothing changed; the error's details name the revision held now (PluginRecordConflict). record_limit_reached: the app keeps 2,000 records or 16 MiB, as much as it may; delete some first. */
export const PluginRecordErrorCode = {
  RevisionMoved: "revision_moved",
  RecordLimitReached: "record_limit_reached",
} as const
export type PluginRecordErrorCode =
  (typeof PluginRecordErrorCode)[keyof typeof PluginRecordErrorCode]
/** Make the starter app package for a new app (plugins.createStarter): static, or dynamic with a server. Nothing is installed or kept. */
export interface PluginsCreateStarterParams {
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** The version label the package declares. */
  packageVersion: string
  /** Make a dynamic app whose program this runtime runs: a page, and a server that starts chats through @nessa/client and asks for list, read, create and send. Absent: a static app. */
  server?: PluginServerRuntime
  /** The HTML page the static app opens on, standard base64 with padding, in place of the starter's own: one HTML file made into an app. The whole package, icon and manifest included, must fit the profile, or it is refused plugin_package_too_large. Not with server or pageTransfer; a page too large for one socket frame goes as pageTransfer. */
  page?: string
  /** A complete transfer holding the page's bytes, in place of page. Not with server or page. */
  pageTransfer?: string
}
/** A verified package and its review (plugins.createStarter, plugins.getPackage, plugins.getCatalogPackage). Exactly one of package and transfer: the package inline when it fits one socket frame, otherwise a transfer holding its JSON, read with plugins.readTransfer. */
export interface PluginPackageResult {
  package?: PluginPackage
  transfer?: PluginTransfer
  review: PluginReview
}
/** Verify a package and say what it holds (plugins.review). Exactly one of package, inline, and transfer, a complete transfer holding its JSON. Nothing is installed or kept. */
export interface PluginsReviewParams {
  package?: PluginPackage
  /** A complete transfer holding the package's JSON, in place of package. */
  transfer?: string
}
/** Install a package the owner reviewed and approved (plugins.install): exactly one of package, inline, and transfer, a complete transfer holding its JSON. The gateway verifies the bytes again and installs only if their digest is the one reviewed. The app's own project starts on the gateway's default agent and a model that agent lists; when the gateway has no agent and model to give it, the install is refused unavailable before anything is kept. Setup then runs to live: the project, the app's own session, then live, each step recorded. A step that fails (for example the project limit) is answered with its refusal while the install stays at the step it reached: until setup is live the app gets no credential and no sidebar place, a retry of this request resumes it, and plugins.uninstall removes it. A gateway that runs no sessions installs the app with no project, and the app is usable there without setup. */
export interface PluginsInstallParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  package?: PluginPackage
  /** A complete transfer holding the package's JSON, in place of package. */
  transfer?: string
  /** The digest the owner was shown and approved. A package whose digest differs is refused plugin_review_stale. */
  reviewedDigest: string
  /** What the person turned off on the setup sheet, kept with the installed row in the same write. Only what the package requests counts, and what is not listed is on. Absent leaves off everything it requests that reaches everywhere. */
  turnedOff?: PluginRight[]
  /** The person left the sheet's Show in the sidebar on: the app is pinned in the same write as the installed row. Counts only for a package with a view that asks for the sidebar. Absent pins nothing. */
  mountedSidebar?: boolean
}
/** Where an installed app's setup stands. */
export interface PluginSetupView {
  /** How far setup got: row (installed), project (its project made), live (set up and ready to use). A gateway that runs no sessions has nothing more to set up, so it answers live once the app is installed. */
  step: "row" | "project" | "live"
  /** The app's own project, once made. */
  projectId?: string
  /** Who vouches for the installed version. */
  trust: PluginTrust
}
/** One installed app, with its source, version and digest. */
export interface InstalledPlugin {
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** The version label the package declares. */
  packageVersion: string
  /** The digest of the installed version's bytes. */
  digest: PluginDigest
  /** The domain the installed package says it comes from. Absent for a local app. */
  source?: PluginSource
  /** The pages the app shows inside Nessa, as its package declares them. Empty for a dynamic app, which opens in a window of its own. */
  views: PluginView[]
  /** What the app adds to things in Nessa, as its package declares them. Empty until its setup has finished. */
  commands: PluginCommand[]
  /** How many sessions the app keeps, archived ones included: only ones it started, never the owner's. Absent when they could not be counted. */
  sessions?: number
  /** How many of the app's sessions are running a turn now. Absent when they could not be counted. */
  running?: number
  /** Whether the app's package asks to start or change chats, so the app keeps chats of its own in its project. Absent when it does not. */
  keepsSessions?: boolean
  /** Whether this app is pinned into the desktop sidebar. */
  mountedSidebar?: boolean
  /** Where its setup stands. Absent when it could not be read. */
  setup?: PluginSetupView
}
/** Pin or unpin an installed app in the desktop sidebar (plugins.setPinned). */
export interface PluginsSetPinnedParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity. */
  pluginId: string
  /** True to pin the app in the sidebar; false to unpin it. */
  sidebar: boolean
}
/** Read what one installed app asked for in Nessa and what the person turned off (plugins.getPermissions). */
export interface PluginsGetPermissionsParams {
  /** The installed app. */
  pluginId: string
}
/** An installed app's permissions in Nessa, as they stand. */
export interface PluginsGetPermissionsResult {
  /** What the installed package asks for, in a fixed order. Empty for an app that asks for nothing. */
  requested: PluginRight[]
  /** Which of those the person turned off. */
  turnedOff: PluginRight[]
}
/** Turn one of an installed app's permissions off, or back on, from its settings (plugins.setPermission). The app's live credentials are revoked, so the next one issued holds only what is on; nothing is asked again. */
export interface PluginsSetPermissionParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The installed app. */
  pluginId: string
  /** The permission to turn off or on. */
  permission: PluginRight
  /** true turns it back on; false turns it off. */
  on: boolean
}
/** Where the app's setup stands after plugins.setPermission. */
export interface PluginsSetPermissionResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Every permission now turned off. */
  turnedOff: PluginRight[]
}
/** The updated installed app after plugins.setPinned. */
export interface PluginsSetPinnedResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  plugin: InstalledPlugin
}
/** The app plugins.install installed. */
export interface PluginsInstallResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  plugin: InstalledPlugin
}
/** Update an installed app to another version of it (plugins.update): exactly one of package and transfer, a complete transfer holding its JSON; the package names the app. Without reviewedDigest the gateway decides from Cedar's app_version.installOnCheck and what the version asks for: a version made by Nessa or approved by the team, of an app installed as one, that asks for nothing the installed version did not ask for, installs on its check alone; any other version, and every local app's, is not installed and the answer carries its review to show on the setup sheet again. With reviewedDigest the person approved that sheet: the version installs only if its digest is the one reviewed, with turnedOff as what the person left off. Either way an installed update revokes the app's credentials and stops its running chats first, keeps the app's project, its setup and its install, bumps the generation, and is recorded. A blocked version is refused plugin_blocked before anything is recorded. An app whose setup is not live is refused plugin_not_installed. */
export interface PluginsUpdateParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  package?: PluginPackage
  /** A complete transfer holding the package's JSON, in place of package. */
  transfer?: string
  /** The digest the person was shown on the setup sheet and approved. Absent asks the gateway whether the version installs on its check alone. A package whose digest differs is refused plugin_review_stale. */
  reviewedDigest?: string
  /** With reviewedDigest, what the person left off on the setup sheet. Only what the version requests counts, and what is not listed is on. Absent keeps what was off, and leaves off what the version newly requests that reaches everywhere, unless a right that stays on already gives it. Without reviewedDigest it is refused as invalid_request: what was off stays off. */
  turnedOff?: PluginRight[]
}
/** What plugins.update did: app when the version was installed; otherwise the version asks again, and turnedOff names what is off unless the person says otherwise, so the setup sheet opens with them off, and added names what it asks for the first time. */
export interface PluginsUpdateResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  review: PluginReview
  plugin?: InstalledPlugin
  /** When the version asks again, what is off unless the person says otherwise: what they turned off that it still requests, and what it newly requests that reaches everywhere, unless a right that stays on already gives it. */
  turnedOff?: PluginRight[]
  /** When the version asks again, what it requests that the installed version did not. */
  added?: PluginRight[]
}
/** Every installed app, in identity order (plugins.list). An empty list means none is installed. */
export interface PluginsListResult {
  /** The installed apps. */
  items: InstalledPlugin[]
}
/** Read one installed app's verified package, to render it (plugins.getPackage). */
export interface PluginsGetPackageParams {
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
}
/** One version the person could add, or update an installed app to (plugins.listCatalog): made by Nessa, or approved by this gateway's admins. */
export interface PluginCatalogueEntry {
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** What the app is called: the shipped name for a version made by Nessa, its app id for a team's version. */
  name: string
  /** The version label the package declares. */
  packageVersion: string
  /** The digest of the version's bytes. plugins.getCatalogPackage and plugins.install name the version by it. */
  digest: PluginDigest
  /** What the app does, for a version made by Nessa. Absent for a team's version, whose manifest has no such field. */
  description?: string
  /** Who vouches for the version, as Cedar answers it now. A version Cedar answers blocked is not listed. */
  trust: PluginCatalogueTrust
  /** What the version asks to do in Nessa, in a fixed order. */
  requestedCapabilities: PluginRight[]
  /** What the version asks for on this computer, in a fixed order. */
  desktop: PluginDesktopRequest[]
  /** The digest of the installed version this one updates (plugins.update). Absent for an app that is not installed, which this version would add (plugins.install). */
  replaces?: PluginDigest
}
/** Why a version is on offer: made by Nessa, or approved by your team. */
export const PluginCatalogueTrust = { Nessa: "nessa", Team: "team" } as const
export type PluginCatalogueTrust =
  (typeof PluginCatalogueTrust)[keyof typeof PluginCatalogueTrust]
/** The versions the person could add or update to (plugins.listCatalog): those compiled into Nessa and those this gateway's admins approved, sorted by name then version, each version once (one both shipped and approved is Nessa's), none Cedar answers blocked, and none of an installed app but the shipped version it updates to, which names what it replaces. Empty means nothing to add or update. */
export interface PluginsListCatalogResult {
  /** The versions on offer. */
  items: PluginCatalogueEntry[]
}
/** Read one version plugins.listCatalog lists, to review it on the setup sheet (plugins.getCatalogPackage). A version not listed now is refused plugin_not_installed. Installing it is plugins.install with these bytes and the reviewed digest. */
export interface PluginsGetCatalogPackageParams {
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** The listed version's digest. */
  digest: PluginDigest
}
/** The lowercase hex SHA-256 of a package's exact manifest bytes, which declare every file's size and digest: it names the version's bytes. */
export type PluginDigest = string
/** The domain a package says it comes from (its manifest's source): two or more lowercase labels of letters, digits and inner hyphens, joined by dots, at most 253 bytes. */
export type PluginSource = string
/** An organization admin approves one version of an app, named by its app and the digest of its bytes, or withdraws that approval (plugins.setVersionApproved). Approving uploads the version: exactly one of package, inline, and transfer, a complete transfer holding its JSON, verified as plugins.review verifies; bytes whose app or digest are not pluginId and digest are refused plugin_review_stale and nothing is kept. The gateway keeps the verified bytes with the approval, and plugins.listCatalog offers them under From your team. Withdrawing names neither and removes the approval and its bytes. A package whose manifest names no source is refused plugin_source_missing: the team vouches only for versions it could also block. An approval plugins.listCatalog could not answer in one frame is refused plugin_rule_limit_reached. Cedar decides who may, and Cedar decides from the approvals which versions the team vouches for: an approved version reviews as team unless its source is blocked. An installed app keeps the trust it was installed under. */
export interface PluginsSetVersionApprovedParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** The digest of the version's bytes, as plugins.review answers it. */
  digest: PluginDigest
  /** true approves the version, false withdraws its approval. */
  approved: boolean
  /** The version's bytes, inline, when approving. Not with transfer, and never when withdrawing. */
  package?: PluginPackage
  /** A complete transfer holding the version's JSON, in place of package, when approving. */
  transfer?: string
}
/** What plugins.setVersionApproved did. changed is false when the version already stood as asked. */
export interface PluginsSetVersionApprovedResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether the approval changed. */
  changed: boolean
}
/** An organization admin blocks every app whose source is this domain or lies under it, or lifts that block (plugins.setSourceBlocked). Cedar decides who may, and Cedar decides from the blocks which versions may be installed. A block ends each installed app it now refuses through the same teardown as plugins.uninstall, recorded with the block as its cause; an app whose teardown failed is ended by a retry. A finished request asked again is answered as it was and changes nothing, even after the rule changed. */
export interface PluginsSetSourceBlockedParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The domain to block or unblock; every source under it is covered. */
  source: PluginSource
  /** true blocks the domain, false lifts the block. */
  blocked: boolean
}
/** What plugins.setSourceBlocked did: the apps it ended, in identity order. Empty when it lifted a block or no installed app came from the domain. */
export interface PluginsSetSourceBlockedResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The apps the request ended, over all its tries, in identity order. */
  ended: string[]
}
/** Remove one installed app and every file it holds (plugins.uninstall). Other apps are untouched. */
export interface PluginsUninstallParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
}
/** The app plugins.uninstall removed. */
export interface PluginsUninstallResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
}
/** Issue the credential an installed app signs in with (plugins.issueCredential). It holds exactly the capabilities the installed package requests, and it ends any credential issued to that app before, in the same step. With a digest it is issued only for that version, so a program is never handed the sign-in of the version after it. */
export interface PluginsIssueCredentialParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** The version the sign-in is for. Another version installed is refused plugin_review_stale, and nothing is issued or revoked. Absent means the installed version. */
  digest?: string
}
/** The credential plugins.issueCredential issued. The secret is answered only here, once: a retry of the same request is refused plugin_credential_conflict. */
export interface PluginsIssueCredentialResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity. */
  pluginId: string
  /** The issued credential's id. */
  credentialId: string
  /** The bearer credential the app passes to connection.authenticate. Keep it secret. */
  credential: string
  /** When the credential stops working, in Unix seconds. */
  expiresAtSeconds: number
  /** What the credential lets the app do, in a fixed order. */
  capabilities: PluginRight[]
}
/** Revoke every credential issued to one app (plugins.revokeCredentials). A connection signed in with one is ended at its next request. plugins.uninstall does this too. */
export interface PluginsRevokeCredentialsParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity. */
  pluginId: string
}
/** How many live credentials plugins.revokeCredentials revoked. Zero when the app held none. */
export interface PluginsRevokeCredentialsResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity. */
  pluginId: string
  /** Live credentials revoked. */
  revoked: number
}
/** Stop every running session one installed app started (plugins.stopSessions). Each ends stopped, as when Stop is pressed in it. The app keeps its credential and may start more; plugins.revokeCredentials and plugins.uninstall stop them too. */
export interface PluginsStopSessionsParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity. */
  pluginId: string
}
/** How many of the app's sessions plugins.stopSessions stopped. Zero when none was running. */
export interface PluginsStopSessionsResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity. */
  pluginId: string
  /** Sessions stopped. */
  stopped: number
}
/** Bytes the gateway holds for one socket connection in place of a package or page too large for one frame: an upload made with plugins.beginTransfer and plugins.writeTransfer, or an answer of plugins.createStarter or plugins.getPackage. Only the connection that made it can name it. It is used once: the method that names it, or the read of its last range, ends it. One never used ends 10 minutes after it was last touched, when its connection closes, or when the gateway restarts; send the bytes again then. */
export interface PluginTransfer {
  /** The transfer's id. */
  transferId: string
  /** Exact length of the held bytes. */
  size: number
  /** Lowercase hex SHA-256 of the held bytes. It proves only that they arrived whole; the package's own review digest is what an install checks. */
  digest: string
}
/** Begin sending bytes too large for one socket frame (plugins.beginTransfer): the JSON of an PluginPackage for plugins.review or plugins.install, or an HTML page for plugins.createStarter. At most 8 transfers are held across the gateway at once, so a begin past that is refused plugin_transfer_limit_reached. Bytes larger than any package the profile allows are refused plugin_package_too_large. */
export interface PluginsBeginTransferParams {
  /** Exact length of the bytes to send. */
  size: number
  /** Lowercase hex SHA-256 of the bytes to send. The last part is checked against it. */
  digest: string
}
/** The transfer plugins.beginTransfer opened. */
export interface PluginsBeginTransferResult {
  /** The transfer's id, for plugins.writeTransfer and then the method that uses the bytes. */
  transferId: string
}
/** Send one part of a transfer (plugins.writeTransfer). Parts go in order, each starting where the last ended; the one marked last checks the whole against the begin's size and digest. A part at any other offset, more bytes than declared, or a last part whose size or digest differs is refused plugin_transfer_mismatch and ends the transfer: begin again. A part after the last is refused plugin_transfer_mismatch and changes nothing. */
export interface PluginsWriteTransferParams {
  /** The transfer plugins.beginTransfer opened. */
  transferId: string
  /** First byte of this part: 0 for the first, then the bytes of every part before it. */
  offset: number
  /** This part's bytes, standard base64 with padding: at most 32768 bytes. Only a last part may be empty. */
  data: string
  /** Whether this part ends the transfer. */
  last: boolean
}
/** How much of the transfer the gateway has taken. */
export interface PluginsWriteTransferResult {
  /** Bytes taken so far: where the next part starts. After the last part, the whole size. */
  received: number
  /** Whether the last part was taken and the whole matched its size and digest, so the transfer can be used. */
  complete: boolean
}
/** Read one range of a complete transfer (plugins.readTransfer), as an plugins.createStarter or plugins.getPackage answer names it. Read the whole range by range and check its size and digest. The range that reaches its end ends the transfer. */
export interface PluginsReadTransferParams {
  /** The transfer to read. */
  transferId: string
  /** First byte to read. */
  offset: number
  /** The most bytes to answer. */
  maxBytes: number
}
/** One range of a transfer's bytes. Empty at or past the end. */
export interface PluginsReadTransferResult {
  /** First byte of data. */
  offset: number
  /** The bytes, standard base64 with padding. */
  data: string
}
/** Why the gateway refused an apps method. not_supported: this gateway keeps no installed apps. plugin_package_invalid: the package's manifest or files do not verify. plugin_package_too_large: the package is larger than the 2 MiB, 8-file profile. plugin_review_stale: the package's digest is not the one reviewed, so nothing was installed, or the bytes plugins.setVersionApproved was given are not the app and digest it names, so nothing was kept. plugin_exists: an app with that identity is installed, or was only half removed; uninstall it first. plugin_limit_reached: 256 apps are installed, as many as plugins.list lists, or one more would make plugins.list's answer larger than one frame; uninstall one first. plugin_not_installed: no app with that identity is installed, or its removal began and has not finished (uninstall it again), or plugins.getCatalogPackage names a version plugins.listCatalog does not list. unavailable: the installed-app store could not be read or changed; what was kept still is. audit_unavailable: a record of the change could not be written. A change whose first record failed was not made; one whose later record failed may stand (an approval plugins.setVersionApproved stored; a block plugins.setSourceBlocked stored and the apps it ended; an app plugins.uninstall removed), so read what is kept before asking again. plugin_requests_nothing: the installed package requests no capability, or the person turned off every one it requests, so it has nothing to sign in for and runs without a credential. plugin_credential_conflict: this request already issued a credential, whose secret is not answered twice; issue again with a new request id. unavailable: the credential store could not issue or revoke; nothing was issued. unavailable: the app's sessions could not be counted, stopped or deleted; a revoke still stands, and an uninstall left the app installed, so ask again. plugin_transfer_not_found: no transfer with that id is held for this connection: it never existed, ended, expired, or another connection made it. plugin_transfer_mismatch: a part was out of order or the bytes were not the size and digest begun; the transfer ended, so begin again. plugin_transfer_limit_reached: as many transfers are held as the gateway, or this connection, keeps; try again when one ends. plugin_blocked: the team blocked the domain this version comes from, so it can't be installed, set up or issued a credential. plugin_rule_limit_reached: 256 versions are approved or 256 domains blocked, as many as the gateway keeps, or one more approval would make plugins.listCatalog's answer larger than one frame; remove one first. plugin_source_missing: plugins.setVersionApproved was given a package whose manifest names no source, a local app the team can't vouch for; nothing was kept. request_reused: plugins.setSourceBlocked was given a request id already used for another domain or answer, or one that never finished and whose rule another change has replaced since; nothing was changed, so ask again with a new request id. plugin_permission_not_requested: plugins.setPermission named a permission the installed package does not ask for; nothing was changed. */
export const PluginErrorCode = {
  NotSupported: "not_supported",
  PluginPackageInvalid: "plugin_package_invalid",
  PluginPackageTooLarge: "plugin_package_too_large",
  PluginReviewStale: "plugin_review_stale",
  PluginExists: "plugin_exists",
  PluginLimitReached: "plugin_limit_reached",
  PluginNotInstalled: "plugin_not_installed",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
  PluginRequestsNothing: "plugin_requests_nothing",
  PluginCredentialConflict: "plugin_credential_conflict",
  PluginTransferNotFound: "plugin_transfer_not_found",
  PluginTransferMismatch: "plugin_transfer_mismatch",
  PluginTransferLimitReached: "plugin_transfer_limit_reached",
  PluginBlocked: "plugin_blocked",
  PluginRuleLimitReached: "plugin_rule_limit_reached",
  PluginSourceMissing: "plugin_source_missing",
  RequestReused: "request_reused",
  PluginPermissionNotRequested: "plugin_permission_not_requested",
} as const
export type PluginErrorCode = (typeof PluginErrorCode)[keyof typeof PluginErrorCode]
/** Wire input for mcpServers.revoke: fence the remote server id at the listed revision. Local sessions of that server are closed. The result keeps drain, secret deletion, remote observation and evidence apart; an incomplete revoke is not reported as settled. */
export interface McpServersRevokeParams {
  /** The revision the caller last listed. */
  ifRevision: string
  /** The remote server's durable id. */
  mcpServerId: string
}
/** Result of mcpServers.revoke. settled is true only after the local drain, secret deletion, remote observation and required evidence all finished. An incomplete result stays incomplete. */
export interface McpServersRevokeResult {
  /** Whether revoke finished. */
  settled: boolean
  /** Whether local sessions of this server were closed. */
  localDrained: boolean
  /** Whether the private token is gone. */
  secretDeleted: boolean
  /** What the authorization server did, when that was observed. */
  remoteObservation?: McpRemoteObservation
  /** Whether the outcome record was acknowledged. */
  evidenceAcknowledged: boolean
}
/** Attached to a refusal coded mcp_server_authorization_held. The configuration file was written. The live set was not replaced, because the previous token binding could not be fenced. */
export interface McpServersAuthorizationHeldDetails {
  /** Whether the configuration file was written. True: it was, and the live set still has the previous URL. */
  applied: boolean
}
/** Result of mcpServers.list: the stored servers and the revision a save or remove must name. */
export interface McpServersListResult {
  /** Includes the complete server configuration at this revision. A configuration that cannot fit produces an error. */
  complete: true
  /** A digest of the stored server list, keyed with a secret this gateway process mints at start: compare for equality only, and list again after a restart, since the same list has another revision then. A save or remove naming any other revision is refused mcp_config_moved. */
  revision: string
  /** The stored servers in stored order, then the managed one. */
  items: McpServerListEntry[]
}
/** One variable a saved server is given. */
export interface McpServerEnvEntry {
  /** The variable's name: ASCII letters, digits and _, 1 to x-mcpServerRules.environmentNameMaxBytes bytes, not starting with a digit. NESSA_MCP_SESSION is reserved. */
  name: string
  /** Its value, or null to keep the value stored for this name on the server being saved, only when the save launches that server as stored apart from the kept values: the same command and args, and the same variable names, each other one null or given its stored value. A save that changes anything else (the command, an argument, a variable added, left out or given another value) must give every value again. Required: an entry without value is refused invalid_request, so leaving it out never keeps a value by accident. A null for a name with no stored value is refused mcp_server_invalid (environment_value_missing). */
  value: string | null
}
/** A server as mcpServers.save stores it. kind stdio requires command, args and env, and refuses url. kind remote requires url, and refuses command, args and env. A remote save cannot choose the stored id. */
export interface McpServerInput {
  /** How the server is reached. */
  kind: McpServerKind
  /** Its name: ASCII letters, digits, - and _, 1 to x-mcpServerRules.nameMaxBytes bytes, without __ and not starting or ending with _. nessa is reserved. */
  name: string
  /** The absolute path of its executable. */
  command?: string
  /** Its arguments, in order: at most x-mcpServerRules.maxArgs, each at most x-mcpServerRules.argMaxBytes bytes. Never put credentials here; use env. */
  args?: string[]
  /** Every variable it is given over the gateway's own, each name once; they are stored, and listed, sorted by name whatever order they are given in. A stored variable left out is removed. */
  env?: McpServerEnvEntry[]
  /** Whether new sessions are given it. */
  enabled: boolean
  /** The remote endpoint. Required when kind is remote, and refused when kind is stdio. The gateway checks it; this field does not restate that rule. */
  url?: string
}
/** Wire input for mcpServers.save: store a server, adding it or replacing the one under its name, or renaming the one under previousName, in one write. */
export interface McpServersSaveParams {
  /** The revision the caller last listed. */
  ifRevision: string
  /** The name the server is stored under now, when it is being renamed. Unknown: mcp_server_not_found. */
  previousName?: string
  /** The server as it should be stored. */
  server: McpServerInput
}
/** Wire input for mcpServers.delete: take a stored server out of the configuration. */
export interface McpServersDeleteParams {
  /** The revision the caller last listed. */
  ifRevision: string
  /** The stored server's name. Unknown: mcp_server_not_found. */
  name: string
}
/** Result of mcpServers.save and mcpServers.delete: the published configuration's revision. New sessions get the new server set; running ones keep theirs. */
export interface McpServersWriteResult {
  /** The stored server list's revision now, for this gateway process. */
  revision: string
  /** Whether new sessions get the stored list as now written. False when the gateway is stopping (the next start reads the file), or when a remove left a list edited by hand still past a bound (more servers than x-mcpServerRules.maxServers, or one that breaks a rule): the removed server is out of the live set all the same, and the rest stay as they were until a change brings the list within its bounds. */
  live: boolean
}
/** Why a saved server, or a stored one inspected, is invalid. The numbers are x-mcpServerRules, which the gateway's own rules publish. too_many: more than maxServers servers, the managed one included. duplicate_name: another server has the name. name: not 1 to nameMaxBytes bytes of ASCII letters, digits, - and _, holds __, or starts or ends with _. command: not an absolute UTF-8 path. arguments: more than maxArgs, or one over argMaxBytes bytes or holding NUL. environment_name: a variable name that is not ASCII letters, digits and _ (1 to environmentNameMaxBytes bytes, not starting with a digit). reserved_environment_name: NESSA_MCP_SESSION. environment_value: a value holding NUL. environment_value_missing: a null value for a name with no stored value, or in a save that changes anything else the server is launched with. environment_name_repeated: a variable given twice, which is said before a value missing. url: a remote endpoint that is not https, and not http on an explicit loopback host, or that carries userinfo or a fragment. duplicate_server_id: two remote servers are stored with one id. */
export const McpServerProblemCode = {
  TooMany: "too_many",
  DuplicateName: "duplicate_name",
  Name: "name",
  Command: "command",
  Arguments: "arguments",
  EnvironmentName: "environment_name",
  ReservedEnvironmentName: "reserved_environment_name",
  EnvironmentValue: "environment_value",
  EnvironmentValueMissing: "environment_value_missing",
  EnvironmentNameRepeated: "environment_name_repeated",
  Url: "url",
  DuplicateServerId: "duplicate_server_id",
} as const
export type McpServerProblemCode =
  (typeof McpServerProblemCode)[keyof typeof McpServerProblemCode]
/** Attached to a refusal coded mcp_server_invalid. */
export interface McpServersInvalidDetails {
  /** What is wrong. */
  problem: McpServerProblemCode
  /** The server the problem is about, as it is stored or was asked to be saved: present for every problem but too_many, so an entry added to config.json by hand is named. */
  server?: string
  /** The variable the problem is about, for environment_name, reserved_environment_name, environment_value, environment_value_missing and environment_name_repeated; for environment_name, any byte of it that is not UTF-8 replaced. Never a value. */
  name?: string
}
/** Attached to a refusal coded mcp_config_moved. */
export interface McpServersRevisionConflictDetails {
  /** The stored revision now; list again before retrying. */
  revision: string
}
/** Attached to a refusal coded audit_unavailable from an mcpServers method. Nothing is rolled back; mcpServers.list shows where things stand. */
export interface McpServersAuditUnavailableDetails {
  /** For mcpServers.save and mcpServers.delete: whether the change was published all the same; the live set may not have been replaced if the gateway is stopping. For mcpServers.check: whether the server was started — or its launch had begun, when the work failed unexpectedly after that. For mcpServers.authorize: always false, because no consent began; the sign-in there was may have been given up. */
  applied: boolean
  /** What the request would have been answered had its record been written: the refusal or failure that stopped it, or mcp_config_unavailable for a change published but not made durable. Absent when nothing stopped it, or when the first record could not be written and nothing was done. Never audit_unavailable. */
  code?: McpServersErrorCode
}
/** Attached to a refusal coded mcp_config_too_large that answers mcpServers.list: the stored list would not fit one frame (an entry added to config.json by hand). mcpServers.delete by name, naming this revision, still works, and is how the list is made to fit again. */
export interface McpServersConfigTooLargeDetails {
  /** The stored revision, as mcpServers.list would have answered it. */
  revision: string
}
/** Attached to a refusal coded mcp_config_unavailable. mcpServers.list shows where things stand. */
export interface McpServersStorageUnavailableDetails {
  /** true: the change was published — config.json replaced, and the live set followed as far as it could (replaced, withdrawn, or kept during shutdown or when the list is past a bound); list again to see the current state — but its directory could not be synced, so a crash could still lose it; its outcome record says durable false. false: nothing was written, applied or started. */
  applied: boolean
}
/** Wire input for mcpServers.check: start the stored server under name once, outside any session, list what it offers, then stop it. A server turned off can be inspected; a server not yet saved cannot. At most x-mcpServerInspect.maxConcurrent run at once, each within x-mcpServerInspect.deadlineMs. */
export interface McpServersCheckParams {
  /** The stored server's name. Unknown: mcp_server_not_found; nessa: mcp_server_reserved_name. */
  name: string
}
/** Which bound left an inspection incomplete. tools: the server listed more than x-mcpServerInspect.maxToolPages pages, or more tools than the gateway reads from one server; the rest are not listed. ui: more distinct UI resources than x-mcpServerInspect.maxUiReads; tools past it are listed without ui. bytes: the answer would pass 64 KiB; tools were dropped from the end until it fits. stopping: the gateway began to stop after the server was started; the reading was dropped and the server's process group killed, and tools is empty. */
export const McpServersInspectCut = {
  Tools: "tools",
  Ui: "ui",
  Bytes: "bytes",
  Stopping: "stopping",
} as const
export type McpServersInspectCut =
  (typeof McpServersInspectCut)[keyof typeof McpServersInspectCut]
/** A tool's MCP App as the server declares it: the resource, and the CSP and permissions it asks for, read as mcpApps.getResource reads them. */
export interface McpInspectedUi {
  /** The ui:// resource the tool declares. */
  uri: string
  /** The CSP the app asks for. */
  csp: McpUiCsp
  /** What the app asks of the host. */
  permissions: McpUiPermissions
}
/** One tool a server lists, as mcpServers.check reports it. */
export interface McpInspectedTool {
  /** The tool's name on the server. */
  name: string
  /** annotations.readOnlyHint, when the server gives it as a boolean. */
  readOnlyHint?: boolean
  /** annotations.destructiveHint, when the server gives it as a boolean. */
  destructiveHint?: boolean
  /** Its MCP App, when it declares one and it was read. */
  ui?: McpInspectedUi
}
/** Result of mcpServers.check: the tools the server listed, with each MCP App's CSP and permissions. The server has been stopped and its process group killed before this is answered. */
export interface McpServersCheckResult {
  /** Whether every tool and UI the server offered is here. */
  complete: boolean
  /** Which bound left it incomplete; present exactly when complete is false. */
  cut?: McpServersInspectCut
  /** The tools, in the server's order. */
  tools: McpInspectedTool[]
}
/** Why the gateway refused an mcpServers method it dispatched. not_supported: this gateway holds no live MCP server set to manage (not Unix, no agents configured, or MCP off this run because its relay socket could not be bound, a path was not UTF-8, or no key for its configuration digests could be drawn). mcp_server_invalid: the saved server or the resulting set breaks a rule; or, for mcpServers.check, the stored server does (an entry added to config.json by hand), and it was not started (details: McpServersInvalidDetails). mcp_server_reserved_name: the request names nessa, Nessa's own server. mcp_server_not_found: no server is stored under the name. mcp_config_moved: the stored list changed since the caller's revision (details: McpServersRevisionConflictDetails). busy: another change held config.json's lock too long, and nothing was written; or, for mcpServers.check, x-mcpServerInspect.maxConcurrent inspections are running already, and nothing was started. mcp_config_invalid: config.json does not parse, as it is or as it would be written (a stored server name past x-mcpServerRules.nameMaxBytes among it, so every request naming a stored server fits one frame). It is never repaired. mcp_config_too_large: the result would pass 64 KiB as written, which is pretty-printed or, when only that fits, compact; or, for mcpServers.save, the resulting mcpServers.list answer would not fit one frame for the longest request id, and nothing was written (a remove is never refused for that); or, for mcpServers.list, the stored list would not fit one frame (details: McpServersConfigTooLargeDetails), or config.json itself passes 64 KiB (no details). mcp_config_unavailable (details: McpServersStorageUnavailableDetails): config.json could not be read, locked or published, or the work failed unexpectedly before it published or before the inspected server's launch began — its outcome recorded failed, panicked — and the stored file and the live set are unchanged (applied false); or the change was published, and the live set followed as far as it could (replaced, withdrawn, or kept during shutdown or when the list is past a bound), but config.json's directory could not be synced, so the change may not survive a crash (applied true); list again to see the current state. mcp_server_stopping: the gateway is stopping, and nothing was started or written: the request came after shutdown began, and nothing was recorded; or, for mcpServers.check, shutdown began before the server was started, or the MCP client refused to start it, as the inspection's outcome record says (stopping, started false). Changes admitted before shutdown finish, and are recorded, before the gateway stops its MCP servers; an inspection already started is cut instead (McpServersInspectCut stopping). audit_unavailable: a record of the change or inspection could not be made durable, or the work failed unexpectedly after the change was published or the server's launch began, so no outcome was recorded (details: McpServersAuditUnavailableDetails). The mcp_server_ codes answer mcpServers.check, whose server was stopped on each: mcp_server_start_failed, its process could not be launched (a missing command among them); mcp_server_timed_out, it did not finish within x-mcpServerInspect.deadlineMs, or did not answer a request in time; mcp_server_gone, it ended before it answered; mcp_server_malformed, it answered something that is not MCP, or a UI resource that is not an MCP App within its bounds; mcp_server_remote_error, it answered a request with a JSON-RPC error (details: McpRemoteErrorDetails). mcp_server_unreachable, a remote endpoint could not be reached and nothing was retained. mcp_server_unauthorized, the endpoint refused the caller; the answer carries no token. mcp_server_insufficient_scope, the caller's scope was not enough and the call was not retried. mcp_server_connection_collision, another opening already holds that upstream session id, and this inspection did not delete it. mcp_server_authorization_held (details: McpServersAuthorizationHeldDetails): a save or remove wrote config.json, and the live set was not replaced because the previous remote token could not be fenced; applied is true. unavailable: this platform has no private token writer, so authorize did not start. mcp_server_registration_unsupported: the authorization server does not offer dynamic client registration. mcp_server_discovery_failed: discovery, the callback, or the token exchange was refused, and no token was stored. mcp_server_authorization_incomplete: an exchange or refresh was sent and its result was not retained, so the token is fenced until authorize is repeated. */
export const McpServersErrorCode = {
  NotSupported: "not_supported",
  McpServerInvalid: "mcp_server_invalid",
  McpServerReservedName: "mcp_server_reserved_name",
  McpServerNotFound: "mcp_server_not_found",
  McpConfigMoved: "mcp_config_moved",
  Busy: "busy",
  McpConfigInvalid: "mcp_config_invalid",
  McpConfigTooLarge: "mcp_config_too_large",
  McpConfigUnavailable: "mcp_config_unavailable",
  AuditUnavailable: "audit_unavailable",
  McpServerStopping: "mcp_server_stopping",
  McpServerStartFailed: "mcp_server_start_failed",
  McpServerTimedOut: "mcp_server_timed_out",
  McpServerGone: "mcp_server_gone",
  McpServerMalformed: "mcp_server_malformed",
  McpServerRemoteError: "mcp_server_remote_error",
  McpServerUnreachable: "mcp_server_unreachable",
  McpServerUnauthorized: "mcp_server_unauthorized",
  McpServerInsufficientScope: "mcp_server_insufficient_scope",
  McpServerConnectionCollision: "mcp_server_connection_collision",
  McpServerAuthorizationHeld: "mcp_server_authorization_held",
  Unavailable: "unavailable",
  McpServerRegistrationUnsupported: "mcp_server_registration_unsupported",
  McpServerDiscoveryFailed: "mcp_server_discovery_failed",
  McpServerAuthorizationIncomplete: "mcp_server_authorization_incomplete",
} as const
export type McpServersErrorCode =
  (typeof McpServersErrorCode)[keyof typeof McpServersErrorCode]
/** Typed rejection code carried by a session command the gateway dispatched and refused. Branch on these instead of message text. agent_exited means the agent's process ended before it answered initialize, so nothing was sent to it (details: SessionAgentExit, its exit code or signal); what it printed is in the gateway log only, and the same command starts it again. agent_sign_in_required means the agent could not start because it is not signed in where the session runs (the provider answered that it needs authentication): nothing was sent to it, and signing it in there is what changes the answer; a switchAgent refused so leaves the session on its agent. These are not every code a session request can receive: access and routing failures are answered by the connection before a session command is dispatched, and carry their own codes. context_not_restored means the agent refused to reopen this session's saved agent session after a restart, so nothing was sent; every later message is refused the same way until sessions.startFresh carries the session on in a new agent session that is given the earlier turns. agent_unavailable means this gateway does not offer the session's agent right now: its catalog does not list it, it is a catalog agent not enabled here or whose launch changed since it was enabled, or its program is not installed; nothing was sent to it, and the same command fails the same way until the agent is listed, enabled and installed here; an agent already running for a launch that is no longer offered is ended at the next parking sweep (every few seconds) once it is idle with no app review waiting and no background command running (its lease ends revoked), and the next message opens the launch enabled then. A team session runs only agents a team sandbox can run, and asks for another with environment_unavailable, whose LeaseRefusal is agent_unavailable. agent_startup_deadline means the agent was still starting when its budget expired, so nothing reached the provider and the same command is safe to repeat; it normally succeeds once the runtime is warm, but a launch whose process could not be confirmed stopped keeps that session blocked. steering_unconfirmed answers sessions.steer when the agent did not confirm the message inside the running turn (it started a turn of its own for it, took it after the turn ended, or did not answer in time, or the turn was stopped while it waited): the agent may hold it, so it is never sent again, and the agent is restarted before the next message; the person is told it may not have reached the agent. invalid_request and agent_not_configured reject the command until their cause is addressed. agent_not_configured, agent_unsupported and not_supported are three different situations and only one of them is fixed by configuring an agent: the gateway runs no sessions at all, it names no runtime under the agent this session asked for, or no build here can open that session's agent. sandbox_unavailable means no lease could be granted to run the agent because the sandbox it asks for is not one both its agent binding and the place it would run can enforce; nothing ran, the refusal is in the session's records, and repeating the command fails the same way until that configuration changes. environment_not_configured is a create naming any environment other than here, or a command on a session an older build placed on another computer: every gateway runs only its own agents (ADR 1417), so nothing ran, and the session's history stays readable. environment_unavailable is a workspace that could not be opened: no lease was granted, the refusal is in the session's records, and the same command may succeed once it is available. A lease refusal an older build recorded for a session placed on another computer is read in its lease history (ConversationLeaseRefusal), not answered as a code here. The image codes answer `attachments.beginUpload`, a message naming uploads, and `artifacts.read`: image_input_unsupported is a model that takes no images, so no ticket and no message with one will ever be taken; attachment_not_found is an image or artifact this session does not hold — never uploaded or published into it, expired, or released when it closed — which also ends an artifacts.read; attachment_unavailable is one it holds but could not read; attachment_limit_reached is no room for another upload right now; unavailable is the gateway unable to keep the bytes. attachments.writeUpload answers four codes of its own, and each refusal of a piece ends that upload: upload_ticket_invalid is a ticket that cannot be used (never issued, expired, or already spent); upload_failed is an upload that stopped short of being kept (a piece out of order, bytes that did not match the declared size or digest, pieces that stopped past the upload deadline, or a session that let go of its files meanwhile), and beginning again is the whole remedy; unsupported_image is bytes that are not an image the gateway can read; image_too_large is an image past what the model takes even once reduced. attachment_cleanup_unavailable is a close that did happen, whose release of this session's uploads did not, and is the one image code that is not a refusal of the command. session_deleted refuses every command its owner sends on a session somebody deleted, except deleting it again; anyone else is told session_not_found. Its identity is never reused, so a surface still holding it should let it go. session_erase_incomplete is a delete that did happen — the session is gone and every command on it is refused — whose erasure of stored data did not finish; repeating the delete, and each gateway start, tries again, but an agent that keeps refusing to delete its own connection, or a damaged history, needs the operator. The mcp_ codes refuse an MCP App's request (mcpApps.callTool, mcpApps.getResource, mcpApps.sendMessage, mcpApps.setModelContext): mcp_app_unknown, the app is not an MCP tool call with a UI in this session, or the resource is not an app's; mcp_server_mismatch, it names another server than the app's; mcp_tool_not_for_app, the tool is not listed with visibility including app; mcp_server_unavailable, the session has no open connection of that server, or it ended; mcp_approval_denied and mcp_approval_expired, the person refused, or did not answer within x-mcpAppCallTiming.reviewDeadlineMs; mcp_cancelled, the review was withdrawn because the request was cancelled, the app was torn down, or the session ended, or, with no review withdrawn, the app's mount was released or the opening it was drawn in ended (closed, deleted, stopped, another begun, or the gateway stopping) before the request took effect, which for mcpApps.sendMessage sends nothing and opens nothing; mcp_request_too_large and mcp_result_too_large, past a request's bound (the arguments' 32 KiB, a message's input bound or its review's room, a context's 8 KiB) and a result's 56 KiB; turn_running also refuses an app's message while a turn runs or input waits; mcp_timed_out, the server did not answer in time; mcp_remote_error, the server answered with a JSON-RPC error (McpRemoteErrorDetails), or with something that is no MCP answer (no details). mcp_unauthorized, the remote endpoint refused the caller and the tool was not run; the answer carries no token. mcp_unreachable, the remote endpoint could not be reached and nothing was retained. mcp_insufficient_scope, the caller's scope was not enough and the call was not retried. These three are not mcp_server_unavailable: the session was not reported as ended. capabilities_refused: grants.set asked Cedar's grant.comment or grant.drive before writing those capabilities and was denied. details.policies names the Cedar policy ids; it is empty when no permit matched. Nothing was written. The share does not match a gateway principal on its own. device_not_paired: grants.set named a credential that is not an active paired device or peer gateway of the session's owner holding sessions.get. revision_moved: grants.set or grants.revoke named an ifRevision the device's grant no longer holds: it was changed or revoked since that revision was read; nothing was changed, and grants.list says what it holds now. share_comment_only: a person holding only a comment share attempted a Drive command such as sending a turn; nothing was saved or sent, and they can comment on the chat or ask the owner for use access. request_reused: sessions.addNote reused a requestId that already left another note (another text, delivery, surface or authority; the same grant at a later policy revision is the same authority); nothing was saved, and the first note stands. note_limit_reached: sessions.addNote found the session holding its most notes, or its author past its rate; nothing was saved. drive_policy_unenforceable: a Drive grant's sessions.send or sessions.steer where its tools cannot all be checked against the grant's tool policy (an OpenCode session, an approval mode other than ask, or the policy unreadable); nothing was saved or sent, and the same command fails the same way until the owner changes that. revoked: a Drive grant's sessions.send, or a steer that is queued rather than injected, whose grant was revoked or changed after the admitted revision was read and before the turn was saved; nothing was saved, the command receipt is settled as no_effect, and retrying that same request is answered revoked again. A new request is admitted only under the grant as it stands now. revoked_after_save: a native steer that was saved and then refused because the grant moved before injection; the saved attempt is settled as refused and nothing reached the agent. The command receipt is settled as refused_after_save, and retrying that same request is answered revoked_after_save again and is not admitted again. Retrying it as a different initiation is a submission conflict. unavailable_after_save: a native steer that was saved and then could not be checked because the grant record could not be read before injection; nothing reached the agent. The command receipt is settled as unavailable_after_save, and retrying that same request is answered unavailable_after_save again and is not admitted again. A new request is admitted only under the grant as it stands now. project_not_found: sessions.create named a projectId the caller has no project under; nothing was created. plugin_limit_reached: an installed app's sessions.create or a send or steer that would start work, refused because the app already keeps 10000 sessions or has 32 at work (Cedar app_use.limits); nothing was created or sent. A replay of a request that already took effect is answered from its receipt, never this. An app whose credential was revoked is answered revoked. deferred_source_unavailable: sessions.get of a restored session whose recorded version is no longer at its source. Nothing was fetched and no agent was started; other sessions are unchanged. deferred_source_changed: that recorded version no longer matches the source. Nothing was fetched and no agent was started; other sessions are unchanged. profile_required: a team-owned session has no profile; bind one with sessions.setProfile. profile_not_usable: the profile is owned by a group other than the session's owner, and not by the organization; also sessions.setModel and sessions.setAgent in a team session, whose agent and model come from its profile. owner_required: on a hosted organization gateway a session cannot be owned by a person; sessions.create or owners.set must name a team or the organization. sandbox_reset_denied: the caller may not reset this session's sandbox (Cedar sandbox.reset); nothing changed. A failed wake is answered environment_unavailable, as today. model_account_missing: neither the owning group nor the organization has a key for the profile's provider. not_supported: this gateway knows the request but does not serve it yet (an artifact method, or a message naming an artifact, before the build that serves it); nothing changed, and the same request fails the same way until the gateway is updated. The artifact codes: artifact_not_found, no version of that artifact is recorded (never published, or removed); revision_moved, the write's base is not the newest version; replace_required, a whole write over a markdown or HTML artifact that did not say replace; edit_not_found and edit_ambiguous, an edit whose old text occurs nowhere or more than once in the text as it stands; not_a_document, an edit of an artifact whose newest version is no longer markdown or HTML; version_limit_reached, the artifact holds its 200 versions; artifact_limit_reached, a comment or reply past its artifact's or thread's room, or bytes past the session's held room; output_limit_reached, the session records its 1,024 artifact versions; comment_target_gone, a comment write on an artifact or thread that was removed; rate_limited, an author past 20 comment writes in 60 seconds. Nothing changed for any of them. selection_changed means the agent or model changed before admission of a send, steer or model choice. model_not_offered_by_provider means the session's model is in the catalog but the account that pays for it does not offer it: for a person's session, by the agent's own whole model list and under no provider ID the catalog names for it; for a team's session, by the whole list its key's provider answered. Nothing was sent, a record of the refusal was kept, and choosing a model the picker offers, or in a team's session another profile, is what changes the answer. */
export const SessionErrorCode = {
  AgentNotConfigured: "agent_not_configured",
  AgentUnsupported: "agent_unsupported",
  SandboxUnavailable: "sandbox_unavailable",
  EnvironmentNotConfigured: "environment_not_configured",
  EnvironmentUnavailable: "environment_unavailable",
  ModelUnavailable: "model_unavailable",
  ModelNotOfferedByProvider: "model_not_offered_by_provider",
  ApprovalModeUnavailable: "approval_mode_unavailable",
  ApprovalModeNotApplied: "approval_mode_not_applied",
  ApprovalModeUncertain: "approval_mode_uncertain",
  ModelChangeNotApplied: "model_change_not_applied",
  ModelChangeUncertain: "model_change_uncertain",
  AgentSignInRequired: "agent_sign_in_required",
  AgentUnavailable: "agent_unavailable",
  RequestReused: "request_reused",
  TurnRunning: "turn_running",
  NotSupported: "not_supported",
  InvalidRequest: "invalid_request",
  SessionNotFound: "session_not_found",
  SessionLimitReached: "session_limit_reached",
  SessionClosed: "session_closed",
  SessionSetupChanged: "session_setup_changed",
  SessionUnreadable: "session_unreadable",
  DeferredSourceUnavailable: "deferred_source_unavailable",
  DeferredSourceChanged: "deferred_source_changed",
  Unavailable: "unavailable",
  Busy: "busy",
  AuditUnavailable: "audit_unavailable",
  SubmissionUnresolved: "submission_unresolved",
  StalePermission: "stale_permission",
  AgentStartupDeadline: "agent_startup_deadline",
  AgentOperationFailed: "agent_operation_failed",
  SteeringUnconfirmed: "steering_unconfirmed",
  ImageInputUnsupported: "image_input_unsupported",
  AttachmentNotFound: "attachment_not_found",
  AttachmentUnavailable: "attachment_unavailable",
  AttachmentLimitReached: "attachment_limit_reached",
  AttachmentCleanupUnavailable: "attachment_cleanup_unavailable",
  UploadTicketInvalid: "upload_ticket_invalid",
  UploadFailed: "upload_failed",
  UnsupportedImage: "unsupported_image",
  ImageTooLarge: "image_too_large",
  SessionDeleted: "session_deleted",
  SessionEraseIncomplete: "session_erase_incomplete",
  McpAppUnknown: "mcp_app_unknown",
  McpServerMismatch: "mcp_server_mismatch",
  McpToolNotForApp: "mcp_tool_not_for_app",
  McpServerUnavailable: "mcp_server_unavailable",
  McpApprovalDenied: "mcp_approval_denied",
  McpApprovalExpired: "mcp_approval_expired",
  McpCancelled: "mcp_cancelled",
  McpRequestTooLarge: "mcp_request_too_large",
  McpResultTooLarge: "mcp_result_too_large",
  McpTimedOut: "mcp_timed_out",
  McpRemoteError: "mcp_remote_error",
  McpUnauthorized: "mcp_unauthorized",
  McpUnreachable: "mcp_unreachable",
  McpInsufficientScope: "mcp_insufficient_scope",
  CapabilitiesRefused: "capabilities_refused",
  DeviceNotPaired: "device_not_paired",
  RevisionMoved: "revision_moved",
  ShareCommentOnly: "share_comment_only",
  NoteLimitReached: "note_limit_reached",
  DrivePolicyUnenforceable: "drive_policy_unenforceable",
  Revoked: "revoked",
  RevokedAfterSave: "revoked_after_save",
  UnavailableAfterSave: "unavailable_after_save",
  ProjectNotFound: "project_not_found",
  PluginLimitReached: "plugin_limit_reached",
  ProfileRequired: "profile_required",
  ProfileNotUsable: "profile_not_usable",
  OwnerRequired: "owner_required",
  SandboxResetDenied: "sandbox_reset_denied",
  ModelAccountMissing: "model_account_missing",
  ArtifactNotFound: "artifact_not_found",
  ReplaceRequired: "replace_required",
  EditNotFound: "edit_not_found",
  EditAmbiguous: "edit_ambiguous",
  NotADocument: "not_a_document",
  VersionLimitReached: "version_limit_reached",
  ArtifactLimitReached: "artifact_limit_reached",
  OutputLimitReached: "output_limit_reached",
  CommentTargetGone: "comment_target_gone",
  RateLimited: "rate_limited",
  ContextNotRestored: "context_not_restored",
  AgentExited: "agent_exited",
  SelectionChanged: "selection_changed",
  ExplainWindowExpired: "explain_window_expired",
  AskNotSettled: "ask_not_settled",
  RuleNotFound: "rule_not_found",
  RuleBasisMoved: "rule_basis_moved",
  RuleLimitReached: "rule_limit_reached",
  RuleQuestionNotAllowed: "rule_question_not_allowed",
  AskNotReturned: "ask_not_returned",
} as const
export type SessionErrorCode = (typeof SessionErrorCode)[keyof typeof SessionErrorCode]
/** One answer a question offers: the value recorded, and the label read. */
export interface SessionAnswerOption {
  /** Exact value recorded when this option is chosen. */
  value: string
  /** Text shown to whoever answers. */
  label: string
  /** Secondary text, where the agent supplied any. */
  description?: string | null
}
/** One question, and what may be answered to it. */
export interface SessionAsked {
  /** Key the answer is correlated back under. */
  key: string
  /** What is being asked. */
  prompt: string
  /** Short label for the question, where the agent supplied one. */
  header?: string | null
  /** Whether several options may be chosen rather than one. */
  multiSelect: boolean
  /** Whether an answer in the answerer's own words is accepted. */
  freeText: boolean
  /** Whether an answer must choose at least one of this question's options; own words alone do not satisfy it. Declining the whole ask is still possible. */
  required: boolean
  /** What may be chosen, in the order the agent offered it. */
  options: SessionAnswerOption[]
}
/** A question the agent is waiting on an answer to, with all it asks, as questions.read reads it for one entry of a view. Nothing is authorised by answering; the agent simply cannot continue that path until it hears back. */
export interface SessionQuestion {
  /** The key the view lists it under. An answer names it, so a question whose identities are reused is never answered by mistake. */
  questionSetId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** Identity the answer names. */
  questionId: string
  /** The agent's own framing of why it is asking. */
  message: string
  /** What is being asked, in the order the agent asked it. */
  questions: SessionAsked[]
}
/** What was chosen for one question. Both parts may be absent, which is how a question is skipped. */
export interface SessionQuestionChoice {
  /** The question this answers. */
  key: string
  /** Option values chosen, which the question must have offered. */
  values: string[]
  /** Words of the answerer's own, only where the question invited them. */
  ownWords?: string | null
}
/** Answer one question the agent asked, or decline to answer it. */
export interface QuestionsAnswerParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** The question's key, as the view lists it. Refused with stale_permission when the question waiting under these identities has another. */
  questionSetId: string
  /** The ask being answered. */
  questionId: string
  /** What was chosen. Null declines the question, which is an answer the agent is told. */
  choices?: SessionQuestionChoice[] | null
}
/** Nessa name of a binding-owned native approval preset. */
export const ApprovalMode = { Ask: "ask", Auto: "auto", Full: "full" } as const
export type ApprovalMode = (typeof ApprovalMode)[keyof typeof ApprovalMode]
/** One preset the binding can honor for this model. */
export interface ApprovalModeChoice {
  /** Nessa identifier for this binding-owned native preset. */
  id: ApprovalMode
  /** Short user-facing mode name. */
  name: string
  /** Precise provider-specific behavior without a universal approval promise. */
  description: string
}
/** One catalog model this configured agent can open. */
export interface AgentModelOption {
  /** Exact catalog model identifier. */
  modelId: string
  /** Catalog display name. */
  displayName: string
  /** Published context-window ceiling. */
  maxContextWindowTokens: number
  /** Catalog reasoning capability. */
  reasoning: boolean
  /** Catalog image-input capability. */
  imageInput: boolean
  /** Presets verified for this model. */
  approvalModes: ApprovalModeChoice[]
  /** Reasoning effort levels the model catalogue verified, lowest first; empty when it has none. A session may offer fewer, as its agent advertises. */
  effortLevels: string[]
  /** The effort levels a new conversation can start at, lowest first: those of effortLevels that an agent offers when it opens. */
  startLevels: string[]
  /** Whether the model offers a fast mode. */
  fastMode: boolean
}
/** One agent configured on this gateway. */
export interface AgentOption {
  /** Agent identity. */
  agent: string
  /** Default catalog model identifier. */
  defaultModel: string
  /** Models runnable by this agent. */
  models: AgentModelOption[]
  /** The program this agent's processes start from on this run of the gateway. */
  launchSource: AgentStartedSource
}
/** The program an agent starts from: default is the agent's own program, however Nessa finds it; mock is its descriptor's mock command, found on the agent's search path, run with no account and no credential. */
export const AgentLaunchSource = { Default: "default", Mock: "mock" } as const
export type AgentLaunchSource = (typeof AgentLaunchSource)[keyof typeof AgentLaunchSource]
/** The source an agent's processes start from on this run of the gateway, read once at start. mockMissing: the mock was chosen but its command was not on the agent's search path at start, so the agent is refused rather than started on its own program. */
export const AgentStartedSource = {
  Default: "default",
  Mock: "mock",
  MockMissing: "mockMissing",
} as const
export type AgentStartedSource =
  (typeof AgentStartedSource)[keyof typeof AgentStartedSource]
/** One agent's stored launch source. */
export interface AgentLaunchSourceChoice {
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** The program the next start of the gateway builds this agent from. */
  source: AgentLaunchSource
}
/** Store which program an agent starts from. The gateway reads it once when it starts, so the change applies after the gateway restarts; agents.list shows the source the running gateway started with beside the choice stored now. Refused invalid_request for mock on an agent that has no mock, and request_reused for a requestId already used for another choice or whose first attempt's choice has since moved. Each change is recorded with its caller before the stored choice moves and again after; agent_runtime_audit_failed means a record was not written: when the first one was not, nothing changed, and when the second was not, the change stands and agents.list shows it. */
export interface AgentsSetLaunchSourceParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** The program to store for this agent. */
  source: AgentLaunchSource
}
/** Whether the stored choice changed. */
export interface AgentsSetLaunchSourceResult {
  /** False when the agent already had that source stored. */
  applied: boolean
}
/** Restart the gateway so each configured agent starts from its stored launch source, when one started from another. The gateway answers first and then drains and starts itself again as one process, so running turns end the way a restart ends them. A retry of the same request id before the restart begins answers restarting true; a retry after it finds nothing owed and answers restarting false. Refused busy while a restart is already held or the gateway is stopping, gateway_cannot_restart where the gateway cannot start itself again, and agent_runtime_audit_failed when the restart could not be recorded with its caller and the agents it changes, in which case nothing restarts. */
export interface AgentsApplyLaunchSourcesParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** Whether the gateway is starting again. */
export interface AgentsApplyLaunchSourcesResult {
  /** True when a configured agent's started source differs from its stored one and the restart was scheduled; false when nothing was owed. */
  restarting: boolean
}
/** Turn this gateway's usage-limit continuation preference on or off. The preference is shared by every session on this gateway. Turning it on schedules a continuation for each currently blocked eligible turn. Turning it off cancels open schedules. */
export interface GatewaySetAutoContinueParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** True schedules continuations when a usage limit names a future reset. False cancels open schedules. The default, before any command, is false. */
  enabled: boolean
}
/** The preference now in effect for this gateway. */
export interface GatewaySetAutoContinueResult {
  /** Original action identifier. */
  requestId: string
  /** Whether continuations will be scheduled. */
  enabled: boolean
}
/** Allow or stop allowing one harness to run its own hooks. The next launch of that harness omits Nessa's suppression request when enabled is true. OpenCode is not a value of agent. */
export interface AgentsSetNativeHooksParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Claude or Codex. */
  agent: NativeHooksAgent
  /** True omits the suppression request the next time that harness's agent starts. False restores it. */
  enabled: boolean
}
/** The choice now in effect for the named harness. When enabled is true, hooks can approve, deny, or change a tool call and its result without Nessa asking, and can run commands when the agent starts. Applies the next time each session's agent starts. */
export interface AgentsSetNativeHooksResult {
  /** Original action identifier. */
  requestId: string
  /** The harness this command changed. */
  agent: NativeHooksAgent
  /** The choice now in effect. */
  enabled: boolean
}
/** Configured agents and their model-specific choices. */
export interface AgentsListResult {
  /** Configured agents. */
  items: AgentOption[]
  /** The agent a session runs on when nothing names one: the gateway's agents.selected, or its one configured agent. Always one of agents. A surface starts a new session in no project on this agent's defaultModel. */
  defaultAgent: string
  /** The stored choice the next process start of Claude and Codex reads, whether or not that agent is in this catalog. This is the catalog's only copy of it: agent rows do not repeat it. OpenCode has no entry and stays suppressed. agents.follow reads the catalog again each time this choice changes. */
  nativeHooks: AgentsNativeHooks
  /** The launch source stored now for every agent, read again each time it changes. The next start of the gateway reads it; each agent row's launchSource is what this run started with. */
  launchSources: AgentLaunchSourceChoice[]
  /** Every agent's runtime status as agents.listRuntimes answers it now. agents.follow reads the catalog again each time a status is published, so a window waiting on a Re-check or pin generation gets it here. */
  runtimes: AgentRuntimeStatus[]
  /** The catalog snapshot current when this answer was built: its models, prices and agent runtime rules, from the compiled catalog and the gateway's override.json. */
  catalog: AgentCatalogStatus
  /** The catalog snapshot this answer was built from. */
  snapshotId: CatalogSnapshotId
  /** The gateway process this answer came from. A client orders answers by (gatewayEpoch, snapshotId) and by (gatewayEpoch, generation), and drops everything it held when the epoch changes. */
  gatewayEpoch: GatewayEpoch
}
/** Random identity of one gateway process start. A new value means the gateway restarted: snapshot ids and generations start again. */
export type GatewayEpoch = string
/** The catalog snapshot an answer was built from. It grows with every publish within one gatewayEpoch. */
export type CatalogSnapshotId = number
/** Where this gateway's catalog snapshot came from. */
export interface AgentCatalogStatus {
  /** Published revision of the catalog the snapshot is based on. Used for anti-rollback only; staleness is judged by snapshotId. */
  revision: number
  /** baseline when the catalog compiled into this build is in use; remote when a signed catalog this gateway fetched is. */
  source: "baseline" | "remote"
  /** Whether the gateway's override.json is absent, applied, or refused as invalid (in which case the snapshot is what it was before it). */
  overrideState: "none" | "applied" | "invalid"
  /** Why the override was refused; present only when overrideState is invalid. */
  overrideProblem?: string
}
/** What the gateway knows about one agent's program on its computer: resolving while it looks; ready when the program is found at a version the snapshot allows; missing when no candidate exists; unresolved when the search could not finish; outdated below the minimum version; blocked at a blocked version; shadowed when a later candidate is newer and allowed; invalid when the chosen candidate cannot be run safely; managed when the program comes with a team sandbox or hosted image. */
export const AgentRuntimeState = {
  Resolving: "resolving",
  Ready: "ready",
  Missing: "missing",
  Unresolved: "unresolved",
  Outdated: "outdated",
  Blocked: "blocked",
  Shadowed: "shadowed",
  Invalid: "invalid",
  Managed: "managed",
} as const
export type AgentRuntimeState = (typeof AgentRuntimeState)[keyof typeof AgentRuntimeState]
/** Why a candidate program cannot be run. */
export const AgentRuntimeInvalidReason = {
  PinnedMissing: "pinned_missing",
  NotRegularFile: "not_regular_file",
  NotExecutable: "not_executable",
  UnsafeFolder: "unsafe_folder",
  TemporaryFolder: "temporary_folder",
  UnsupportedShim: "unsupported_shim",
  VersionUnreadable: "version_unreadable",
} as const
export type AgentRuntimeInvalidReason =
  (typeof AgentRuntimeInvalidReason)[keyof typeof AgentRuntimeInvalidReason]
/** One note on an agent's runtime status. */
export interface AgentRuntimeNote {
  /** What the note is about. */
  kind: AgentRuntimeNoteKind
  /** The variable names the note is about, never their values. */
  names: string[]
}
/** anthropic_model_in_settings: the account's settings env names ANTHROPIC_MODEL, which Nessa does not use because each chat picks its model; the remedy is modelOverrides (HOSTRT-027). provider_credentials_in_shell: credential variables this agent reads are set only in the login shell, its launch does not carry them, and their values are never passed to the agent; the note names them (HOSTRT-030). */
export const AgentRuntimeNoteKind = {
  AnthropicModelInSettings: "anthropic_model_in_settings",
  ProviderCredentialsInShell: "provider_credentials_in_shell",
} as const
export type AgentRuntimeNoteKind =
  (typeof AgentRuntimeNoteKind)[keyof typeof AgentRuntimeNoteKind]
/** One agent's program on this gateway's computer, as HostRuntimes published it. */
export interface AgentRuntimeStatus {
  /** The agent's wire name. */
  agent: string
  /** Where finding this agent's program stands. */
  state: AgentRuntimeState
  /** Ready from the gateway's own environment while the login-shell capture is still running. Shown only; a provisional status never admits a launch. */
  provisional: boolean
  /** The program comes from a path an admin set with agents.setExecutablePath. */
  pinned: boolean
  /** Absolute path of the chosen program. */
  path?: string
  /** Version the chosen program reported. */
  version?: string
  /** Minimum version the current snapshot requires. */
  required?: string
  /** A later candidate that is newer and allowed; present only when shadowed. */
  newerPath?: string
  /** Present only when invalid. */
  invalidReason?: AgentRuntimeInvalidReason
  /** The catalog's install command for this platform, to show and copy. Nessa never runs it. */
  installCommand?: string
  /** The catalog's update command for this platform, to show and copy. Nessa never runs it. */
  updateCommand?: string
  /** Things in the person's own setup that the agent's launch does not use, each shown as one line. A note never stops a launch. */
  notes?: AgentRuntimeNote[]
  /** Grows with every input that can change this agent's status (capture, snapshot, pin, Re-check, re-probe) within one gatewayEpoch. A status with an older generation never replaces a newer one. */
  generation: number
}
/** Every agent's runtime status, read from what HostRuntimes published. Starts no process. */
export interface AgentsListRuntimesResult {
  /** One entry per agent this build knows. */
  items: AgentRuntimeStatus[]
  /** The catalog snapshot this answer was built from. */
  snapshotId: CatalogSnapshotId
  /** The gateway process this answer came from. A client orders answers by (gatewayEpoch, snapshotId) and by (gatewayEpoch, generation), and drops everything it held when the epoch changes. */
  gatewayEpoch: GatewayEpoch
}
/** Capture the login shell again and look for each agent's program again. A command, rate limited per gateway: at most x-recheckBudget.perWindow Re-checks are accepted in any x-recheckBudget.windowMs. Only an accepted Re-check counts, and it counts even if HostRuntimes then refuses it; a refusal before acceptance (agent_runtime_managed, request_reused, rate_limited, or busy for a duplicate still running) and a replay of an answered requestId do not. Refusals carry an AgentRuntimeCommandErrorCode. */
export interface AgentsCheckRuntimesParams {
  /** Only this agent; every agent when absent. */
  agent?: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** The generation a Re-check started for one agent. */
export interface AgentRuntimeGeneration {
  /** The agent's wire name. */
  agent: string
  /** Wait for a status at or after this generation. */
  generation: number
}
/** The generations the Re-check started. */
export interface AgentsCheckRuntimesResult {
  /** One entry per agent the Re-check covers. */
  generations: AgentRuntimeGeneration[]
  /** The gateway process this answer came from. A client orders answers by (gatewayEpoch, snapshotId) and by (gatewayEpoch, generation), and drops everything it held when the epoch changes. */
  gatewayEpoch: GatewayEpoch
}
/** Pin the program an agent starts from, or clear the pin. The path is validated on the gateway's own computer before anything is stored; a pin applies to the next start. A standard-acp agent runs only the program its catalog entry names, so pinning one is invalid_request (clearing is allowed). Refusals carry an AgentRuntimeCommandErrorCode. */
export interface AgentsSetExecutablePathParams {
  /** The agent's wire name. */
  agent: string
  /** Absolute path of the program, no control characters; null clears the pin. */
  path: string | null
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** The agent's status after the pin was stored. */
export interface AgentsSetExecutablePathResult {
  /** The agent's runtime status after the pin was stored or cleared. */
  status: AgentRuntimeStatus
  /** The catalog snapshot this answer was built from. */
  snapshotId: CatalogSnapshotId
  /** The gateway process this answer came from. A client orders answers by (gatewayEpoch, snapshotId) and by (gatewayEpoch, generation), and drops everything it held when the epoch changes. */
  gatewayEpoch: GatewayEpoch
}
/** Enable or disable a standard-acp agent on this gateway. Enabling names the launch the admin approved (the ifLaunchDigest agents.listDetails showed) and records it with the catalog's default model and limits; the agent runs only while that launch is unchanged. Disabling also withdraws the enablement of an agent the catalog no longer lists. Refusals carry an AgentRuntimeCommandErrorCode. */
export interface AgentsSetEnabledParams {
  /** The agent's wire name. */
  agent: string
  /** true to enable the launch named by ifLaunchDigest; false to stop running the agent. */
  enabled: boolean
  /** Required when enabled is true (without it the request is invalid_request): the launch digest the admin approved, as agents.listDetails gave it. The gateway refuses with launch_changed when the catalog's launch is no longer this one. Ignored when enabled is false. */
  ifLaunchDigest?: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** The agent's enablement after the command. */
export interface AgentsSetEnabledResult {
  /** The agent's wire name. */
  agent: string
  /** Whether the agent runs on this gateway now. */
  enabled: boolean
  /** The catalog snapshot this enablement was applied in (on a retry, the one the first attempt applied it in). agents.follow tells every window of it. */
  snapshotId: CatalogSnapshotId
  /** The gateway process this enablement was applied in (on a retry after a restart, the earlier process, so the answer names the snapshot of that process; read agents.listDetails for this process's state). A client orders answers by (gatewayEpoch, snapshotId). */
  gatewayEpoch: GatewayEpoch
}
/** Why the gateway refused a method of the agents group. For agents.setEnabled (keyed by principal and requestId), request_reused is another agent, choice or launch, or an earlier attempt with that requestId that never finished because the gateway stopped (read agents.listDetails, then send a new requestId); a refused attempt may be sent again with the same requestId; launch_changed: the catalog's launch for the agent is no longer the one ifLaunchDigest names, and nothing was stored (enabled true without an ifLaunchDigest is invalid_request), so read agents.listDetails and ask the admin again; agent_runtime_storage_failed and agent_runtime_audit_failed mean the change may still be in effect, so read agents.listDetails again; not_a_catalog_agent: the agent is not a standard-acp agent the catalog lists now (and, for disabling, has no enablement stored), and nothing was stored. request_reused: nothing was done because the requestId was used before for another command. For agents.checkRuntimes, that is the same principal's requestId among the gateway's last x-recheckBudget.remembered Re-checks, asked for another agent. For agents.setExecutablePath (keyed by agent, principal and requestId), it is another path, a launch-source choice, or an unfinished first attempt whose pin has since been changed by another command. A retry of the same command with the same requestId is answered as the first one was. agent_executable_invalid: the path is not a program this gateway would start, and nothing was stored (details: AgentExecutableInvalidDetails). rate_limited: the Re-check budget is spent, and nothing was started (details: AgentRuntimeRateLimitedDetails). agent_runtime_managed: the agent's program belongs to the image this gateway runs in, so it is neither pinned nor looked for again. agent_runtime_storage_failed: the pin could not be made durable; it may still be in effect, so read the status again. agent_runtime_audit_failed: the pin's record could not be written; the pin may still be in effect, so read the status again. not_supported: this gateway runs no agents, so it has none to list, pin or change. busy: the gateway could not do it right now, and the same request may be sent again; the refusal's `applied` says whether something may have changed. For agents.setNativeHooks and agents.setLaunchSource, agent_runtime_storage_failed and agent_runtime_audit_failed mean the choice may still be in effect, so read agents.list again, and request_reused is another choice sent with a requestId that was used before. For agents.applyLaunchSources, agent_runtime_audit_failed means the restart could not be recorded, so it does not happen, and gateway_cannot_restart means this gateway cannot start itself again, so a stored choice takes effect the next time somebody starts it. */
export const AgentRuntimeCommandErrorCode = {
  RequestReused: "request_reused",
  AgentExecutableInvalid: "agent_executable_invalid",
  RateLimited: "rate_limited",
  AgentRuntimeManaged: "agent_runtime_managed",
  AgentRuntimeStorageFailed: "agent_runtime_storage_failed",
  AgentRuntimeAuditFailed: "agent_runtime_audit_failed",
  NotSupported: "not_supported",
  Busy: "busy",
  NotACatalogAgent: "not_a_catalog_agent",
  LaunchChanged: "launch_changed",
  GatewayCannotRestart: "gateway_cannot_restart",
} as const
export type AgentRuntimeCommandErrorCode =
  (typeof AgentRuntimeCommandErrorCode)[keyof typeof AgentRuntimeCommandErrorCode]
/** Attached to a refusal coded agent_executable_invalid. */
export interface AgentExecutableInvalidDetails {
  /** Why the path is not a program this gateway would start. */
  reason: AgentRuntimeInvalidReason
}
/** Attached to a refusal coded rate_limited. */
export interface AgentRuntimeRateLimitedDetails {
  /** Milliseconds, rounded up, until a Re-check can start again; at most x-recheckBudget.windowMs. */
  retryAfterMs: number
}
/** The choice in effect for the next process start of each harness. Off keeps Nessa's request to leave that harness's hooks off. On means hooks can approve, deny, or change a tool call and its result without Nessa asking, and can run commands when the agent starts. For Claude, on also applies the repo's .claude settings, including its allow rules and startup hooks, so turn it on only for projects you trust. Applies the next time each session's agent starts. */
export interface AgentsNativeHooks {
  /** Claude's stored choice. */
  claude: NativeHooksChoice
  /** Codex's stored choice. */
  codex: NativeHooksChoice
}
/** Every agent this gateway's build knows, in listing order, whether or not it is configured here. Clients read agent facts only from this answer. */
export interface AgentsListDetailsResult {
  /** Every agent, in listing order. */
  items: AgentDescription[]
  /** The catalog snapshot this answer was built from. */
  snapshotId: CatalogSnapshotId
  /** The gateway process this answer came from. A client orders answers by (gatewayEpoch, snapshotId) and by (gatewayEpoch, generation), and drops everything it held when the epoch changes. */
  gatewayEpoch: GatewayEpoch
}
/** How this gateway starts a standard-acp agent, as the catalog lists it now. */
export interface AgentLaunch {
  /** The program's name, looked for on this host the way the catalog's runtime rules say. */
  program: string
  /** The arguments the program is started with. */
  arguments: string[]
  /** The digest of the program, its arguments and the runtime rules that find it. agents.setEnabled names it to enable this launch. */
  launchDigest: string
}
/** One agent's facts, as its descriptor states them. */
export interface AgentDescription {
  /** The name the agent is known by on the wire and in stored records. */
  name: string
  /** compiled when the agent's driver is part of this build; standard-acp when the catalog lists it as a plain ACP agent. */
  kind: "compiled" | "standard-acp"
  /** The name a person reads. */
  displayName: string
  /** Whether being signed in somewhere is a precondition for running it. */
  needsSignIn: boolean
  /** The kinds of account it can run under, the first being the default. */
  accountKinds: AgentAccountKind[]
  /** Native when the agent keeps its own sign-in; kept when Nessa keeps a key for it. */
  credential: "native" | "kept"
  /** Whether a person may let it run its own hooks. */
  nativeHooks: boolean
  /** Whether a mock agent exists for it. */
  hasMock: boolean
  /** Whether, when Nessa keeps no key for it, it runs on the login its terminal sign-in command makes. */
  ownSignIn: boolean
  /** The command a person types in a terminal to sign the agent in. */
  terminalSignIn: string
  /** Whether its turns can fail on a usage limit it reports. */
  usageLimits: boolean
  /** Whether first-run setup offers it. */
  offeredAtSetup: boolean
  /** The model catalog provider whose models it runs. */
  catalogProvider: string
  /** The name people know the maker of its models by, which a model picker groups its models under. */
  modelMaker: string
  /** Whether team profiles may run it: a compiled agent that reaches its provider through sandbox egress, the same rule agentProfiles.save refuses by. A standard-acp agent never does. */
  runsTeamProfiles: boolean
  /** The id of the logo a client draws for it, a key of the client's own table of published marks. */
  mark: string
  /** The 3D figure first-run setup stands it on. Absent when it has none. */
  figure?: string
  /** The id of the light its sign-in card glows with. */
  signInArt: string
  /** What a person is told beside the key field when it signs in with a key Nessa keeps. Absent when there is nothing more to say. */
  keyHint?: string
  /** The names its program reports itself by inside a terminal. */
  terminalApps: string[]
  /** The entry of the adapter the desktop bundle ships for it, relative to the bundle's harness root. Absent when none is bundled. */
  bundledEntry?: string
  /** The catalog model its bundled adapter runs until someone configures another. Absent when none is bundled. */
  bundledModel?: string
  /** The variable naming the folder a folder account keeps its sign-in in. Absent when it has no folder account. */
  folderVariable?: string
  /** The catalog model a new chat's composer starts on when this agent is the first one offered. Absent when the composer starts on the catalog's first model. */
  composerDefaultModel?: string
  /** Whether this gateway runs it. Always true for a compiled agent. For a standard-acp agent, true only while an admin's agents.setEnabled covers the launch the catalog lists now; a change to the program, its arguments or how it is found makes it false until it is enabled again. */
  enabled: boolean
  /** For a standard-acp agent, the launch an admin approves by enabling it. Absent for a compiled agent. */
  launch?: AgentLaunch
}
/** Default is the sign-in the agent finds on its own; folder is a sign-in kept in a folder of its own; apiKey is a key Nessa keeps. */
export const AgentAccountKind = {
  Default: "default",
  Folder: "folder",
  ApiKey: "apiKey",
} as const
export type AgentAccountKind = (typeof AgentAccountKind)[keyof typeof AgentAccountKind]
/** An agent account's id: default, or acct_ and ten lowercase base32 characters. Ids are never reused. */
export type AgentAccountId = string
/** Active accounts can be opened on; a removing account is being removed and only its removal's logout runs on it. */
export const AgentAccountState = { Active: "active", Removing: "removing" } as const
export type AgentAccountState = (typeof AgentAccountState)[keyof typeof AgentAccountState]
/** The registry's cached answer from the agent's own status check for this account, checked again when the account's credential stamp moves. unknown until the first check answers. */
export const AgentAccountSignIn = {
  SignedIn: "signedIn",
  SignedOut: "signedOut",
  Unknown: "unknown",
} as const
export type AgentAccountSignIn =
  (typeof AgentAccountSignIn)[keyof typeof AgentAccountSignIn]
/** One agent account on this gateway. default is the sign-in the agent finds on its own and is shared; every other account belongs to the person who added it, and only that person's own chats run on it. */
export interface AgentAccount {
  /** The account's id. */
  accountId: AgentAccountId
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** What the person calls the account, unique per agent and person; trimmed, no control characters. */
  label: string
  /** What the account is. */
  kind: AgentAccountKind
  /** Whether it takes new chats or is being removed. */
  state: AgentAccountState
  /** Whether the agent says this account is signed in. */
  signIn: AgentAccountSignIn
  /** When the account's login expires, in Unix milliseconds, when the agent's status check says. */
  loginExpiresAtMs?: number
  /** Whether it is the calling person's default for its agent. */
  isDefault: boolean
  /** Moves on every committed change of the account. */
  revision: number
  /** Whether an apiKey account has its key, as its last answered agentAccounts.setKey left it. Always false for other kinds. */
  keySet: boolean
}
/** Why an agent account was refused. */
export const AgentAccountErrorCode = {
  Unavailable: "unavailable",
  AccountNotFound: "account_not_found",
  AccountNotActive: "account_not_active",
  AccountLimitReached: "account_limit_reached",
  LabelTaken: "label_taken",
  AgentNotInstalled: "agent_not_installed",
  AgentUnavailable: "agent_unavailable",
  AgentSignsInWithItsProvider: "agent_signs_in_with_its_provider",
} as const
export type AgentAccountErrorCode =
  (typeof AgentAccountErrorCode)[keyof typeof AgentAccountErrorCode]
/** Whether a key is saved for an agent's threads on machines of their own. The key is never returned. */
export interface AwayKey {
  /** The agent the key is for. */
  agent: string
  /** Whether a key is saved. */
  saved: boolean
}
/** Every agent that can run on a key on a machine made for its thread, and whether one is saved (awayKeys.list, awayKeys.set, awayKeys.delete). */
export interface AwayKeys {
  /** One entry for each agent that takes a key. */
  items: AwayKey[]
  /** Every agent that takes a key is included. */
  complete: true
}
/** Keep a key in this gateway's vault for an agent's threads on machines of their own, in place of the one before (awayKeys.set). */
export interface AwayKeySetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The agent the key is for. */
  agent: string
  /** The provider's API key: printable ASCII with no spaces. */
  key: string
}
/** Delete the key of an agent's threads on machines of their own (awayKeys.delete). A message that runs already goes on with it. */
export interface AwayKeyDeleteParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The agent whose key goes. */
  agent: string
}
/** Let this gateway start an agent on a key until the gateway stops (awayKeys.lend). It is kept in memory only. Only a gateway on a machine that was made for a thread takes one (not_supported elsewhere): the Nessa that made the machine calls this before each message. */
export interface AwayKeyLendParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The agent the key is for. */
  agent: string
  /** The provider's API key: printable ASCII with no spaces. */
  key: string
}
/** What a chat is set to, sent along when it moves to another gateway. Its title stays with the gateway it began on. */
export interface SessionCard {
  /** The agent it runs on. */
  agent: string
  /** The model it uses. */
  model: string
  /** What its agent may do without asking. */
  approvalMode: ApprovalMode
}
/** How this gateway's copy of a chat stands. none: it has no whole copy. held: it has one, which takes no messages. open: the chat runs here. */
export const SessionCopyStands = { None: "none", Held: "held", Open: "open" } as const
export type SessionCopyStands = (typeof SessionCopyStands)[keyof typeof SessionCopyStands]
/** This gateway's copy of a chat that began on another one (sessionCopies.get), and which agents could go on with it here. */
export interface SessionCopy {
  /** How the copy stands. */
  stands: SessionCopyStands
  /** The move that brought it to this standing, or null when there is no copy. */
  trip: number | null
  /** The agents set up on this gateway. */
  agents: string[] | null
}
/** Ask how this gateway's copy of a chat stands (sessionCopies.get). */
export interface SessionCopiesGetParams {
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
}
/** Take a chat's history from the folder it was carried to, and hold the copy (sessionCopies.add). The Nessa that the chat began on carries the history to this machine first, then calls this. The copy takes no messages until sessionCopies.open. A history that does not begin with what is here is refused copy_unfit. */
export interface SessionCopiesAddParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
  /** Which move this belongs to. Each time the chat sets out or turns back it gets the next number, so a late call of an earlier move is refused. */
  trip: number
  /** The project here that the chat's files belong to. */
  projectId: string
  /** What the chat is set to. */
  card: SessionCard
}
/** Let the chat run here (sessionCopies.open). Called once its own gateway has saved that it no longer runs there. */
export interface SessionCopiesOpenParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
  /** Which move this belongs to. Each time the chat sets out or turns back it gets the next number, so a late call of an earlier move is refused. */
  trip: number
}
/** Stop the chat here, so that it can go home (sessionCopies.close). Refused copy_at_work while its agent works. From then on it takes no messages here. */
export interface SessionCopiesCloseParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
  /** Which move this belongs to. Each time the chat sets out or turns back it gets the next number, so a late call of an earlier move is refused. */
  trip: number
}
/** Delete the copy, its history and what was carried here for it (sessionCopies.delete). Called when the chat was deleted where it began, also when the copy never arrived whole. Nothing here for the chat is success. */
export interface SessionCopiesDeleteParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
}
/** Write the history of a closed copy into the folder it is carried home from (sessionCopies.pack). */
export interface SessionCopiesPackParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
  /** Which move this belongs to. Each time the chat sets out or turns back it gets the next number, so a late call of an earlier move is refused. */
  trip: number
}
/** The history is ready to be carried, and this is what the chat is set to now (sessionCopies.pack). */
export interface SessionCopiesPackResult {
  /** What the chat is set to. */
  card: SessionCard
}
/** Why a step of a chat's move was refused. copy_at_work: its agent works here. copy_not_now: it doesn't fit how the copy stands, for example a call of an earlier move. copy_unfit: the history can't be read, or does not begin with what is here. unavailable: something here could not be read or written. audit_unavailable: it could not be recorded. */
export const SessionCopyErrorCode = {
  CopyAtWork: "copy_at_work",
  CopyNotNow: "copy_not_now",
  CopyUnfit: "copy_unfit",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type SessionCopyErrorCode =
  (typeof SessionCopyErrorCode)[keyof typeof SessionCopyErrorCode]
/** Where a chat runs. here: on this gateway. going: it is on its way to a box, and takes no messages. there: on the box. returning: it is on its way back, and takes no messages. */
export const SessionWork = {
  Here: "here",
  Going: "going",
  There: "there",
  Returning: "returning",
} as const
export type SessionWork = (typeof SessionWork)[keyof typeof SessionWork]
/** What a chat wants of a folder. ask: that the person links it. list: what is in it. read: a file's text. write: a new file, or new text for one it read. edit: one passage of a file it read. */
export const FolderCallAction = {
  Ask: "ask",
  List: "list",
  Read: "read",
  Write: "write",
  Edit: "edit",
} as const
export type FolderCallAction = (typeof FolderCallAction)[keyof typeof FolderCallAction]
/** One thing a chat that runs on this machine wants from a folder on the computer it came from. That computer decides whether it may. */
export interface FolderCall {
  /** The call, for folderCalls.answer. */
  callId: string
  /** The chat that asks. */
  sessionId: string
  /** What it wants. */
  action: FolderCallAction
  /** The file or folder on that computer. */
  path: string
  /** What the chat needs the folder for. Only with ask. */
  why?: string
  /** The last name of the part listed before. Only with list. */
  after?: string
  /** The byte to read from. Only with read. */
  offset?: number
  /** What the chat read, so that a file changed since then is left alone. With edit, and with write onto a file that is there. */
  version?: string
  /** The file's new text. Only with write. */
  content?: string
  /** The passage to replace. Only with edit. */
  oldText?: string
  /** What takes its place. Only with edit. */
  newText?: string
}
/** Fetch the next thing that chats on this machine want from folders on the caller's computer (folderCalls.take). It waits for one as long as waitSeconds says. Each call is handed over once: when the answer is lost, its chat is told that the outcome isn't known. */
export interface FolderCallsTakeParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chats that came from the caller's computer. Others are left out. */
  sessionIds: string[]
  /** The calls fetched before that the caller still works on. One that isn't named for a minute counts as lost. */
  workingCallIds: string[]
  /** How long to wait for one, in seconds. 0 answers at once. */
  waitSeconds: number
}
/** The next call, when there is one. */
export interface FolderCallsTakeResult {
  /** The call. Null when none came. */
  call: FolderCall | null
  /** The calls named in workingCallIds that no chat waits for any more, because its turn was stopped or it gave up. */
  endedCallIds: string[]
  /** Whether any of the chats is at work, so that more may come. */
  atWork: boolean
}
/** Say what came of a call (folderCalls.answer). A call nobody waits for any more is passed over. */
export interface FolderCallsAnswerParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The call, as folderCalls.take gave it. */
  callId: string
  /** Whether it was done. */
  done: boolean
  /** What the chat's agent reads: the answer, or why there is none. */
  said: string
}
/** A folder on this computer that a chat elsewhere waits for. */
export interface SessionFolderAsk {
  /** The question, for folderAsks.answer. */
  askId: string
  /** The folder. */
  path: string
  /** What the chat needs it for, in its agent's words. */
  why: string
}
/** Where one chat runs that was moved to a box at least once (sessionPlaces.list). */
export interface SessionPlace {
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
  /** Where the chat runs. */
  work: SessionWork
  /** The box it moves to, runs on or comes back from. Null when it runs here. */
  boxId: string | null
  /** Why the step it is on failed last, in words for the person. The step is tried again by itself. Null when nothing failed. */
  trouble: string | null
  /** What the person should know of its last move, for example that its files couldn't be joined. Null when there is nothing to tell. */
  told: string | null
  /** The folder on this computer that the chat waits for. Null when it waits for none. */
  folderAsk: SessionFolderAsk | null
}
/** Every chat of this gateway that was moved to a box at least once. A chat that isn't listed runs here. */
export interface SessionPlaceList {
  /** The chats, in the order of their ids. */
  items: SessionPlace[]
  /** False when there are more than are listed, or one could not be read. */
  complete: boolean
}
/** Move a chat to a box, or back here (sessionPlaces.move). It answers once the move has begun. The rest goes on by itself, also after a restart, and sessionPlaces.list shows it. */
export interface SessionPlacesMoveParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. */
  sessionId: string
  /** The box it goes to. Null brings it back here, or calls off a move there that is still on its way. */
  boxId: string | null
}
/** What became of the asked move. */
export interface SessionPlacesMoveResult {
  /** Where the chat runs now, or null when it never moved. */
  place: SessionPlace | null
  /** Why the chat stays where it is, in words for the person, for example that it is at work. Null when the move has begun. Nothing was changed when it is set. */
  stays: string | null
}
/** Why a chat's place could not be read or changed. session_not_found: there is no such chat for the caller to move. unavailable: something here could not be read or written. audit_unavailable: it could not be recorded. */
export const SessionPlaceErrorCode = {
  SessionNotFound: "session_not_found",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type SessionPlaceErrorCode =
  (typeof SessionPlaceErrorCode)[keyof typeof SessionPlaceErrorCode]
/** Which side of a handover this gateway is on. given: a chat from here was handed to someone. received: someone's chat was accepted here. */
export const HandoverSide = { Given: "given", Received: "received" } as const
export type HandoverSide = (typeof HandoverSide)[keyof typeof HandoverSide]
/** How far a handover is. asked: the other person hasn't accepted yet. theirs: the other person has the chat. returning: it is on its way back to the one who handed it off. arriving: an accepted chat is being taken in. here: a received chat is open here. over: a received chat went back, and stays here to read. A chat takes messages only when it is here. */
export const HandoverStage = {
  Asked: "asked",
  Theirs: "theirs",
  Returning: "returning",
  Arriving: "arriving",
  Here: "here",
  Over: "over",
} as const
export type HandoverStage = (typeof HandoverStage)[keyof typeof HandoverStage]
/** One chat that is handed off, or that someone handed to this gateway (handovers.list). A chat that is back with its owner isn't listed. */
export interface Handover {
  /** The chat on this gateway. */
  sessionId: string
  /** Which side this gateway is on. */
  side: HandoverSide
  /** How far it is. */
  stage: HandoverStage
  /** The username of the other person. */
  username: string
  /** Why the step it is on failed last, in words for the person. The step is tried again by itself. Null when nothing failed. */
  trouble: string | null
  /** What the person should know of it, for example that the other person took it back. Null when there is nothing to tell. */
  told: string | null
}
/** The chats of this gateway that are handed off or were received. */
export interface HandoverList {
  /** The handovers, in the order of their chats' ids. */
  items: Handover[]
  /** False when there are more than are listed, or one could not be read. */
  complete: boolean
}
/** A chat that someone asks the person signed in here to take (handovers.listAsks). */
export interface HandoverAsk {
  /** The invitation. */
  invitationId: string
  /** The username of the person who asks. */
  username: string
  /** The chat's title. Null when it has none, or can't be opened with this gateway's account key. */
  title: string | null
  /** How much there is to fetch. */
  bytes: number
  /** When it was asked, in Unix milliseconds. */
  askedAtMs: number
}
/** The invitations that wait for an answer of the person signed in here. They are read from Nessa Cloud. */
export interface HandoverAskList {
  /** The invitations, the oldest first. */
  items: HandoverAsk[]
  /** False when more wait than are listed. */
  complete: boolean
  /** Why they can't be read now, in words for the person. Null when they were read. The list is empty when it is set. */
  trouble: string | null
}
/** Hand a chat off to a person (handovers.start). The chat stops taking messages here at once. The rest goes on by itself, also after a restart, and handovers.list shows it. */
export interface HandoversStartParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. */
  sessionId: string
  /** The username of the person who gets it. */
  username: string
}
/** Take the chat of an invitation (handovers.accept). It answers once the chat is open here, or with why it isn't yet. */
export interface HandoversAcceptParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The invitation. */
  invitationId: string
  /** The project here that the chat goes in, one projects.list returns. Null puts it in none. */
  projectId: string | null
}
/** Say no to an invitation (handovers.decline). */
export interface HandoversDeclineParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The invitation. */
  invitationId: string
}
/** How a handover should end. cancel: only if the other person hasn't accepted yet. take_back: also when they have, without what they wrote. hand_back: the receiver returns the chat with what was written. */
export const HandoverWish = {
  Cancel: "cancel",
  TakeBack: "take_back",
  HandBack: "hand_back",
} as const
export type HandoverWish = (typeof HandoverWish)[keyof typeof HandoverWish]
/** End a handover (handovers.end). It goes on by itself, and handovers.list shows it. */
export interface HandoversEndParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. */
  sessionId: string
  /** How it should end. */
  wish: HandoverWish
}
/** What became of what was asked of a handover. */
export interface HandoverResult {
  /** The handover as it stands, or null when there is none. */
  handover: Handover | null
  /** Why it isn't done, in words for the person, for example that nobody has this username. When handover is set too, it is tried again by itself. Null when it was done or goes on. */
  stays: string | null
}
/** Why a handover could not be read or changed. session_not_found: there is no such chat for the caller to hand over. unavailable: something here could not be read or written. audit_unavailable: it could not be recorded. */
export const HandoverErrorCode = {
  SessionNotFound: "session_not_found",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type HandoverErrorCode = (typeof HandoverErrorCode)[keyof typeof HandoverErrorCode]
/** Why a key for threads on machines of their own was refused. away_key_not_taken: this agent can't run on a key. unavailable: the vault could not be read or written. audit_unavailable: it could not be recorded. Nothing was done, unless the answer says that the outcome is unknown: then list the keys. vault_locked: unlock the vault first. */
export const AwayKeyErrorCode = {
  AwayKeyNotTaken: "away_key_not_taken",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
  VaultLocked: "vault_locked",
} as const
export type AwayKeyErrorCode = (typeof AwayKeyErrorCode)[keyof typeof AwayKeyErrorCode]
/** Every account the calling person may run chats on, per agent, in listing order: default first, then their own accounts in the order they were added. */
export interface AgentAccountsListResult {
  /** The accounts. */
  items: AgentAccount[]
}
/** Add an account for an agent. The kind must be one the agent's descriptor lists, other than default. A folder account's folder is made before its row commits. A retry with the same requestId answers the account the first attempt made; the same requestId for another agent, label or kind is refused invalid_request. Refused label_taken when the caller already has that label for the agent, account_limit_reached when the caller already has as many accounts as one person may add, and unavailable when the store or the folder could not be written. */
export interface AgentAccountsAddParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** What the person calls the account, unique per agent and person; trimmed, no control characters. */
  label: string
  kind: AgentAccountKind
}
/** Rename an account, including default, at the revision the person saw. Refused when the revision moved or the label is taken. Only default and the caller's own accounts can be named; any other is refused account_not_found. A moved revision is refused revision_moved, a taken label label_taken. */
export interface AgentAccountsRenameParams {
  accountId: AgentAccountId
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** What the person calls the account, unique per agent and person; trimmed, no control characters. */
  label: string
  /** Moves on every committed change of the account. */
  ifRevision: number
}
/** Remove an account other than default. It is marked removing at once; idle chats on it are suspended, running turns are waited for, its own logout runs, then its folder or key and its row are deleted. */
export interface AgentAccountsDeleteParams {
  accountId: AgentAccountId
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** Moves on every committed change of the account. */
  ifRevision: number
}
/** The command that signs an account in, for the desktop to run in a terminal: the program this gateway resolved for the agent, its own sign-in words, and for a folder account the variable naming its folder. Answered for an active default or folder account; the desktop asks only the gateway on its own machine, since the program and folder are paths there. Refused agent_signs_in_with_its_provider for an account whose agent runs on a third-party provider, or busy when the agent cannot say which provider it signs in with. */
export interface AgentAccountsGetSignInCommandParams {
  accountId: AgentAccountId
  /** The agent, as agents.listDetails names it. */
  agent: string
}
/** The agent's own login program, its arguments, and the environment that points it at the account's folder, spelled byte for byte as the status check and the vendor's keyring use it. The desktop quotes each word. */
export interface AgentAccountsGetSignInCommandResult {
  /** Absolute path of the program. */
  program: string
  /** Its arguments. */
  args: string[]
  /** Variables to set for it. */
  environment: AgentAccountVariable[]
}
/** One environment variable the sign-in command runs with. */
export interface AgentAccountVariable {
  /** The variable. */
  name: string
  /** Its value. */
  value: string
}
/** Store the key of the caller's own active apiKey account in its Nessa keychain item, at the revision the person saw; the registry is the only writer of that entry, and the account's chats read it at each start. A retry with the same requestId answers the account the first attempt changed; the same requestId for another account or key is refused invalid_request. Refused account_not_found for an account that is not the caller's own, invalid_request for a key that is empty, too long or not printable ASCII and for an account that keeps no key, account_not_active while it is being removed, revision_moved when the revision moved, and unavailable when the keychain or the store could not be written, or this gateway has no keychain. */
export interface AgentAccountsSetKeyParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  accountId: AgentAccountId
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** The key. Never echoed back or logged. */
  key: string
  /** Moves on every committed change of the account. */
  ifRevision: number
}
/** Make an active account the calling person's default for its agent: their new chats on that agent start on it. Cleared when the account is marked removing. Only default and the caller's own accounts can be named; any other is refused account_not_found, and an account being removed account_not_active. */
export interface AgentAccountsSetDefaultParams {
  accountId: AgentAccountId
  /** The agent, as agents.listDetails names it. */
  agent: string
}
/** The caller's name for one follow, unused on this connection while that follow is open. */
export type FollowId = string
/** Where a follower is in what it follows. Opaque: give back the last one taken. One that no longer counts starts afresh. */
export type FollowPlace = string
/** Follow the agent catalog, told whole at once and each time it differs. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface AgentsFollowParams {
  followId: FollowId
}
/** Stop one follow of this connection. One that is not open is stopped already. */
export interface FollowsStopParams {
  followId: FollowId
}
/** One change of what a follow tells. */
export interface FollowsChanged {
  followId: FollowId
  place?: FollowPlace
  /** What was held no longer counts; this begins it anew. */
  whole?: true
  /** There was more to tell when this was read. Without it, the follower has everything. */
  more?: true
  /** What changed, in the shape the follow method names. Absent when only the place is told. */
  change?: unknown
}
/** Why a follow ended, spelled as a refused call spells it. */
export interface FollowRefusal {
  code: string
  details?: unknown
}
/** The last thing a follow says. */
export interface FollowsEnded {
  followId: FollowId
  /** Whether to follow again after the last place taken. False: the caller may not go on. */
  again: boolean
  refusal?: FollowRefusal
}
/** What a follow is refused with or ends with, beside the shared refusals. follow_limit_reached: this connection follows as much as it may. artifact_not_found: it is gone, or not the caller's to read. not_allowed: these issues are not, or no longer, the caller's to read. workflow_not_found and workflow_run_not_found: it is gone, or not the caller's. turn_not_found: the session has no such turn. events_unsupported: this gateway keeps no events of the session. event_history_pruned: the first events are gone, so from: first can't be told. event_history_gap: a part of the history can't be read. event_too_large: the next event is larger than one read. */
export const FollowErrorCode = {
  FollowLimitReached: "follow_limit_reached",
  ArtifactNotFound: "artifact_not_found",
  IssueNotPermitted: "issue_not_permitted",
  WorkflowNotFound: "workflow_not_found",
  WorkflowRunNotFound: "workflow_run_not_found",
  TurnNotFound: "turn_not_found",
  EventsUnsupported: "events_unsupported",
  EventHistoryPruned: "event_history_pruned",
  EventHistoryGap: "event_history_gap",
  EventTooLarge: "event_too_large",
} as const
export type FollowErrorCode = (typeof FollowErrorCode)[keyof typeof FollowErrorCode]
/** Change a session approval preset using the native harness boundary; existing reviews are not answered by this command. */
export interface SessionsSetApprovalModeParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Preset requested for this session. */
  mode: ApprovalMode
}
/** Durably committed choice or typed refusal. */
export interface SessionsSetApprovalModeResult {
  /** Original action identifier. */
  requestId: string
  /** Preset durably committed by this command. */
  mode: ApprovalMode
}
/** A change in progress or awaiting recovery; the committed mode remains separate. */
export interface ApprovalModeChange {
  /** Correlated action identifier. */
  requestId: string
  /** Requested preset, kept separate from the committed mode during recovery. */
  requestedMode: ApprovalMode
  /** Turn admission state. */
  status: "changing" | "recovery_required"
}
/** Exact receiver authority and physical stream identity. */
export interface RecordScope {
  /** Validated sync-engine Id, at most 128 UTF-8 bytes. */
  receiver: string
  /** Validated sync-engine Id, at most 128 UTF-8 bytes. */
  origin: string
  /** Validated sync-engine Id, at most 128 UTF-8 bytes. */
  stream: string
  /** Validated sync-engine Id, at most 128 UTF-8 bytes. */
  incarnation: string
  /** Validated sync-engine Id, at most 128 UTF-8 bytes. */
  schema: string
  /** Validated sync-engine Id, at most 128 UTF-8 bytes. */
  accessEpoch: string
}
/** Fixed target page after a downloaded checkpoint. */
export interface RecordPageRequest {
  /** Exact authorized receiver and physical stream identity. */
  scope: RecordScope
  /** Last downloaded position, as canonical unsigned decimal. */
  after: string
  /** Captured committed head for this pass, as canonical unsigned decimal. */
  target: string
  /** Maximum returned records, from one through the product bound. */
  maxRecords: number
  /** Maximum aggregate decoded physical payload bytes. */
  maxPayloadBytes: number
  /** Maximum decoded bytes in one physical record. */
  maxRecordBytes: number
}
/** One physical record; payload is canonical padded RFC 4648 base64. */
export interface RecordWireRecord {
  /** Dense physical position, starting at one. */
  position: string
  /** Immutable physical record identity. */
  id: string
  /** Canonical padded RFC 4648 base64 physical payload. */
  payload: string
}
/** Read a committed physical head under fresh receiver authority. */
export interface SessionsGetRecordsHeadParams {
  /** Session selected under authenticated ownership. */
  sessionId: string
  /** Positive current numeric receiver binding epoch. */
  accessEpoch: string
  /** Trusted receiver binding selector; the actual physical scope is returned by the authenticated head read. */
  receiverId: string
}
/** Committed head for the exact requested scope. */
export interface SessionsGetRecordsHeadResult {
  /** Exact scope for this committed head. */
  scope: RecordScope
  /** Committed terminal physical position, as canonical unsigned decimal. */
  head: string
}
/** Read a bounded page through a captured terminal target. */
export interface SessionsListRecordsParams {
  /** Session selected under authenticated ownership. */
  sessionId: string
  /** Positive current numeric receiver binding epoch. */
  accessEpoch: string
  /** Bounded fixed-target page request. */
  request: RecordPageRequest
}
/** Echoed request and bounded physical records. */
export interface SessionsListRecordsResult {
  /** Exact request echoed by the source. */
  request: RecordPageRequest
  /** One through sixteen contiguous physical records, validated before encoding. */
  items: RecordWireRecord[]
}
/** Typed refusal for bounded authorized record reads; transport loss is not a delivery acknowledgement. */
export const RecordReadErrorCode = {
  InvalidRequest: "invalid_request",
  NotSignedIn: "not_signed_in",
  NotAllowed: "not_allowed",
  WrongOwner: "wrong_owner",
  WrongReceiver: "wrong_receiver",
  StaleEpoch: "stale_epoch",
  Unverifiable: "unverifiable",
  IdentityChanged: "identity_changed",
  HistoryPruned: "history_pruned",
  RecordTooLarge: "record_too_large",
  TooLarge: "too_large",
  Busy: "busy",
  ReadTimeout: "read_timeout",
  SourcePreparing: "source_preparing",
} as const
export type RecordReadErrorCode =
  (typeof RecordReadErrorCode)[keyof typeof RecordReadErrorCode]
/** Stable creation-order key; absence conveys no deletion. */
export interface CatalogueEntryKey {
  /** Creation revision of this stable identity. */
  creation: string
  /** Stable owner catalogue identity; text is preserved unchanged. */
  id: string
}
/** Current catalogue descriptor or explicit retained deletion marker. */
export interface CatalogueDescriptor {
  /** Stable creation-order identity of this descriptor. */
  key: CatalogueEntryKey
  /** Current committed revision, possibly newer than the captured pass boundary. */
  revision: string
  /** Explicit retained deletion marker for this identity. */
  deleted: boolean
}
/** Saved finite pass; the receiver owns durable progress and validates echoed correlation. */
export interface CataloguePass {
  /** Exact authorized owner scope saved with this finite pass. */
  scope: RecordScope
  /** Last fully completed owner revision. */
  completed: string
  /** Fixed head captured when this finite pass began. */
  boundary: string
  /** Last committed stable key; omitted before the first page. */
  after?: CatalogueEntryKey
  /** Positive receiver generation; delayed responses must match the saved pass. */
  generation: string
}
/** Bounded creation-order descriptor request. */
export interface CatalogueManifestRequest {
  /** Saved finite pass whose boundary and cursor select the next descriptors. */
  pass: CataloguePass
  /** Maximum manifest entries; sync-engine owns the accepted bound. */
  maxEntries: number
}
/** Discover catalogue scope and head after fresh authenticated owner admission. */
export interface SessionsGetCatalogHeadParams {
  /** Server-bound receiver identity requesting this owner catalogue. */
  receiverId: string
  /** Positive current numeric receiver binding epoch. */
  accessEpoch: string
}
/** Server-selected owner stream, physical incarnation, and head. */
export interface SessionsGetCatalogHeadResult {
  /** Server-selected authorized owner scope, including current incarnation. */
  scope: RecordScope
  /** Current catalogue head as this receiver sees it: the latest revision among the sessions granted to it and its own grant changes. It moves on a grant, a revoke or a change to a granted session, never on the owner's other work. */
  head: string
}
/** Read a bounded manifest under exact freshly authorized scope. */
export interface SessionsListCatalogParams {
  /** Saved finite pass and requested descriptor count. */
  request: CatalogueManifestRequest
  /** Positive current numeric receiver binding epoch. */
  accessEpoch: string
}
/** Exact echoed request and current descriptors in stable creation order. */
export interface SessionsListCatalogResult {
  /** Returned request evidence retained for receiver core correlation. */
  request: CatalogueManifestRequest
  /** Current descriptors returned in stable creation order. */
  items: CatalogueDescriptor[]
  /** Whether eligible descriptors remain beyond this page. */
  hasMore: boolean
}
/** Resolve current value at the descriptor key and at least its revision. */
export interface SessionsGetCatalogEntryParams {
  /** Saved finite pass authorizing this descriptor resolution. */
  pass: CataloguePass
  /** Manifest descriptor naming the key and minimum revision to resolve. */
  descriptor: CatalogueDescriptor
  /** Maximum decoded payload bytes; sync-engine owns the accepted bound. */
  maxPayloadBytes: number
  /** Positive current numeric receiver binding epoch. */
  accessEpoch: string
}
/** Exact request correlation and current equal-or-newer value; no truncation. */
export interface SessionsGetCatalogEntryResult {
  /** Returned pass evidence retained for receiver correlation. */
  pass: CataloguePass
  /** Returned requested descriptor evidence retained for receiver correlation. */
  descriptor: CatalogueDescriptor
  /** Current descriptor corresponding to the returned value or deletion marker. */
  entry: CatalogueDescriptor
  /** Base64 current metadata payload; empty for a retained deletion marker. */
  payload: string
}
/** Typed catalogue admission, source, capacity, and transport refusals. */
export const CatalogueReadErrorCode = {
  InvalidRequest: "invalid_request",
  NotSignedIn: "not_signed_in",
  NotAllowed: "not_allowed",
  WrongOwner: "wrong_owner",
  WrongReceiver: "wrong_receiver",
  StaleEpoch: "stale_epoch",
  Unverifiable: "unverifiable",
  IdentityChanged: "identity_changed",
  SourceUnavailable: "source_unavailable",
  OversizedEntry: "oversized_entry",
  ReadTimeout: "read_timeout",
  TooLarge: "too_large",
  Busy: "busy",
} as const
export type CatalogueReadErrorCode =
  (typeof CatalogueReadErrorCode)[keyof typeof CatalogueReadErrorCode]
/** Discover the native phone endpoint and canonical consent under the current authenticated bootstrap session. */
export interface PhonesGetEndpointParams {}
/** Exact original authenticated bootstrap linkage. These public identifiers describe correlation; the server reconstructs current authority independently. */
export interface PhoneOwnerSource {
  /** Original session owner. */
  ownerId: string
  /** Original organization. */
  organizationId: string
  /** Original membership. */
  membershipId: string
  /** Original gateway audience. */
  audience: string
  /** Original public bootstrap credential identifier; not a token. */
  credentialId: string
  /** Composition-resolved original gateway resource. */
  resourceId: string
}
/** Complete ordered consent published by Auth. The envelope admits bounded grants; Auth owns the exact class, actions, order and resource correspondence. */
export interface PhoneConsent {
  /** Canonical access class returned by discovery. */
  class: string
  /** Complete canonical ordered action/resource set. No singular grant alias. */
  grants: ProductGrant[]
}
/** Authenticated discovery facts for signing one original phone authorization. No endpoint is inferred from a product address. */
export interface PhoneDiscovery {
  /** Original bootstrap identity and gateway resource. */
  source: PhoneOwnerSource
  /** Explicit usable numeric SocketAddr destination, as composed by the gateway. Auth validates the numeric address; the wire envelope bounds its text. */
  nativeEndpoint: string
  /** Exact gateway TLS SPKI bytes; Auth validates its key grammar. */
  gatewayKey: number[]
  /** Canonical complete consent returned by Auth. */
  consent: PhoneConsent
}
/** One immutable signed original. Auth validates nonzero request identity, endpoint, pin and canonical consent before effects. */
export interface PhoneOriginal {
  /** Original allocated nonzero request UUID bytes, retained through lost replies. */
  requestId: number[]
  /** Exact discovery included in the signed original. */
  discovery: PhoneDiscovery
  /** Exact permanent device public key. No private key is published. */
  deviceKey: number[]
}
/** Authorize this exact signed original under fresh bootstrap management and complete consent admission. Exact replay rejoins the same original. */
export interface PhonesAuthorizeParams {
  /** Original to verify and persist before activation. */
  original: PhoneOriginal
  /** Ed25519 signature of the Auth-owned original transcript. */
  signature: number[]
}
/** Find or rejoin only this exact original in the current bootstrap namespace. Digest mismatch or another source cannot disclose or activate it. */
export interface PhonesGetAuthorizationParams {
  /** Original request UUID bytes. */
  ofRequestId: number[]
  /** SHA-256 digest computed by the cryptographic owner from the original transcript. */
  originalDigest: number[]
}
/** Complete historical status of one original phone authorization. Auth constructs phase, receiver, credential and cleanup together; historical activation is not current read/write authority. */
export interface PhoneAuthorizationStatus {
  /** Exact stored signed original, including complete consent. */
  original: PhoneOriginal
  /** Auth-computed digest of this original transcript. */
  originalDigest: number[]
  /** Original invitation identity. */
  invitationId: number[]
  /** Original immutable consent identity. */
  consentId: number[]
  /** Original consent generation. */
  generation: number
  /** Original creation time, Unix milliseconds. */
  createdAtMs: number
  /** Original exclusive expiry, Unix milliseconds. */
  expiresAtMs: number
  /** Auth-owned current enrollment phase. */
  phase: PairingOwnerPhase
  /** Public issued or reserved device credential identifier, once known. */
  credentialId?: string
  /** Original receiver and access epoch, once known. */
  receiver?: PairingReceiver
  /** First terminal cause and initiator, once ended. */
  terminal?: PairingTerminal
  /** Whether original physical cleanup remains owed. */
  cleanupPending: boolean
  /** Typed activation interruption, when present. */
  activationStopped?: PairingActivationStop
}
/** Who an invitation enrolls. device: one of the owner's own devices; its credential acts as the owner and reads what is shared with it. ownerPhone: the owner's own phone; its credential acts as the owner over every session the owner has, now and later, reading and writing as the owner phone purpose allows, with no per-session share. gateway: a peer gateway that reads; its credential names a principal of kind gateway, identified by the key it pinned at pairing, and holds only the sessions.get grant. All three use the same enrollment and listener; the choice is bound into the enrollment and cannot be changed by the enrolling side. */
export const PairingEnrollee = {
  Device: "device",
  OwnerPhone: "ownerPhone",
  Gateway: "gateway",
} as const
export type PairingEnrollee = (typeof PairingEnrollee)[keyof typeof PairingEnrollee]
/** Wire input for pairings.create. The owner, organization and gateway come from the connection, never from the request. */
export interface PairingsCreateParams {
  /** Immutable attribution choice for a peer gateway. This adds no capability and does not change enrollment class; absent means false. */
  samePerson?: boolean
  /** Who the invitation enrolls; absent means device. */
  enrollee?: PairingEnrollee
}
/** Wire input for pairings.get, pairings.deny and pairings.cancel: the invitation the owner names. The owner, organization and gateway come from the connection, never from the request. */
export interface PairingInvitationParams {
  /** Random identity of the invitation, as its bytes. */
  invitationId: number[]
}
/** Wire input for pairings.approve. Approval records consent to this exact key, then stages, pairs a receiver and publishes the device's credential. */
export interface PairingsApproveParams {
  /** Random identity of the invitation, as its bytes. */
  invitationId: number[]
  /** The exact device key the owner was shown as claimed, as its bytes. Any other key is refused. */
  deviceKey: number[]
}
/** Where an enrollment stands. available: a device can present the code. claimed: one device key completed the code exchange. approved: the owner consented to that key. staging: a credential and receiver are being prepared for it. active: the credential is issued; this is historical enrollment, not read authority. terminal: ended; see terminal. */
export const PairingOwnerPhase = {
  Available: "available",
  Claimed: "claimed",
  Approved: "approved",
  Staging: "staging",
  Active: "active",
  Terminal: "terminal",
} as const
export type PairingOwnerPhase = (typeof PairingOwnerPhase)[keyof typeof PairingOwnerPhase]
/** The first cause that ended the enrollment, kept across later cleanup. */
export const PairingTerminalCause = {
  CredentialRevoked: "credential_revoked",
  Denied: "denied",
  Cancelled: "cancelled",
  Expired: "expired",
  Restarted: "restarted",
  SignedOut: "signed_out",
} as const
export type PairingTerminalCause =
  (typeof PairingTerminalCause)[keyof typeof PairingTerminalCause]
/** Who ended the enrollment: the local operator, an authenticated principal, the enrolling device, or the gateway itself (expiry, restart). */
export const PairingInitiatorKind = {
  LocalOperator: "local_operator",
  Principal: "principal",
  Device: "device",
  System: "system",
} as const
export type PairingInitiatorKind =
  (typeof PairingInitiatorKind)[keyof typeof PairingInitiatorKind]
/** The actor that ended an enrollment. Exactly the field its kind names is present. */
export interface PairingInitiator {
  /** Which kind of actor. */
  kind: PairingInitiatorKind
  /** The principal, when kind is principal. */
  principalId?: string
  /** The device key, when kind is device. */
  deviceKey?: number[]
}
/** How an enrollment ended. */
export interface PairingTerminal {
  /** First cause that ended the enrollment. */
  cause: PairingTerminalCause
  /** Who caused it. */
  initiator: PairingInitiator
}
/** Receiver paired for an enrollment, with the access epoch of its original pair receipt; absent before a receiver is paired. */
export interface PairingReceiver {
  /** Receiver the device's reads are admitted through. */
  receiverId: string
  /** Receiver access epoch recorded with the enrollment. */
  accessEpoch: number
}
/** An owner's view of one enrollment. This is historical enrollment, not read authority: every later read is authorized again. */
export interface PairingOwnerStatus {
  /** The immutable choice saved on a peer-gateway invitation, including false. Omitted for other enrollment classes and by older gateways; absence is unknown, not an inferred false choice. This is historical consent, not proof that a person link has committed or that a read is authorized. */
  samePerson?: boolean
  /** Random identity of the invitation, as its bytes. */
  invitationId: number[]
  /** Identity of the immutable consent the invitation carries. */
  consentId: number[]
  /** Consent generation the device enrolls under. */
  generation: number
  /** Fixed class of access the consent is for, which also says who it enrolls: gateway-session-read for one of the owner's devices, peer-gateway-session-read for a peer gateway that reads, peer-gateway-environment-serve for a peer gateway or worker that serves as an environment. */
  class: string
  /** The exact action and resource the consent covers. */
  grant: ProductGrant
  /** When the invitation was created, Unix milliseconds. */
  createdAtMs: number
  /** Exclusive deadline for presenting the code, Unix milliseconds. */
  expiresAtMs: number
  /** Where the enrollment stands. */
  phase: PairingOwnerPhase
  /** The device key that claimed the invitation, once one has. Approval must name exactly this key. */
  claimedDeviceKey?: number[]
  /** Credential reserved for the device, once staging has begun. */
  credentialId?: string
  /** Receiver recorded for the enrollment, once known. */
  receiver?: PairingReceiver
  /** How the enrollment ended, when phase is terminal. */
  terminal?: PairingTerminal
  /** Whether physical cleanup of a staged receiver is still owed. Read from the record, never stored separately. */
  cleanupPending: boolean
  /** Present when a phone signed in to this gateway's Nessa Cloud account asked to pair, rather than a device redeeming a code. The account check proves who asked; approval still names claimedDeviceKey. */
  introduction?: PairingIntroduction
}
/** How a phone signed in to Nessa Cloud introduced itself. */
export interface PairingIntroduction {
  /** Where the introduction came from: a phone signed in to the same Nessa Cloud account. */
  source: "nessaCloud"
  /** The name the phone gave for itself, checked against the device directory's name rules. */
  deviceName: string
  /** The phone's platform. */
  platform: "ios"
  /** The phone's Nessa Cloud key, as its bytes: the signing key the account's device list names for it. Approval names claimedDeviceKey, never this key. */
  phoneKey: number[]
}
/** Phones waiting for the owner's Allow. A later event replaces this one; an empty list means none are waiting. */
export interface PairingWaiting {
  /** Every introduced enrollment still waiting for the owner (phase claimed), oldest first. At most the gateway's open introduction cap, so the list is always whole. */
  items: PairingOwnerStatus[]
}
/** Why an approval stopped before active. retryable: a failure that can clear (storage, receiver or worker unavailable, another approval of the same enrollment in progress, or the owner's connection expired or membership is inactive, cleared by signing in again or an admin re-enabling the membership); approving again continues from status. permanent: approving again would stop the same way (the receiver no longer holds the pairing, the owner no longer holds the grant, a conflicting record); cancel the enrollment and pair again. */
export const PairingActivationStop = {
  Retryable: "retryable",
  Permanent: "permanent",
} as const
export type PairingActivationStop =
  (typeof PairingActivationStop)[keyof typeof PairingActivationStop]
/** Result of pairings.approve: the enrollment after approval and activation, and why activation stopped if it did. */
export interface PairingsApproveResult {
  /** The enrollment as it now stands. The approval itself is committed whatever else happened. */
  status: PairingOwnerStatus
  /** Present when activation or its next person-attribution write stopped. The credential may already be Active; approving again retries the owed link without another credential or receiver. */
  activationStopped?: PairingActivationStop
}
/** Result of pairings.create: a code for one device, valid until status.expiresAtMs. */
export interface PairingsCreateResult {
  /** The one-time code in its grouped display form, two groups joined by a hyphen. Shown once: it is not stored and cannot be read again. A lost code means cancelling the invitation and creating another. */
  code: string
  /** The invitation as committed. */
  status: PairingOwnerStatus
}
/** Result of pairings.list: the enrollments an owner can still act on, without any code. */
export interface PairingsListResult {
  /** All unfinished enrollments visible to the caller are included. */
  complete: true
  /** The caller's unfinished enrollments, including ended ones still owed cleanup. Bounded by the registry's configured capacity rather than a wire constant. */
  items: PairingOwnerStatus[]
}
/** Turn native linking on or off for this gateway. The gateway saves the choice in its config.json and, when the running gateway does not already match it, restarts itself to apply it. Turning it on keeps a listen address already named there, or names 127.0.0.1:47650; turning it off keeps the native settings and marks them off. */
export interface PairingsSetLinkingParams {
  /** True turns native linking on; false turns it off. Sending the same value again changes nothing, so a retry is safe. */
  enabled: boolean
}
/** How the choice takes effect. unchanged: the running gateway already matches it. restarting: the gateway is restarting itself now; the connection closes and reconnects to a gateway that matches it. A signal that stops the gateway before it restarts wins: it stays stopped, and the choice applies the next time it starts. */
export const PairingLinkingApply = {
  Unchanged: "unchanged",
  Restarting: "restarting",
} as const
export type PairingLinkingApply =
  (typeof PairingLinkingApply)[keyof typeof PairingLinkingApply]
/** Result of pairings.setLinking. */
export interface PairingsSetLinkingResult {
  /** The saved choice. */
  enabled: boolean
  /** How the saved choice takes effect. */
  applies: PairingLinkingApply
}
/** How the web tunnel is carried. quick: a free Cloudflare quick tunnel at a random trycloudflare.com address, which changes whenever cloudflared starts again (it is kept running across gateway restarts, so it changes only when cloudflared itself has to start again). named: a tunnel made in the person's Cloudflare account, at their own hostname, which never changes. */
export const PairingTunnelMode = { Quick: "quick", Named: "named" } as const
export type PairingTunnelMode = (typeof PairingTunnelMode)[keyof typeof PairingTunnelMode]
/** Turn the web tunnel on or off for this gateway, so a paired phone reaches it from anywhere. Needs native linking on. The gateway saves the choice in its config.json (the token in a private file beside its state, never in config.json) and, when the running gateway does not already match it, restarts itself to apply it. A field left out keeps what is saved. */
export interface PairingsSetTunnelParams {
  /** True turns the tunnel on; false turns it off and keeps its other settings. Sending the same request again changes nothing, so a retry is safe. */
  enabled: boolean
  /** Quick or named. Left out, the saved mode, or quick when none is saved. */
  mode?: PairingTunnelMode
  /** A named tunnel's public address, https://host or https://host:port, with no path. Left out, the saved one. */
  hostname?: string
  /** A named tunnel's token from Cloudflare's dashboard: printable ASCII with no spaces. Left out, the saved one. It is never sent back. */
  token?: string
}
/** Result of pairings.setTunnel. */
export interface PairingsSetTunnelResult {
  /** The saved choice. */
  enabled: boolean
  /** The saved mode. */
  mode: PairingTunnelMode
  /** How the saved choice takes effect. */
  applies: PairingLinkingApply
}
/** Where the running gateway's tunnel stands. off: this run has no tunnel. starting: it is being started, or started again. ready: it answers at address. failed: the last attempt failed for failure; it is tried again. */
export const PairingTunnelStatus = {
  Off: "off",
  Starting: "starting",
  Ready: "ready",
  Failed: "failed",
} as const
export type PairingTunnelStatus =
  (typeof PairingTunnelStatus)[keyof typeof PairingTunnelStatus]
/** Result of pairings.getTunnel: the saved tunnel setting and the running tunnel. The token is never included. */
export interface PairingsGetTunnelResult {
  /** Whether the saved setting turns the tunnel on. */
  enabled: boolean
  /** The saved mode, quick when none is saved. */
  mode: PairingTunnelMode
  /** The saved named tunnel's address, when one is saved. */
  hostname?: string
  /** Whether a named tunnel's token is saved. */
  hasToken: boolean
  /** The loopback address the tunnel forwards to: where a named tunnel's public hostname must point in Cloudflare's dashboard, as http://<ingress>. */
  ingress: string
  /** The running tunnel's status. */
  status: PairingTunnelStatus
  /** The running tunnel's public address, when it is ready. */
  address?: string
  /** Why the last attempt failed, when status is failed: unsupported (no pinned cloudflared for this machine), download, unverified (the download did not match its pin), storage, token, ingress (the loopback ingress could not be bound), start or not_ready. */
  failure?: string
  /** The relay this gateway serves through in this run, the same one gateway.getReach gives a paired device: a relay's `host:port`, at most 255 UTF-8 bytes (`x-utf8MaxBytes`; `maxLength` counts code points and is only a coarse bound). Absent: this run serves through no relay. */
  relay?: string
}
/** What one machine reports about itself: its name, system and how busy it is. The gateway reads its own. */
export interface DeviceMachine {
  /** The machine's own name for itself; empty when it has none. */
  hostname: string
  /** The operating system family: macos, linux, windows, … */
  os: string
  /** The system's version, e.g. 15.4 or 24.04; empty when unknown. */
  osVersion: string
  /** The processor architecture: aarch64, x86_64, … */
  arch: string
  /** Logical processors. */
  cpus: number
  /** Processor use across all of them, in thousandths. */
  cpuPermille: number
  /** Memory installed. */
  memoryTotalBytes: number
  /** Memory in use; never more than memoryTotalBytes. */
  memoryUsedBytes: number
  /** Size of every disk in disks together. */
  diskTotalBytes: number
  /** Space used on them together; never more than diskTotalBytes. */
  diskUsedBytes: number
  /** Each local disk, once however many volumes share it, the root first. Absent or empty when none could be read. */
  disks?: DeviceDisk[]
}
/** One local disk of a machine. */
export interface DeviceDisk {
  /** Where it is mounted, e.g. / or /Volumes/Archive. */
  mount: string
  /** Its size. */
  totalBytes: number
  /** Space used on it; never more than totalBytes. */
  usedBytes: number
}
/** Result of machines.getOverview: this gateway's own machine (the hub) and where its native listener is bound. Every gateway runs only its own agents (ADR 1417); another computer runs a gateway of its own. */
export interface MachinesGetOverviewResult {
  /** The machine this gateway runs on, on the first page (one asked with no after); absent on later pages and when it cannot be read. */
  hub?: DeviceMachine
  /** Where this gateway's native listener, which paired devices dial, is bound: host:port, [v6]:port for IPv6. Absent while native linking is off. A loopback host means only this machine can reach it. */
  listening?: string
}
/** Select the configured project binding for a supervised handshake. */
export interface ProviderProjectBinding {
  /** The project on the caller's personal board. */
  projectId: string
  /** Public registration identifier configured on this gateway. It cannot select a program or scope. */
  providerId: string
}
/** Request done for a version of a provider issue. A repeat checks the receipt. */
export interface IssueProvidersCloseIssueParams {
  projectId: string
  ifSourceRevision: number
  issueId: string
  closeToken: string
}
export const ProviderCloseOutcome = {
  Applied: "applied",
  Conflict: "conflict",
  Unknown: "unknown",
  Unapplied: "unapplied",
} as const
export type ProviderCloseOutcome =
  (typeof ProviderCloseOutcome)[keyof typeof ProviderCloseOutcome]
/** Reconcile unknown outcomes upstream. Sync to refresh the board. */
export interface IssueProvidersCloseIssueResult {
  outcome: ProviderCloseOutcome
}
/** Check one registration without changing the board source. */
export interface IssueProvidersCheckParams {
  /** Required for a project-bound registration. Omit for an unbound registration. */
  binding?: ProviderProjectBinding
}
/** The result of a single supervised issue provider handshake. This conveys no authorization to read or sync. */
export interface IssueProvidersCheckResult {
  /** The configured provider reported read support for a shareable scope. */
  readable: boolean
}
/** Result of gateway.getActivity: what runs on this gateway now, whoever started it. Every other list is scoped to the caller's own sessions and terminals; this one counts all of them, so a cloud box is never put to sleep under work another credential started. */
export interface GatewayGetActivityResult {
  /** True while any count below is above zero. */
  busy: boolean
  /** Sessions opening, or open with a turn running, queued, or waiting on a review. */
  runningSessions: number
  /** Background commands an agent started that have not ended. */
  backgroundCommands: number
  /** MCP App tool calls under way, whatever their agent is doing. */
  appCalls: number
  /** Terminals open, or still starting, whose program has not ended. */
  openTerminals: number
}
/** Result of gateway.drain: whether this gateway stopped admitting work because nothing ran. A Cloud Box is stopped only after a drained answer, and reopened (gateway.reopen) when the stop does not happen. Drained, it refuses or holds every new command and terminal until gateway.reopen or until it stops. */
export interface GatewayDrainResult {
  /** True when nothing ran and admission is now closed; false when something ran, and nothing changed. */
  drained: boolean
  activity: GatewayGetActivityResult
}
/** Why the gateway refused a credential method or credentials.createLoginCode it dispatched. credential_conflict: the request id was used for something else, the principal may not hold what was asked, or an older credential of the same webhook must be revoked first. credential_capacity: the store keeps as many as it may. credential_not_found: no such credential, or a login code nobody claimed. display_name_required: a new person needs a name. credential_store_unavailable: the store could not be read or written. audit_unavailable: the credential is revoked, but the paired device's secret could not be recorded as revoked. browser_login_codes_full: too many login codes wait to be claimed. */
export const CredentialErrorCode = {
  AuditUnavailable: "audit_unavailable",
  BrowserLoginCodesFull: "browser_login_codes_full",
  CredentialCapacity: "credential_capacity",
  CredentialConflict: "credential_conflict",
  CredentialNotFound: "credential_not_found",
  CredentialStoreUnavailable: "credential_store_unavailable",
  DisplayNameRequired: "display_name_required",
} as const
export type CredentialErrorCode =
  (typeof CredentialErrorCode)[keyof typeof CredentialErrorCode]
/** Result of credentials.createLoginCode: a one-time login code for a browser, shown once. The page posts it to POST /browser/claim within two minutes, which spends it, mints the browser credential named here, and signs the page in. A code nobody claims leaves no credential. Revoking credentialId with credentials.revoke ends the browser's session. */
export interface CredentialsCreateLoginCodeResult {
  /** The code, 64 lowercase hexadecimal characters. Pass it to the page in the URL fragment (#login=<code>), never in a query or a command line. */
  code: string
  /** The credential a claim of this code mints: machines.read, agents.read and every permission of a person's own work, on this gateway, the same as nessa auth token issues. */
  credentialId: string
  /** Exclusive Unix seconds after which the code is refused. */
  expiresAtSeconds: number
}
/** Result of gateway.getHealth: whether this gateway is ready to work, and since when. */
export interface ServerHealthResult {
  /** Whether the health probe succeeded. */
  ok: boolean
  /** Current runtime availability reported by the gateway. */
  runtimeStatus: GatewayRuntimeStatus
  /** Time since server startup in milliseconds. */
  uptimeMs: number
  /** Read-only namespace webhook status when configured. No recipient, credential or session identifiers are disclosed. */
  webhook?: WebhookStatus
}
/** Server-reported runtime availability states. */
export const GatewayRuntimeStatus = {
  Ready: "ready",
  Starting: "starting",
  Unavailable: "unavailable",
  Error: "error",
} as const
export type GatewayRuntimeStatus =
  (typeof GatewayRuntimeStatus)[keyof typeof GatewayRuntimeStatus]
/** What a gateway's one configured webhook is doing. */
export interface WebhookStatus {
  pendingOutcome: WebhookPendingOutcome
  nativeMutations: WebhookNativeMutations
  /** Most recent non-attempt refusal in this process; it can remain after progress and is not current authority or a delivery outcome. */
  lastRefusal?: WebhookRefusal
}
/** Retained local settlement work; response does not itself confirm durable publication. */
export const WebhookPendingOutcome = {
  None: "none",
  Unposted: "unposted",
  Response: "response",
} as const
export type WebhookPendingOutcome =
  (typeof WebhookPendingOutcome)[keyof typeof WebhookPendingOutcome]
/** Native webhook mutation admission. A retained attempt excludes native mutations through consumed settlement acknowledgement; canonical revoke and unshare are independent. */
export const WebhookNativeMutations = {
  Available: "available",
  TemporarilyUnavailable: "temporarily-unavailable",
  Stopped: "stopped",
} as const
export type WebhookNativeMutations =
  (typeof WebhookNativeMutations)[keyof typeof WebhookNativeMutations]
/** A refusal before a transport attempt; it neither consumes an attempt nor means revocation. */
export const WebhookRefusal = {
  PreparationBusy: "preparation-busy",
  PreparationUnavailable: "preparation-unavailable",
  PreparationTimedOut: "preparation-timed-out",
  DestinationRefused: "destination-refused",
  AdmissionUnavailable: "admission-unavailable",
  SourceUnavailable: "source-unavailable",
} as const
export type WebhookRefusal = (typeof WebhookRefusal)[keyof typeof WebhookRefusal]
/** Result of previews.open: the ticket a preview connection opens with. It is taken once and soon ends. */
export interface PreviewOpenResult {
  /** The ticket, sent in the address of the preview connection. */
  ticket: string
}
/** Result of gateway.getReach: the addresses this gateway can be reached at beyond the local network, for a paired device to keep. */
export interface GatewayGetReachResult {
  /** The web tunnel's public address, https://host[:port], when a tunnel is ready; null otherwise. Open wss://<host>/native and speak the native connection inside its binary messages. */
  tunnel: string | null
  /** The relay this gateway serves through in this run: a relay's `host:port`, the host a name or an address (an IPv6 one in brackets), at most 255 UTF-8 bytes (`x-utf8MaxBytes`; `maxLength` counts code points and is only a coarse bound). A paired device keeps it and asks it for the gateway by key when the local network does not answer. It carries no trust: the gateway must still present its pinned key through it. Absent: this run serves through no relay, so the device asks none. */
  relay?: string
}
/** Why the gateway refused a pairing method it dispatched. not_supported: native pairing is off in this gateway's configuration. pairing_not_found: no such invitation. pairing_slot_occupied: an invitation is already open; cancel it first. pairing_limit_reached: too many unfinished enrollments. pairing_conflict: the request names a different key or outcome than the one recorded. pairing_ineligible: the enrollment cannot take this step now (expired, ended, or not yet claimed). busy: another create is running; or, for pairings.setLinking and pairings.setTunnel, config.json is locked by another change or the gateway is already restarting or stopping, and nothing was saved. unavailable: storage or a worker failed; retry later. pairing_address_in_use: pairings.setLinking could not turn linking on because its listen address cannot be bound on this machine (another program holds the port, or the address is not one of this machine's); nothing was saved. audit_unavailable: pairings.setLinking could not keep the change's audit record; if that was before the change nothing was saved, and if after it the choice is saved and the gateway did not restart, so it applies the next time the gateway starts (read the state again to see which). pairings.setTunnel refuses with the same codes: busy and unavailable as above, pairing_address_in_use when the tunnel's loopback ingress cannot be bound, and audit_unavailable as above. pairing_linking_off: pairings.setTunnel cannot turn the tunnel on while native linking is off; nothing was saved. pairing_tunnel_incomplete: a named tunnel needs a hostname and a token, given or saved; nothing was saved. */
export const PairingErrorCode = {
  NotSupported: "not_supported",
  PairingNotFound: "pairing_not_found",
  PairingSlotOccupied: "pairing_slot_occupied",
  PairingLimitReached: "pairing_limit_reached",
  PairingConflict: "pairing_conflict",
  PairingIneligible: "pairing_ineligible",
  Busy: "busy",
  Unavailable: "unavailable",
  PairingAddressInUse: "pairing_address_in_use",
  AuditUnavailable: "audit_unavailable",
  PairingLinkingOff: "pairing_linking_off",
  PairingTunnelIncomplete: "pairing_tunnel_incomplete",
} as const
export type PairingErrorCode = (typeof PairingErrorCode)[keyof typeof PairingErrorCode]
/** The GitHub account a sign-in belongs to. */
export interface GithubAccount {
  /** GitHub's numeric id for the account, which never changes. */
  id: number
  /** The account's login, which can change. */
  login: string
}
/** Where the gateway's GitHub sign-in stands. signed_out: no token is held, and agents are given none. connecting: a code is waiting for the person to enter it on GitHub. connected: a token is held and every agent opened from now on is given it. */
export const GithubConnectState = {
  SignedOut: "signed_out",
  Connecting: "connecting",
  Connected: "connected",
} as const
export type GithubConnectState =
  (typeof GithubConnectState)[keyof typeof GithubConnectState]
/** Why the latest sign-in ended without signing in. expired: the code ran out before it was entered. denied: the person refused it on GitHub. cancelled: it was cancelled here. rejected: GitHub refused the Nessa app itself. unreachable: GitHub could not be reached. store_unavailable: the token could not be kept, or a kept one could not be read at startup. audit_unavailable: its record could not be kept, so the token was dropped. */
export const GithubConnectEnd = {
  Expired: "expired",
  Denied: "denied",
  Cancelled: "cancelled",
  Rejected: "rejected",
  Unreachable: "unreachable",
  StoreUnavailable: "store_unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type GithubConnectEnd = (typeof GithubConnectEnd)[keyof typeof GithubConnectEnd]
/** The code a sign-in waits for. */
export interface GithubCode {
  /** What the person enters on GitHub. */
  userCode: string
  /** Where they enter it. */
  verificationUri: string
  /** Whole seconds left before the code expires, when this was answered. */
  expiresInSeconds: number
}
/** Live delivery is opted in for this gateway's signed-in GitHub account. Gaps report expired catch-up history; they are not acknowledged automatically. */
export interface GithubLiveEvents {
  enabled: boolean
  repositories: number
  gaps: number
}
export interface GithubSetLiveEventsParams {
  enabled: boolean
  /** Explicit acknowledgement of missing history, continue within retained events. */
  acceptGaps?: boolean
}
/** Result of github.getStatus, github.connect, github.cancelConnect and github.disconnect: where the gateway's GitHub sign-in stands now. The gateway signs in through the Nessa GitHub App with the device flow, keeps the token in its passphrase-protected local vault, and gives it to each agent it opens from then on as GH_TOKEN and a git credential helper for https://github.com. */
export interface GithubConnection {
  /** Where the sign-in stands. */
  state: GithubConnectState
  /** Present when this build stage has a live relay configured. */
  liveEvents?: GithubLiveEvents
  /** Present exactly when connected. */
  account?: GithubAccount
  /** Present exactly when connecting. */
  code?: GithubCode
  /** When signed out: why the latest sign-in ended, until another starts. Absent when there was none, or after a disconnect. */
  last?: GithubConnectEnd
  /** The gateway could not keep the last change in its audit, and that change still stands. With last: how the attempt ended. Connected: a sign-out that failed. Signed out with no last: the sign-out. Absent when it is on record, and with last audit_unavailable, which already says so. */
  unrecorded?: true
  /** Where the person chooses the repositories the Nessa app may use. A token reaches only those. */
  installUrl: string
}
/** Why the gateway refused a github method. not_supported: this gateway signs in to nothing (no agents run here). github_unreachable: github.connect could not reach GitHub for a code; nothing started. github_rejected: GitHub refused the Nessa app; nothing started. unavailable: the encrypted local vault could not complete the requested sign-in operation; a sign-in that was held is still held. audit_unavailable: a record could not be kept; before a change nothing changed, and after github.disconnect deleted the token or github.cancelConnect stopped the code, that stands (read github.getStatus). github_not_connected: no GitHub sign-in to read with (github.listRepositories). */
export const GithubErrorCode = {
  NotSupported: "not_supported",
  GithubUnreachable: "github_unreachable",
  GithubRejected: "github_rejected",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
  GithubLiveUnavailable: "github_live_unavailable",
  GithubLiveLimitReached: "github_live_limit_reached",
  VaultLocked: "vault_locked",
  GithubNotConnected: "github_not_connected",
} as const
export type GithubErrorCode = (typeof GithubErrorCode)[keyof typeof GithubErrorCode]
/** A repository the Nessa GitHub app can read for this sign-in. */
export interface GithubRepository {
  /** GitHub's numeric repository id. */
  id: number
  /** owner/repository. */
  fullName: string
  /** Whether only people GitHub lets in can see it. */
  private: boolean
  /** Whether GitHub has it archived, read-only there. */
  archived: boolean
}
/** The repositories a project can take its issues from (github.listRepositories). Only reads GitHub. */
export interface GithubListRepositoriesResult {
  /** The repositories the app is installed on for this sign-in, by name. */
  items: GithubRepository[]
  /** False when there were more than this list holds. */
  complete: boolean
  /** Where the person adds repositories to the app. */
  installUrl: string
}
/** Parameters for github.getFeed. */
export interface GithubGetFeedParams {
  /** Optional owner/repository filter; when omitted, reads the most recently active repositories accessible to the GitHub sign-in. */
  repositories?: string[]
}
/** One CI check run on a pull request head commit. */
export interface GithubFeedCheckRun {
  /** Check run or status context name. */
  name: string
  /** Normalized check outcome. */
  status: "pass" | "fail" | "pending"
  /** Short summary or failure detail. */
  detail: string
  /** Elapsed runtime in seconds when completed. */
  durationSeconds?: number
  /** Link to the check run on GitHub. */
  url?: string
}
/** A GitHub issue shown in the unified Issues & Pull requests view. */
export interface GithubFeedIssue {
  /** Issue number within its repository. */
  number: number
  /** Repository full name in owner/repo form. */
  repository: string
  /** Issue title. */
  title: string
  /** Current GitHub issue state. */
  state: "open" | "closed"
  /** Label names attached to the issue. */
  labels: string[]
  /** Primary assignee login when assigned. */
  assignee?: string
  /** GitHub login of the issue author. */
  author: string
  /** Number of comments on the issue. */
  comments: number
  /** Linked pull request reference when known. */
  linkedPr?: string
  /** Issue creation timestamp in Unix milliseconds. */
  createdAtMs: number
  /** Last issue update timestamp in Unix milliseconds. */
  updatedAtMs: number
  /** Web URL of the issue on GitHub. */
  url: string
}
/** A GitHub pull request shown in the unified Issues & Pull requests view. */
export interface GithubFeedPull {
  /** Pull request number within its repository. */
  number: number
  /** Repository full name in owner/repo form. */
  repository: string
  /** Pull request title. */
  title: string
  /** Current pull request lifecycle state. */
  state: "open" | "draft" | "merged" | "closed"
  /** Aggregated review decision state. */
  review: "required" | "changes" | "approved"
  /** Requested or participating reviewer logins. */
  reviewers: string[]
  /** Rollup CI check status on the head commit. */
  checks: "pass" | "fail" | "pending"
  /** CI check runs on the head commit. Runs that do not fit the answer are left out, failing ones last; checks tells the outcome of all of them. */
  checkRuns: GithubFeedCheckRun[]
  /** GitHub login of the pull request author. */
  author: string
  /** Head branch name of the pull request. */
  branch: string
  /** Base target branch name of the pull request. */
  base: string
  /** Total added lines across the pull request diff. */
  additions: number
  /** Total deleted lines across the pull request diff. */
  deletions: number
  /** Linked issue number when referenced. */
  linkedIssue?: number
  /** True when GitHub reports merge conflicts against the base branch. */
  hasConflicts: boolean
  /** Number of comments on the pull request. */
  comments: number
  /** Label names attached to the pull request. */
  labels: string[]
  /** Pull request creation timestamp in Unix milliseconds. */
  createdAtMs: number
  /** Last pull request update timestamp in Unix milliseconds. */
  updatedAtMs: number
  /** Web URL of the pull request on GitHub. */
  url: string
}
/** Issues and pull requests read from the signed-in GitHub account (github.getFeed). */
export interface GithubGetFeedResult {
  /** Signed-in GitHub account login. */
  viewerLogin: string
  /** Repositories included in this feed. */
  repositories: string[]
  /** Issues returned in this feed snapshot. */
  issues: GithubFeedIssue[]
  /** Pull requests returned in this feed snapshot. */
  pullRequests: GithubFeedPull[]
  /** Repositories with open issues this feed leaves out; github.listIssues reads them. */
  moreIssuesIn: string[]
  /** Repositories with open pull requests this feed leaves out. */
  morePullRequestsIn: string[]
  /** True when the feed was trimmed to fit the frame or repository cap. */
  truncated: boolean
  /** Timestamp in Unix milliseconds when the feed was fetched. */
  fetchedAtMs: number
}
/** Parameters for github.listIssues. */
export interface GithubListIssuesParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** Which of the repository's issues to list. */
  state: "open" | "closed"
  /** Where the last answer stopped; from the first issue when left out. */
  after?: number
}
/** One part of a repository's issues (github.listIssues). */
export interface GithubListIssuesResult {
  /** The repository's issues, without its pull requests. Open ones newest first, closed ones last changed first. It can be empty while there is more. */
  items: GithubFeedIssue[]
  /** Send it back as after to read on; left out when there is nothing more. It counts entries, so an issue closed between two parts can move another out of what is read; a fresh listing has it. */
  next?: number
}
/** Parameters for github.getDescription. */
export interface GithubGetDescriptionParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** Issue or pull request number to read the description of. */
  number: number
}
/** What an issue or pull request says (github.getDescription). */
export interface GithubGetDescriptionResult {
  /** The Markdown its author wrote; empty when there is none. */
  body: string
  /** True when the end was left out to fit the answer. */
  truncated: boolean
}
/** Parameters for github.listComments. */
export interface GithubListCommentsParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** Issue or pull request number to read comments for. */
  number: number
}
/** A comment on a GitHub issue or pull request. */
export interface GithubFeedComment {
  /** GitHub numeric identifier of the comment. */
  id: number
  /** GitHub login of the comment author. */
  author: string
  /** Avatar image URL for the comment author when available. */
  authorAvatarUrl?: string
  /** Markdown body text of the comment. */
  body: string
  /** Comment creation timestamp in Unix milliseconds. */
  createdAtMs: number
  /** Last comment update timestamp in Unix milliseconds. */
  updatedAtMs: number
  /** Web URL of the comment on GitHub. */
  url: string
  /** Number of +1 reactions on the comment when reported. */
  likesCount?: number
}
/** Comments for a GitHub issue or pull request (github.listComments). */
export interface GithubListCommentsResult {
  /** Comments on the requested issue or pull request. */
  items: GithubFeedComment[]
  /** True when additional comments were omitted to fit the cap. */
  truncated: boolean
}
/** Parameters for github.addComment. */
export interface GithubAddCommentParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** Issue or pull request number to comment on. */
  number: number
  /** Markdown body text of the new comment. */
  body: string
}
/** Created comment returned by github.addComment. */
export interface GithubAddCommentResult {
  /** The newly created GitHub comment. */
  comment: GithubFeedComment
}
/** Parameters for github.addReaction. */
export interface GithubAddReactionParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** GitHub numeric identifier of the comment to react to. */
  commentId: number
  /** GitHub reaction content token to add. */
  content: "+1" | "-1" | "laugh" | "confused" | "heart" | "hooray" | "rocket" | "eyes"
}
/** Created reaction returned by github.addReaction. */
export interface GithubAddReactionResult {
  /** GitHub numeric identifier of the reaction. */
  id: number
  /** Reaction content token recorded by GitHub. */
  content: string
  /** True when a new reaction was created rather than already present. */
  created: boolean
}
/** Parameters for github.removeReaction. */
export interface GithubRemoveReactionParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** GitHub numeric identifier of the comment holding the reaction. */
  commentId: number
  /** GitHub numeric identifier of the reaction to remove. */
  reactionId: number
}
/** Result returned by github.removeReaction. */
export interface GithubRemoveReactionResult {
  /** True when the reaction was removed. */
  removed: boolean
}
/** Wire input for peerGateways.add. This gateway enrolls with its own native key, so the peer knows it as one principal however often it is enrolled. */
export interface PeerGatewaysAddParams {
  /** The peer gateway's native listen address, as an IP address and port (`192.0.2.7:7443`, `[2001:db8::7]:7443`). No name is resolved. */
  address: string
  /** The one-time code the peer's owner was shown for a gateway invitation, in its grouped display form. */
  code: string
  /** Where to ask for the peer when its address does not answer: a relay's `host:port`, the host a name or an address (an IPv6 one in brackets), at most 255 UTF-8 bytes (`x-utf8MaxBytes`; `maxLength` counts code points and is only a coarse bound). Looked up at each dial. It carries no trust: the peer must still present its pinned key through it. Enrollment itself always dials the address; the relay is kept for reading the peer afterwards. Absent: none. */
  relay?: string
}
/** Wire input for peerGateways.remove: the peer to forget, named by its key. */
export interface PeerGatewaysRemoveParams {
  /** The peer's key, as peerGateways.list shows it. */
  peerKey: number[]
}
/** Wire input for peerGateways.setRelay: set or clear the relay kept for a peer. A read of that peer in progress is stopped first, and the next read uses the new relay. */
export interface PeerGatewaysSetRelayParams {
  /** The peer's key, as peerGateways.list shows it. */
  peerKey: number[]
  /** Where to ask for the peer when its address does not answer: a relay's `host:port`, the host a name or an address (an IPv6 one in brackets), at most 255 UTF-8 bytes (`x-utf8MaxBytes`; `maxLength` counts code points and is only a coarse bound). Looked up at each dial. It carries no trust: the peer must still present its pinned key through it. Null clears it, so the peer is read only at its address. */
  relay: string | null
}
/** Wire input for peerGateways.setCopied: which of the peer's granted sessions to replicate, and how much of the local replica to keep. The peer is not dialed. */
export interface PeerGatewaysSetCopiedParams {
  /** The peer's key, as peerGateways.list shows it. */
  peerKey: number[]
  /** The granted sessions this gateway replicates from that peer, and keeps in its local replica. Empty follows none. Naming a session the peer did not grant does not grant it, and this list is not sent to the peer. */
  sessions: string[]
  /** How many bytes of that peer's local replica to keep. Changing the session list or this number drops the replica; the same choice again does not. 1048576 is the smallest replica, 268435456 the retained cache's own ceiling. */
  keepBytes: number
}
/** Result of peerGateways.setCopied. The grantor's catalogue is not in this result, and the peer is not told the rule. */
export interface PeerGatewaysSetCopiedResult {
  /** The peer the rule was stored for. */
  peerKey: number[]
  /** The sessions the stored rule replicates, in id order. */
  sessions: string[]
  /** The replica ceiling the stored rule keeps. */
  keepBytes: number
  /** The local replica was dropped because the rule changed. False when the stored rule was already this choice. */
  replicaReset: boolean
}
/** Where this gateway's enrollment with a peer stands, as this gateway last heard. pending: claimed, waiting on the peer's owner to approve, or not yet confirmed. active: the peer issued this gateway a credential. revoked: the peer ended the enrollment (its owner revoked the credential, or denied, cancelled or let expire the claim), its retained cache is removed and it is no longer read; only peerGateways.remove helps. unreadable: the peer's record is there but this build cannot read it, or it was made with a key that is no longer this gateway's; only peerGateways.remove helps. */
export const PeerPhase = {
  Pending: "pending",
  Active: "active",
  Revoked: "revoked",
  Unreadable: "unreadable",
} as const
export type PeerPhase = (typeof PeerPhase)[keyof typeof PeerPhase]
/** One peer gateway this gateway enrolled into. Result of peerGateways.add, peerGateways.setRelay and peerGateways.remove; peerGateways.list adds sync for a pending or active peer. */
export interface PeerGateway {
  /** The peer's key: what identifies the peer, whatever address it answers at. Its TLS key is pinned to exactly this. */
  peerKey: number[]
  phase: PeerPhase
  /** The address that last answered as this peer. Absent when the record is unreadable. */
  address?: string
  /** The relay this gateway asks for the peer at when its address does not answer. Absent when none is set, or the record is unreadable. */
  relay?: string
  /** The credential the peer issued this gateway, once active. An identifier, not a secret. */
  credentialId?: string
  /** The receiver the peer paired with that credential, once active. */
  receiverId?: string
  /** What this gateway's poller last saw reading the peer. Only in peerGateways.list, and only for a pending or active peer; absent for a revoked or unreadable one, and in the results of peerGateways.add and peerGateways.remove. */
  sync?: PeerSync
}
/** How reading a peer last went, since this gateway started. waiting: not read yet, or still pending on the peer. synced: the last read brought the retained cache up to what the peer grants. syncing: the last read saved some of what the peer grants and stopped at a bound (a page bound or its time budget); the next continues it. A read an owner command stops leaves the state as it was. unreachable: the peer could not be reached, or the last read ran out of its time budget before it saved anything; reads back off. away: the peer's address did not answer and its relay said the peer is not registered with it (asleep, quit or offline, as far as the relay can tell; nothing authenticates that word); the retained cache is kept and readable, and reads back off as for unreachable. failed: the peer answered but the read failed; reads back off. quota: this gateway's retained cache of the peer is full; each read still withdraws what the peer no longer grants, and reads back off until the peer grants less. */
export const PeerSyncState = {
  Waiting: "waiting",
  Synced: "synced",
  Syncing: "syncing",
  Unreachable: "unreachable",
  Away: "away",
  Failed: "failed",
  Quota: "quota",
} as const
export type PeerSyncState = (typeof PeerSyncState)[keyof typeof PeerSyncState]
/** What this gateway last saw reading a peer: its poller reads each pending or active peer's status and grants on a cadence. */
export interface PeerSync {
  state: PeerSyncState
  /** When the last read of this peer that saved something, or found the cache up to date, finished, in Unix milliseconds. A failed read leaves it as it was. Absent until one has since this gateway started. */
  lastSyncedAtMs?: number
  /** Sessions the peer granted that this gateway's retained cache holds, as the last read counted. Absent until one has. */
  sessions?: number
}
/** Result of peerGateways.list. */
export interface PeerGatewaysListResult {
  /** Every peer this gateway keeps, by key. */
  items: PeerGateway[]
}
/** Why the gateway refused a peer method it dispatched. not_supported: native pairing is off in this gateway's configuration, so it has no key to enroll with. peer_not_found: no peer with that key. peer_exists: a record for that peer is already kept; forget it first. peer_limit_reached: this gateway keeps as many peers as it may. busy: another enrollment or forget is running; retry once it ends. A read of a peer makes a command busy only if a stopped read does not give back its turn within peer.preempt: the command stops the read and takes its turn once the read gives it back, and the read carries on later. peer_unreachable: nothing answered at the address, the connection failed, or what answered is not a gateway enrolling peers; an open port is not told from a closed one. peer_invitation_refused: the peer refused the code: no open invitation, or an expired, used or wrong code; it does not say which. peer_wrong_invitation: the code is for a device, not a gateway. peer_own_gateway: the address is this gateway's own. unavailable: storage, the key or a worker failed, or the gateway is stopping and refused the command before any effect; retry later. audit_unavailable: the command's audit record could not be kept; if that was before its effect nothing changed, and if after, the effect stands and peerGateways.list shows it. */
export const PeerErrorCode = {
  NotSupported: "not_supported",
  PeerNotFound: "peer_not_found",
  PeerExists: "peer_exists",
  PeerLimitReached: "peer_limit_reached",
  Busy: "busy",
  PeerUnreachable: "peer_unreachable",
  PeerInvitationRefused: "peer_invitation_refused",
  PeerWrongInvitation: "peer_wrong_invitation",
  PeerOwnGateway: "peer_own_gateway",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type PeerErrorCode = (typeof PeerErrorCode)[keyof typeof PeerErrorCode]
/** Where in the committed history a view was read. Compare positions only within one incarnation. */
export interface SessionViewCursor {
  /** The stored history's incarnation. A different one means the history was replaced, and the frame is a replacement for everything held. */
  incarnation: string
  /** Decimal committed position the view was folded through, within this incarnation. */
  position: string
}
/** Follow one session's view, without opening its agent. It is told whole at once and again each time what it shows changes. While a long history is still being read, what was read so far is told with more: true. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface SessionsFollowViewParams {
  followId: FollowId
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Follow the caller's list of sessions. A fresh start has every row, last changed first; then each row that changes or leaves. What runs and what other gateways share is told beside the rows, whole on every open and again where it differs. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface SessionsFollowListParams {
  followId: FollowId
  /** The place of the last change taken. Without it, or when it no longer counts, the follow begins with a fresh start. */
  after?: FollowPlace
  /** Follow only archived sessions when true; only unarchived ones when false or absent. */
  archived?: boolean
}
/** Follow how one message stands until it is finished for good, without opening its agent. It is told at once and again when it changes. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface TurnsFollowViewParams {
  followId: FollowId
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The turn that sent the message. */
  turnId: string
}
/** working: the message waits its turn, runs, or will go on after a restart or a usage limit. waiting_for_person: the session waits for a person to allow something or to answer. ended: nothing of the message goes on. */
export const TurnState = {
  Working: "working",
  WaitingForPerson: "waiting_for_person",
  Ended: "ended",
} as const
export type TurnState = (typeof TurnState)[keyof typeof TurnState]
/** How a message ended. output_limit and request_limit: the agent stopped at a limit, so what it said may be cut short. */
export const TurnOutcome = {
  Completed: "completed",
  OutputLimit: "output_limit",
  RequestLimit: "request_limit",
  Refused: "refused",
  Cancelled: "cancelled",
  Failed: "failed",
} as const
export type TurnOutcome = (typeof TurnOutcome)[keyof typeof TurnOutcome]
/** How the message stands. A text too long for one frame comes in several changes, in order, each with a part of it and more: true on all but the last. A change that comes with whole: true starts over. */
export interface TurnFollowed {
  state: TurnState
  /** Once ended, the turn that gave the answer. It is another one than the followed turn when the message went on after a restart or a usage limit, or was given to a turn that was running. */
  turnId?: string
  /** Once ended, how. */
  outcome?: TurnOutcome
  /** Once ended, what the agent said after its last tool call. Absent when it said nothing. */
  text?: string
}
/** The session's current view, read after a committed or live change. Replace what was held with it. */
export interface SessionViewFollowed {
  /** Where this view stands. Following again from here misses nothing. */
  cursor: SessionViewCursor
  /** The same bounded replacement sessions.get returns. */
  view: SessionView
}
/** One session of this gateway as a list keeps it: what it is called, the last thing said in it, and when. What runs in it is told beside the rows. */
export interface SessionRow {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Name the gateway derived from the session's first message, or the one a person renamed it to, the same one its view carries; null when none is on record. */
  title: string | null
  /** The last thing said in the session, as one line of plain text, or null when there is none on record. */
  preview: string | null
  /** When the session was created, in Unix milliseconds, as its creator requested it. */
  createdAtMs: number
  /** When something was last said in the session, in Unix milliseconds; the creation time until then. */
  updatedAtMs: number
  /** Somebody archived the session and nothing has been said in it since. */
  archived: boolean
  /** The project the session was created in, one projects.list returns. Absent for a session in no project. */
  projectId?: string
  /** The question an agent in the session asked its owner with ask_owner, waiting for an answer. A person's next message in the session is the answer and removes it; a later ask replaces it. Absent when nothing is asked. */
  ask?: OwnerAsk
}
/** What an open session of the list is doing. */
export interface SessionLive {
  sessionId: string
  /** The session is open on this gateway and an invocation is in progress. */
  running: boolean
  /** When the running turn started, in Unix milliseconds on the gateway's clock. Present exactly while `running` is true; read from the same scheduling edge. Move it onto the reader's clock with the list's `serverNowMs`. */
  runningSinceMs?: number
  /** How far the agent is through the plan it published for its newest turn. Absent until it publishes one for that turn, and while the session is not open on this gateway. */
  plan?: SessionPlanProgress
  /** The questions the session's live agent waits on its owner to answer, oldest first: the same entries its view lists. Read what each asks with questions.read. Absent or empty while the session is not open on this gateway, and for a reader who is not its owner. */
  questions?: SessionQuestionEntry[]
}
/** Every listed session that runs, has a plan for its newest turn or waits for an answer, in parts. One that no part names does none of these. */
export interface SessionsLive {
  /** Which part this is, from 0. */
  part: number
  /** How many parts what is live come in now. Another number than before drops every part held. */
  of: number
  /** The gateway's clock when this part was told, in Unix milliseconds. Pair it with when the frame arrived to move `runningSinceMs` onto the reader's clock. */
  serverNowMs: number
  sessions: SessionLive[]
}
/** The sessions other gateways share with the caller, in parts. A row of this gateway goes before a shared one of the same id. */
export interface SessionsShared {
  /** Which part this is, from 0. */
  part: number
  /** How many parts the shared sessions come in now. Another number than before drops every part held. */
  of: number
  /** False while another gateway could not be read: keep what was held of the shared sessions and add these. The gateway looks again. */
  complete: boolean
  sessions: SessionSummary[]
}
/** One change of the session list: rows, one that left, or a part of what is live or shared. */
export interface SessionsListFollowed {
  /** Rows to put in place by sessionId. Many in a fresh start, then one for each change. */
  rows?: SessionRow[]
  /** A session to take out of the rows: deleted, archived the other way, moved to an owner the caller does not reach, or no longer the caller's to see. One not held is ignored. */
  removed?: string
  /** What the listed sessions are doing. */
  live?: SessionsLive
  /** The sessions other gateways share with the caller. */
  shared?: SessionsShared
}
/** Follow what is shared with this paired gateway. A fresh start has each session shared with it now; then each grant that is given, changed or taken away. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface GrantsFollowParams {
  followId: FollowId
  /** The place of the last change taken. Without it, or when it no longer counts, the follow begins with a fresh start. */
  after?: FollowPlace
}
/** A grant as it is stored. */
export interface GrantHeld {
  /** What the grant allows. */
  capabilities: "read" | "read+comment" | "read+comment+drive"
  /** The grant epoch that commit stored. */
  revision: string
}
/** One session whose grant to this gateway was given, changed or taken away. */
export interface GrantFollowed {
  sessionId: string
  /** The grant as it stands. Absent when it was taken away. */
  grant?: GrantHeld
}
/** What becomes of a note once it is saved. record_only saves it with its author and never hands it to the model by itself. next_turn saves it pending and hands it to the model, labelled with its author, with the next turn a person starts with sessions.send while the agent is idle: never with a steer, a turn queued behind another, or an app's message. That turn takes at most 8 notes, the oldest first, and only those whose author still holds the right to leave them, checked as the turn is admitted; a note whose author's grant was revoked or lowered below comment is retired permission_lost instead, and one still pending 24 hours after it was accepted is retired expired. */
export const SessionMessageDelivery = {
  RecordOnly: "record_only",
  NextTurn: "next_turn",
} as const
export type SessionMessageDelivery =
  (typeof SessionMessageDelivery)[keyof typeof SessionMessageDelivery]
/** Where a saved note stands. recorded is a record_only note: saved, with nothing waiting to deliver it, and it stays recorded. pending is a next_turn note waiting for a turn to take it. assigned is a next_turn note a turn took, named by turnId; it is never pending again, whatever becomes of that turn. retired is a next_turn note no turn will take, for retiredReason. */
export const SessionMessageState = {
  Recorded: "recorded",
  Pending: "pending",
  Assigned: "assigned",
  Retired: "retired",
} as const
export type SessionMessageState =
  (typeof SessionMessageState)[keyof typeof SessionMessageState]
/** Why a next_turn note was retired. expired: it was still pending 24 hours after it was accepted. permission_lost: when a turn was admitted, its author's grant had been revoked or lowered below comment. withdrawn: Nessa left it for a feature of its own (an issue comment for the issue's lead thread) and took it back before a turn took it, because the thread no longer leads that issue; the issue's new lead is told instead. */
export const SessionMessageRetiredReason = {
  Expired: "expired",
  PermissionLost: "permission_lost",
  Withdrawn: "withdrawn",
} as const
export type SessionMessageRetiredReason =
  (typeof SessionMessageRetiredReason)[keyof typeof SessionMessageRetiredReason]
/** The plan a session shows. At most 64 steps, and at most 16384 bytes of steps encoded. */
export interface SessionAgentPlan {
  /** The call that set the plan, as turnId/toolId. A new call is a new version: a reader that hid one version shows the next. */
  version: string
  /** The turn that set the plan. */
  turnId: string
  /** The plan's steps, in order. */
  steps: SessionPlanStep[]
  /** The plan's turn, or a later one, is still running or queued. */
  running: boolean
}
/** One step of an agent's plan, its text and note trimmed. */
export interface SessionPlanStep {
  /** What the step is, one line. */
  text: string
  /** pending: not started. in_progress: being worked on. done. failed: could not be done. skipped: the agent decided not to do it. */
  status: "pending" | "in_progress" | "done" | "failed" | "skipped"
  /** Why the step failed or was skipped, one line. */
  note?: string
}
/** One saved record this read could not apply. The transcript draws one line for it, after the turn named by afterTurnId, and that line is where a future report action attaches. */
export interface SessionUnreadable {
  /** The record's physical position, as a decimal with no leading zero. */
  id: string
  /** The last turn accepted when the record was skipped, so the line is shown after that turn; absent when none had been. */
  afterTurnId?: string
}
/** One note left in the session, as everyone who reads it sees it. A note is not a turn and not the person's message: show it apart from the turns, with its author. */
export interface SessionNote {
  /** The session's own name for the note, as its receipt gave it. */
  messageId: string
  /** What the note says, exactly as it was left. */
  text: string
  /** When the note was accepted, in milliseconds since the Unix epoch, on the gateway's clock. */
  acceptedAtMs: number
  /** What it was left for. */
  delivery: SessionMessageDelivery
  /** Where it stands. */
  deliveryState: SessionMessageState
  /** The turn that took it; present exactly when deliveryState is assigned. */
  turnId?: string
  /** Why it was retired; present exactly when deliveryState is retired. */
  retiredReason?: SessionMessageRetiredReason
  /** The last turn the session had accepted when the note was, so it is shown after that turn; absent when it was left before any turn. */
  afterTurnId?: string
  /** Who left it. */
  author: SessionNoteAuthor
}
/** owner: the session's owner. grant: a share grant holder. agent: another turn's agent. */
export const SessionNoteAuthorKind = {
  Owner: "owner",
  Grant: "grant",
  Agent: "agent",
} as const
export type SessionNoteAuthorKind =
  (typeof SessionNoteAuthorKind)[keyof typeof SessionNoteAuthorKind]
/** Under which authority a note was left, and from which surface: the label it carries in the transcript and to the model. */
export interface SessionNoteAuthor {
  /** Under which authority. */
  kind: SessionNoteAuthorKind
  /** The verified surface it was left from. */
  surface: string
  /** The person who left it through a share of the session, by principal id. Absent for every other note. */
  person?: string
  /** That person's display name, read from the reader's organization registry as the view was read. Absent when the registry holds no name for them. */
  personName?: string
  /** True when that person is the one reading this view, so a client names them as itself. Absent otherwise. */
  you?: boolean
  /** The verified source turn when kind is agent. */
  agent?: SessionAgentSource
}
/** A point after which the session's agent ran in a new agent session that had not seen the turns before it: a switch to another agent or model (sessions.setAgent), a restart on the same agent and model after it refused to reopen its saved agent session (sessions.startFresh), or the fork the session began as (sessions.fork). The first turn after it was given those turns as text. Show it as a line in the transcript, after the turn it follows. */
export interface SessionHandoff {
  /** The session's own name for the handoff. */
  handoffId: string
  /** A switch to another agent or model, a restart in a new agent session of the same agent and model, or the fork the session began as. */
  kind: "switch" | "restart" | "fork"
  /** When it was recorded, in milliseconds since the Unix epoch, on the gateway's clock. */
  atMs: number
  /** The last turn the session held when it was recorded, which it is shown after; absent before any turn, as a fork always is. */
  afterTurnId?: string
  /** A switch's agent and model before it; present exactly for a switch. */
  from?: SessionHandoffAgent
  /** A switch's agent and model after it, or the agent and model a restart went on under; present exactly for a switch and a restart. */
  to?: SessionHandoffAgent
  /** A fork's copied turns, oldest first, shown before everything the session said itself. Absent for a switch, and when the view left them all out. */
  turns?: SessionCarriedTurn[]
  /** Copied turns left out, by the copy's own bounds or by this view's; absent when none were. */
  omittedTurns?: number
}
/** An agent and model a switch left or went to. */
export interface SessionHandoffAgent {
  /** The agent, as agents.list names it; absent when the history's provider is one this gateway has no agent for. */
  agent?: string
  /** The model, as the agent's catalog names it. */
  model: string
}
/** One turn a fork copied, as the new session's agent was given it: what was said, and the agent's final reply. Text only. */
export interface SessionCarriedTurn {
  agent?: SessionAgentSource
  /** The installed plugin that wrote this turn's input, by its app id. Absent when none did. */
  plugin?: string
  /** What was said in the turn, when it said anything in text. */
  said?: string
  /** The agent's final reply, when it gave one. */
  reply?: string
}
/** Leave a note in one session (sessions.addNote). A note is saved with its author, the caller's principal and surface and the authority it was admitted under, and starts or steers no turn: a next_turn note waits for the next turn a person starts (see SessionMessageDelivery). The session's owner leaves one from its own surfaces; a paired device needs a comment or drive grant on that session, and is refused not_allowed under a read grant and session_not_found where it holds none. The same requestId with the same text and delivery, from the same surface under the same authority, answers the first receipt unchanged, however long after; any other note under that requestId is refused request_reused. A session keeps at most 1024 notes, and one author (a principal under one authority) leaves at most 20 in any 60 seconds; past either it is refused note_limit_reached and nothing is saved. At most 64 next_turn notes wait for a turn at once, not counting one past its 24 hours, which the next turn retires; past that a next_turn note is refused note_limit_reached too. A deleted session refuses it session_deleted. */
export interface SessionsAddNoteParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** What the note says: 1 to 8192 bytes, not all blank, kept exactly as given. */
  text: string
  /** What becomes of the note once it is saved. */
  delivery: SessionMessageDelivery
}
/** The receipt of a saved note. A retry of the same request answers the same note, where it stands then. */
export interface SessionMessageReceipt {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The session's own name for the note, made when it was accepted. */
  messageId: string
  /** When the note was accepted, in milliseconds since the Unix epoch, on the gateway's clock. */
  acceptedAtMs: number
  /** Where the note stands now. */
  deliveryState: SessionMessageState
  /** The turn that took the note; present exactly when deliveryState is assigned. */
  turnId?: string
  /** Why the note was retired; present exactly when deliveryState is retired. */
  retiredReason?: SessionMessageRetiredReason
}
/** Read where the caller's own note stands (sessions.getNote), by the requestId it was left under. This writes nothing. It is admitted as sessions.addNote is, so a paired device needs a comment or drive grant; it finds notes by principal and requestId, so a device signed in as its owner finds the owner's notes and those of the owner's other devices, and never another principal's. */
export interface SessionsGetNoteParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  ofRequestId: string
}
/** Whether the caller left a saved note under that request, and where it stands. found is false when it left no note that is saved yet. After a sessions.addNote that failed, a note can still be saved by a later write, so false does not make a new note safe: send the same requestId again, which saves it at most once. */
export interface SessionsGetNoteResult {
  /** True when a saved note answers this request. */
  found: boolean
  /** The request that was looked up. */
  ofRequestId: string
  /** Present when found is true. */
  messageId?: string
  /** Present when found is true. */
  acceptedAtMs?: number
  /** Present when found is true. */
  deliveryState?: SessionMessageState
  /** The turn that took the note; present exactly when deliveryState is assigned. */
  turnId?: string
  /** Why the note was retired; present exactly when deliveryState is retired. */
  retiredReason?: SessionMessageRetiredReason
}
/** Whether a remembered rule allows or denies the tool. */
export const PermissionRuleEffect = { Allow: "allow", Deny: "deny" } as const
export type PermissionRuleEffect =
  (typeof PermissionRuleEffect)[keyof typeof PermissionRuleEffect]
/** One remembered rule: a tool in one workspace, granted by the owner. */
export interface PermissionRule {
  /** Stable rule id. A replacement keeps it. */
  ruleId: string
  /** Revision of this rule. The audit records the one that answered. */
  revision: string
  /** Workspace path the rule is scoped to. */
  workspace: string
  /** Harness the rule applies to. */
  source: "claude" | "codex"
  /** Tool name the rule answers. */
  tool: string
  /** Host this rule is scoped to. Present for a browser rule (reading, opening pages, or acting on one site), and absent for every other rule. */
  site?: string
  /** Allow or deny. */
  effect: PermissionRuleEffect
}
/** List the owner's remembered permission rules. */
export interface PermissionRulesListParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** The valid remembered rules, in the order they were stored. */
export interface PermissionRulesListResult {
  /** Original action identifier. */
  requestId: string
  /** Rules the owner can revoke. */
  items: PermissionRule[]
}
/** Revoke one remembered permission rule. */
export interface PermissionRulesRevokeParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The rule to delete. */
  ruleId: string
}
/** Whether a rule with that id was deleted. */
export interface PermissionRulesRevokeResult {
  /** Original action identifier. */
  requestId: string
  /** True when a rule was deleted. False when none had this id. */
  applied: boolean
}
/** One review waiting on a person. */
export interface PermissionReviewNotice {
  /** Session the review belongs to. */
  sessionId: string
  /** Execution that owns the review. */
  turnId: string
  /** Pending permission identity. */
  permissionId: string
  /** Tool the review named. */
  tool: string
  /** The session's name as sessions.list shows it, read when this set was published, so a notice can name a session the client has not listed yet. Omitted when none is on record. */
  title?: string
}
/** The reviews still waiting. A later event replaces this one; an empty list means none are waiting. */
export interface PermissionReviewWaiting {
  /** Waiting reviews, oldest first, at most 128. */
  reviews: PermissionReviewNotice[]
}
/** Committed semantic facts. A scheduling start is distinct from queued input; tool state is provider observation, not proof of physical effects; turn end is local settlement. */
export const SessionEventKind = {
  TurnAccepted: "turn.accepted",
  TurnStarted: "turn.started",
  TurnEnded: "turn.ended",
  ToolUpdated: "tool.updated",
  StateChanged: "state.changed",
} as const
export type SessionEventKind = (typeof SessionEventKind)[keyof typeof SessionEventKind]
/** One saved fact of a session: what happened, without prompts, thinking, or a tool's arguments and results. */
export interface SessionEvent {
  /** The event's own identity, the same each time it is told. */
  id: string
  /** The semantic event kind. */
  kind: SessionEventKind
  /** Execution this fact belongs to, when any. */
  turnId?: string
  /** Provider tool identity within its execution, when any. */
  toolId?: string
  /** Tool name when observed, bounded metadata only. */
  name?: string
  /** Observed lifecycle or tool status. */
  status?: string
  /** Local settlement outcome; this is not a provider acknowledgement. */
  outcome?:
    "completed" | "output_limit" | "request_limit" | "refused" | "cancelled" | "failed"
}
/** Follow what happens in one session, without opening its agent: each saved event once and in order. A history with a part that can't be read ends the follow for good. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface SessionsFollowParams {
  followId: FollowId
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The place of the last event taken. Without it, or when it no longer counts, the follow begins with a fresh start. */
  after?: FollowPlace
  /** Where a fresh start begins. first: at the session's first event. Without it, after the last event saved now. */
  from?: "first"
  /** The kinds of events to be told. Without it, every kind. */
  kinds?: SessionEventKind[]
}
/** Select a model on the current agent. A live change follows provider timing. A handoff carries earlier turns into a new agent session and takes effect on the next turn. */
export interface SessionsSetModelParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Exact model identifier within the session provider. */
  model: string
  /** The agent expected to run this session. A different agent is refused with selection_changed. */
  agent?: string
}
/** Go on in a new agent session of the session's own agent and model, after the agent refused to reopen its saved agent session (lifecycle failure context_not_restored). The new agent session is given the session's earlier turns as text with its next message, and the transcript shows a handoff line of kind restart. Refused invalid_request unless the session's attachment failed with context_not_restored. applied is false when no new agent session was opened, and the session is as it was. */
export interface SessionsStartFreshParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** Carry the session on under another agent, in a new agent session of it that is given the session's earlier turns as text with its next message; the transcript shows a handoff line where it happened. Refused busy while a turn runs or waits; refused invalid_request for the agent the session already runs on (use sessions.setModel). applied is false when the switch was not made, and the session stays on its agent. */
export interface SessionsSetAgentParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The agent to carry on under, as agents.list names it. */
  agent: string
  /** Exact model identifier within that agent's catalog. */
  model: string
}
/** Start a new session from a copy of another's turns, on the same agent, model, approval preset and environment. The new session's agent is given the copied turns as text with its first message, and its transcript shows them first. Idempotent for a retry of one request; the session identity is the caller's, as for sessions.create. */
export interface SessionsForkParams {
  /** The new session, a fresh canonical lowercase hyphenated UUID. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The session to copy, which must be the caller's own. */
  sourceSessionId: string
  /** What the new session is called, as sessions.rename takes a title. Omitted, it has the source's title. A retry of the request does not change it. */
  title?: string
  /** Make it a side chat of the source: its agent is given the copied turns, and its view names the source as `sideOf` and shows only what is said in it. Omitted, it is false. A retry of the request does not change it. */
  side?: boolean
}
/** Durably confirmed model and approval preset, with native effect timing. */
export interface SessionsSetModelResult {
  /** Original action identifier. */
  requestId: string
  /** Exact model identifier within the session provider. */
  model: string
  /** Approval preset acknowledged with the model selection. */
  approvalMode: ApprovalMode
  /** Native boundary at which this selection takes effect. */
  effect: ModelChangeEffect
}
/** The native harness boundary at which acknowledged settings affect work. This does not relabel an already running turn. */
export const ModelChangeEffect = {
  SubsequentResponses: "subsequentResponses",
  NextTurn: "nextTurn",
} as const
export type ModelChangeEffect = (typeof ModelChangeEffect)[keyof typeof ModelChangeEffect]
/** A model change in progress or awaiting recovery; the last confirmed model remains separate. */
export interface ModelChange {
  /** Correlated action identifier. */
  requestId: string
  /** Turn admission state. */
  status: "changing" | "recovery_required"
  /** Exact model identifier within the session provider. */
  requestedModel: string
}
/** How the window lays out its workspace, as chosen in Settings: three columns (sidebar, session list, panes), or sessions listed in the sidebar beside the panes. */
export const WorkspaceArrangement = { Columns: "columns", Sidebar: "sidebar" } as const
export type WorkspaceArrangement =
  (typeof WorkspaceArrangement)[keyof typeof WorkspaceArrangement]
/** What fills the window's content region: the panes, the Agents overview drawn over them, or a widget drawn over them. */
export const WorkspaceShowing = {
  Panes: "panes",
  Agents: "agents",
  Widget: "widget",
} as const
export type WorkspaceShowing = (typeof WorkspaceShowing)[keyof typeof WorkspaceShowing]
/** A widget the panel, a pane, or the window shows, by the plugin that draws it and its id within that plugin. */
export interface WorkspaceWidget {
  /** The plugin that draws the widget. */
  plugin: string
  /** The widget's id within its plugin. */
  id: string
}
/** What a pane shows: a session, a draft (a new session the person has not started yet), a widget, an installed app's view, or one of the person's terminals (named by nothing: agents never read a terminal). Other kinds, such as an open file, are added here. */
export const WorkspacePaneKind = {
  Session: "session",
  Draft: "draft",
  Widget: "widget",
  Terminal: "terminal",
  Plugin: "plugin",
} as const
export type WorkspacePaneKind = (typeof WorkspacePaneKind)[keyof typeof WorkspacePaneKind]
/** An installed app's view in a pane, by the app and the view's name there. What the page draws is not here. */
export interface WorkspacePluginView {
  /** The app's identity. */
  pluginId: string
  /** The view's name within its app. */
  view: string
}
/** What one pane shows. A session names its sessionId, a widget its widget, an app its app, and a draft or a terminal nothing. */
export interface WorkspacePaneItem {
  /** What kind of thing the pane shows. */
  kind: WorkspacePaneKind
  /** Canonical lowercase hyphenated UUID of the session, when kind is session. */
  sessionId?: string
  /** The widget, when kind is widget. */
  widget?: WorkspaceWidget
  /** The app's view, when kind is plugin. */
  plugin?: WorkspacePluginView
}
/** One pane of a column, top to bottom. */
export interface WorkspacePane {
  /** The pane's share of its column's height, in whole percent. */
  heightPercent: number
  /** Whether this is the window's focused pane. At most one pane is. */
  focused: boolean
  /** What the pane shows. */
  item: WorkspacePaneItem
}
/** One column of panes, left to right. */
export interface WorkspaceColumn {
  /** The column's share of the panes' width, in whole percent. */
  widthPercent: number
  /** The column's panes, top to bottom. */
  panes: WorkspacePane[]
}
/** The focused chat's right panel. Other chats' panels are not here; focusing that chat is what publishes them. open is whether this panel is drawn. tabs are that chat's, in the order they were opened, and front is the one in front: present exactly when tabs is not empty, and one of them. */
export interface WorkspacePanel {
  /** Whether the panel is drawn beside the panes. Closed, its tabs are not on screen; they are still this chat's. */
  open: boolean
  /** The focused chat's panel tabs, in the order they were opened. Empty when that chat has none. At most 16, the domain's MAX_PANEL_TABS. */
  tabs: WorkspaceWidget[]
  /** The tab in front. Present exactly when tabs is not empty, and one of them. */
  front?: WorkspaceWidget
}
/** What one desktop window shows now: its arrangement, which side columns are drawn, what fills its content region, the focused chat's right panel, and its panes left to right, each column top to bottom. It names sessions by id only; their titles and agents are the gateway's to say. */
export interface WorkspaceWindow {
  /** The window's layout. */
  arrangement: WorkspaceArrangement
  /** Whether the sidebar is drawn: open by the person's choice and not folded for room. */
  sidebar: boolean
  /** Whether the session list column is drawn. The sidebar arrangement has none and always says false. */
  sessionList: boolean
  /** What fills the content region now. */
  showing: WorkspaceShowing
  /** The widget drawn over the panes, when showing is widget. */
  widget?: WorkspaceWidget
  /** The focused chat's right panel: whether it is drawn, its tabs, and the tab in front. */
  panel: WorkspacePanel
  /** The panes' columns, left to right. */
  columns: WorkspaceColumn[]
}
/** Why the gateway refused a project method. invalid_request: a name, notes, path or model that is not one a project holds (a relative path, or resources past x-channelRules.maxResourceBytes, among them), or an agent this gateway has no runtime for. not_allowed: the access policy does not let the caller make or list projects; a paired device never may. not_supported: this gateway runs no sessions. project_folder_not_found: the chosen folder does not exist. project_folder_not_a_directory: the chosen folder is a file. project_folder_refused: the chosen folder is one agents must not work in: the root of a drive, a system folder or one that holds a system folder, the home folder or one that holds it, or the gateway's own data folder, one that holds it, or anything inside it other than a folder under its projects folder. project_resource_not_found: a file or folder to attach does not exist. project_limit_reached: the caller keeps the most projects a person may (x-channelRules.maxChannels). request_reused: the requestId already made another project; nothing was made. unavailable: the project or its folder could not be saved or made; nothing was kept, except that owners.set may have moved a part: ask again to finish it. busy: the gateway is busy or stopping; ask again. project_issues_source_not_found / _not_connected / _unauthorized / _unreachable: the GitHub repository named in issues could not be resolved (no such repository for this sign-in, no GitHub sign-in, GitHub refused it, or did not answer); nothing was made. revision_moved: projects.setHome named an ifRevision that is not the project's place version now; nothing changed, read the project again. box_not_found: projects.setHome named a box this gateway's Cloud Box store does not hold, or holds refused or deleted; nothing changed. project_folder_too_large: projects.packFolder packed the folder past x-channelRules.maxCopyBytes, even without its .git, or projects.writeFolderPack found the copy would unpack past sixteen times that; nothing was kept or written. folder_pack_gone: projects.readFolderPack named a digest that is not the project's last pack; pack it again. folder_pack_mismatch: the bytes projects.writeFolderPack staged do not have the digest named; they were let go, send the copy again from offset 0. project_holds_issues: owners.set named a project whose project still has issues or an issue source under its owner; issues do not move with a project yet, so nothing moved. owner_required: on a hosted organization gateway work cannot be owned by a person; projects.create and owners.set must name a team or the organization. profile_not_usable: owners.set would move a session bound to a profile the new owner may not use, or names a profileId the new owner may not use. */
export const ProjectErrorCode = {
  InvalidRequest: "invalid_request",
  NotAllowed: "not_allowed",
  NotSupported: "not_supported",
  ProjectFolderNotFound: "project_folder_not_found",
  ProjectFolderNotADirectory: "project_folder_not_a_directory",
  ProjectFolderRefused: "project_folder_refused",
  ProjectResourceNotFound: "project_resource_not_found",
  ProjectLimitReached: "project_limit_reached",
  RequestReused: "request_reused",
  Unavailable: "unavailable",
  Busy: "busy",
  ProjectIssuesSourceNotFound: "project_issues_source_not_found",
  ProjectIssuesSourceNotConnected: "project_issues_source_not_connected",
  ProjectIssuesSourceUnauthorized: "project_issues_source_unauthorized",
  ProjectIssuesSourceUnreachable: "project_issues_source_unreachable",
  RevisionMoved: "revision_moved",
  BoxNotFound: "box_not_found",
  ProjectFolderTooLarge: "project_folder_too_large",
  FolderPackGone: "folder_pack_gone",
  FolderPackMismatch: "folder_pack_mismatch",
  ProjectHoldsIssues: "project_holds_issues",
  OwnerRequired: "owner_required",
  ProfileNotUsable: "profile_not_usable",
} as const
export type ProjectErrorCode = (typeof ProjectErrorCode)[keyof typeof ProjectErrorCode]
/** One project as a list names it: where its sessions' agents work and what a new session in it starts with (agent, model, approval preset). Its notes are listed so a twin can carry them; its resources are paths on this gateway, told to its agents and not listed. */
export interface Project {
  /** Who owns the project and every session in it: a person or a group. */
  owner: WorkOwner
  /** The project's id: ch_ and ten base32 characters the gateway chose. */
  projectId: string
  /** What the project is called. */
  name: string
  /** The absolute folder its sessions' agents work in, resolved. */
  folder: string
  /** The gateway made the folder, under its projects folder, because none was chosen. False for a chosen folder. */
  folderMade: boolean
  /** The agent a new session in the project starts on. */
  agent: string | null
  /** The model a new session in the project starts on. */
  model: string | null
  /** The preset a new session in the project starts with. */
  approvalMode: ApprovalMode
  /** The person's notes, told to every agent in the project; empty for none. They never change after the project is made, so a twin made with them says the same. */
  notes: string
  /** When the project was made, in Unix milliseconds. */
  createdAtMs: number
  /** Stable main-agent session identity. Opening a project uses this session while coordinatorOn; New thread uses another identity. */
  coordinatorSessionId: string | null
  /** Whether the project's coordinator is on; a project starts with it on unless projects.create said otherwise. Off keeps coordinatorSessionId and its threads, but the project is not opened at that session; on again, the same session is its coordinator (projects.setCoordinator). */
  coordinatorOn: boolean
  /** Where the project's new sessions start, and its twins on Cloud Boxes. Only projects.setHome changes it. */
  place: ProjectPlace
  /** The root project this one is a twin of, as projects.create was told; null for any other project. */
  twinOf: ProjectTwinOf | null
}
/** A project's project on one Cloud Box: the box, by its id in this gateway's Cloud Box store, and the project that box's gateway made. */
export interface ProjectTwin {
  /** The Cloud Box's id: a lowercase hyphenated UUID. */
  box: string
  /** The project on that box's gateway. */
  project: string
}
/** Where a project's new sessions start. A project with no recorded place is here, at version 0, with no twins. */
export interface ProjectPlace {
  /** Raised by one each time projects.setHome changes the place; projects.setHome takes it as ifRevision. */
  revision: number
  /** The Cloud Box new sessions start on, one of twins; null starts them on this gateway. */
  homeBox: string | null
  /** The project's twins, at most one a box, in box order. A twin stays listed when new agent sessions move away from its box. At most x-channelRules.maxTwins. */
  twins: ProjectTwin[]
}
/** The root a twin project was made for: the gateway that holds it and its project there. */
export interface ProjectTwinOf {
  /** The root gateway's id, as the caller knows it; no control characters. At most x-channelRules.maxTwinGatewayBytes. */
  gateway: string
  /** The root project on that gateway. */
  project: string
  /** The root's coordinatorSessionId, which the twin takes as its own: a project's coordinator chat is one session id on every place. Omitted, the twin has a coordinator id of its own. */
  coordinator?: string
  /** The one session this project was made for, when the root's session moved here with a folder of its own. New sessions of the root don't start in it. Omitted, the project is the root's twin. */
  session?: string
}
/** Make a project (projects.create). Repeating the same requestId with the same project answers the project it made; with another, request_reused. The folder is the one path a request may name, and only here: a session names its project, never a folder. */
export interface ProjectsCreateParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** What the project is called: trimmed, 1 to x-channelRules.maxNameChars characters, no control characters. */
  name: string
  /** An existing absolute folder the project's agents work in. Omitted, the gateway makes one under its projects folder, named by the project's id. */
  folder?: string
  /** The agent a new session in the project starts on. */
  agent: string
  /** The model a new session in the project starts on. */
  model: string
  /** The preset a new session in the project starts with; default ask. */
  approvalMode?: ApprovalMode
  /** Notes every agent in the project is told; omitted is none. */
  notes?: string
  /** Existing absolute files and folders to attach, none twice, at most x-channelRules.maxResourceBytes of paths in all; omitted is none. */
  resources?: string[]
  /** Whether the project starts with a coordinator; omitted is true. It can be switched later (projects.setCoordinator), so a retry is not told apart by it. */
  coordinator?: boolean
  /** Where the new project takes its issues from; omitted is nessa. A GitHub repository is resolved first and stored with the project, so the project is never listed without it. Ignored on a retry of the same requestId: the result says what was stored. */
  issues?: IssueSource
  /** The root project this one is made as a twin of; omitted is none. A retry of the same requestId must name the same root. */
  twinOf?: ProjectTwinOf
  /** Who owns the project and every session in it: the caller or a group they are in. Omitted is the caller. Everyone in a group's closure reaches a project it owns. */
  owner?: WorkOwner
}
/** Who owns a piece of work: a person (their principal id) or a group (its id), in the caller's organization. */
export interface WorkOwner {
  kind: "person" | "group"
  id: string
}
/** Give a project, with every session in it, or a session in no project, to another owner (owners.set). Name exactly one of projectId and sessionId. The caller must be in the owner the work leaves and in the one it goes to. Usage already spent stays with the owner it was spent under. Repeating a transfer finishes one that was cut short. */
export interface OwnersSetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The project to give away. */
  projectId?: string
  /** A session in no project to give away; it stays in no project. One in a project is invalid_request: give its project. */
  sessionId?: string
  to: WorkOwner
  /** For work moving to a group: the profile its sessions run on there (owned by that group or by the organization). Required when a moving session is bound to a profile the new owner may not use; refused profile_not_usable otherwise. */
  profileId?: string
}
/** What owners.set moved: the owner the work left, the one it went to, and how many sessions moved with it in this call. */
export interface OwnersSetResult {
  from: WorkOwner
  to: WorkOwner
  sessions: number
}
/** The owners the caller may give work to, by projects.create or owners.set, read at one group registry revision: the caller first, then every group the caller reaches (the groups they are in, those above them, and the root), deepest first. The gateway reads these from the same closure its access policy reads, so a group not listed is refused. */
export interface OwnersListResult {
  /** The group registry revision the owners were read at. */
  revision: number
  /** The caller, then each group they reach. */
  items: OwnerChoice[]
}
/** One owner the caller may give work to, and how many people reach work it owns. */
export interface OwnerChoice {
  owner: WorkOwner
  /** The group's name; null for the caller themself. */
  name: string | null
  /** How many people reach work this owner owns: 1 for the caller; for a group, each active person whose groups, or the groups above them, include it. */
  people: number
}
/** Who reaches work one owner owns (owners.listPeople). The owner must be one owners.list lists for the caller now; any other is refused not_allowed. */
export interface OwnersListPeopleParams {
  owner: WorkOwner
}
/** The people who reach work the owner owns, the caller first. */
export interface OwnersListPeopleResult {
  items: OwnerPerson[]
  /** False when more people reach it than one answer lists. */
  complete: boolean
}
/** A person who reaches an owner's work. */
export interface OwnerPerson {
  principalId: string
  /** Whether this is the caller. */
  you: boolean
  /** Absent for a person registered before people had names, until an admin names them. */
  displayName?: PersonName
}
/** The project projects.create made, or made earlier under the same requestId. */
export interface ProjectsCreateResult {
  project: Project
  /** The project's issue source as stored, when it has one other than nessa. */
  issues?: IssueSourceView
}
/** Turn a project's coordinator on or off (projects.setCoordinator). Off keeps its main session and its threads; the project is no longer opened at it. On again, the same session is its coordinator. A project the caller may not change is refused not_allowed. */
export interface ProjectsSetCoordinatorParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The made project to change. */
  projectId: string
  /** Whether its coordinator is on from now. */
  on: boolean
}
/** The project as projects.setCoordinator left it. */
export interface ProjectsSetCoordinatorResult {
  project: Project
}
/** Choose the agent and model a project's new sessions start on (projects.setDefaults). Sessions already made keep theirs. Only an agent the gateway offers and a model that agent admits are taken, and in a team's project only a model the team's key lists; anything else is refused invalid_request and nothing changes. A project the caller may not change is refused not_allowed. */
export interface ProjectsSetDefaultsParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The made project to change. */
  projectId: string
  /** The agent a new session in the project starts on. */
  agent: string
  /** The model a new session in the project starts on. */
  model: string
}
/** The project as projects.setDefaults left it. */
export interface ProjectsSetDefaultsResult {
  project: Project
}
/** Choose where a project's new sessions start (projects.setHome): here, or the project's twin on one of this gateway's Cloud Boxes. Sessions already started stay where they are. Taken only from ifRevision (revision_moved otherwise), and to a box only while this gateway holds it being made or made (box_not_found otherwise). A box that is some project's home cannot be deleted. A project the caller may not change is refused not_allowed. */
export interface ProjectsSetHomeParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The project to change: default, or a made one. */
  projectId: string
  /** The place version the caller last read. */
  ifRevision: number
  /** The twin new sessions start on, which becomes one of the project's twins, replacing any earlier twin on the same box; null starts them here. */
  home: ProjectTwin | null
}
/** The project as projects.setHome left it. */
export interface ProjectsSetHomeResult {
  project: Project
}
/** Pack a project's folder to copy it into the project's twin on a Cloud Box (projects.packFolder). In a Git work tree it holds the files Git would carry (tracked, and untracked ones not ignored), the ignored ones that hold secrets by their name, such as .env (not on Windows), and the .git folder, unless that passes x-channelRules.maxCopyBytes, when .git is left out; elsewhere every file. Only regular files: links are left behind. The pack replaces the project's last one. Taken only from the project's owner, as projects.setHome is. */
export interface ProjectsPackFolderParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The project whose folder to pack: default, or a made one. */
  projectId: string
}
/** A packed folder: a gzipped tar of its files. */
export interface ProjectFolderPack {
  /** Its bytes, at most x-channelRules.maxCopyBytes. */
  size: number
  /** sha256: and the lowercase hexadecimal SHA-256 of its bytes. projects.readFolderPack and projects.writeFolderPack name the pack by it. */
  digest: string
  /** Whether it holds the folder's .git. */
  history: boolean
}
/** The pack projects.packFolder made. */
export interface ProjectsPackFolderResult {
  pack: ProjectFolderPack
}
/** Read one piece of a project's last pack (projects.readFolderPack): at most x-channelRules.copyChunkBytes from offset. Refused folder_pack_gone when the digest is not the last pack's. */
export interface ProjectsReadFolderPackParams {
  /** The project that was packed. */
  projectId: string
  /** The pack's digest, as projects.packFolder answered it. */
  digest: string
  /** Where the piece starts, at most the pack's size. */
  offset: number
}
/** One piece of a pack; empty at its end. */
export interface ProjectsReadFolderPackResult {
  /** The piece's bytes, base64 with padding: at most x-channelRules.copyChunkBytes of them. */
  data: string
}
/** Find a project's icon (projects.getIcon): the picture its folder and resources most likely use as the project's own, an app icon, a web manifest or favicon, or a logo. Answered to whoever may use the project. */
export interface ProjectsGetIconParams {
  /** The project whose icon is asked for. */
  projectId: string
}
/** A project's icon, fitted to at most 128 px a side. */
export interface ProjectIcon {
  /** What the bytes are, read from the bytes themselves. */
  mediaType: "image/png" | "image/jpeg" | "image/svg+xml"
  /** The picture's bytes, base64 with padding: at most 65,536 of them. */
  data: string
}
/** The project's icon, or null when its folder and resources hold none that looks like one. */
export interface ProjectsGetIconResult {
  /** The icon found, or null. */
  icon: ProjectIcon | null
}
/** Take one piece of a pack into a twin's folder (projects.writeFolderPack), on the twin's gateway. Pieces are taken in order: one that does not start where the staged bytes end is not taken, and the answer says where they end. With the last piece, when the staged bytes have the digest named, the files land in the twin's folder, never over one it holds already; from then on every piece is answered seeded, so the copy lands once. Only a twin made in a folder of its own (twinOf, folderMade) takes one; any other project is refused invalid_request. Taken only from the project's owner. */
export interface ProjectsWriteFolderPackParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The twin. */
  projectId: string
  /** The whole pack's digest. */
  digest: string
  /** The whole pack's bytes. */
  size: number
  /** Where this piece starts in the pack. */
  offset: number
  /** The piece's bytes, base64 with padding: at most x-channelRules.copyChunkBytes of them. Empty asks only where the copy stands. */
  data: string
}
/** Where the twin's copy stands after projects.writeFolderPack. */
export interface ProjectsWriteFolderPackResult {
  /** The bytes of this pack staged so far: the next piece starts here. The pack's size once seeded. */
  received: number
  /** Whether the twin's folder holds its copy. Once it does, nothing more is taken. */
  seeded: boolean
}
/** Which page of the caller's projects to list (projects.list). Empty for the first. */
export interface ProjectsListParams {
  /** The cursor an earlier page returned: list the projects made after that one. An id the caller has no project under is refused invalid_request. */
  after?: string
}
/** One page of the caller's projects (projects.list): in the order they were made. */
export interface ProjectsListResult {
  /** This page's projects, as many as fit one frame. */
  items: Project[]
  /** False when the frame bound left some out: the later ones made, listed from cursor. */
  complete: boolean
  /** Present exactly when complete is false: the last project on this page, to send back as after for the next one. */
  next?: string
}
/** Tell the gateway what this connection's desktop window shows now (window.publish), so the person's agents can read it with the read_window tool. Each publication replaces this connection's previous one; one with a lower revision than the one held is not applied. A publication with no window withdraws it. The gateway keeps a window only while its connection is open: a closed connection withdraws it, and a window that connects again publishes again, under the same windowId, which replaces whatever an older connection of that window still holds. */
export interface WindowPublishParams {
  /** The window's own id, made once when it opens and kept across its connections, so a connection it left behind never reads as a second window. */
  windowId: string
  /** The window's publication number, increasing with each change and kept across its connections. */
  revision: number
  /** What the window shows. Absent withdraws the window: it shows no workspace now. */
  window?: WorkspaceWindow
}
/** The answer to window.publish: the revision the gateway holds for this connection now, and whether this publication was applied. */
export interface WindowPublishResult {
  /** The revision held now: this one when applied, a later one when this one arrived after it. */
  revision: number
  /** False when a later revision was already held, so this one changed nothing. */
  applied: boolean
}
/** A change to a window: open or close the sidebar, the session list or the focused chat's right panel; bring a panel tab to the front; show the panes or the Agents overview; open a session; focus or close the pane showing one. */
export const WorkspaceActionKind = {
  Sidebar: "sidebar",
  SessionList: "session_list",
  Panel: "panel",
  PanelTab: "panel_tab",
  Show: "show",
  OpenSession: "open_session",
  FocusPane: "focus_pane",
  ClosePane: "close_pane",
} as const
export type WorkspaceActionKind =
  (typeof WorkspaceActionKind)[keyof typeof WorkspaceActionKind]
/** The changes window.arrange makes: every WorkspaceActionKind but close_pane, which takes something off the screen and is window.closePane. */
export const WorkspaceArrangeKind = {
  Sidebar: "sidebar",
  SessionList: "session_list",
  Panel: "panel",
  PanelTab: "panel_tab",
  Show: "show",
  OpenSession: "open_session",
  FocusPane: "focus_pane",
} as const
export type WorkspaceArrangeKind =
  (typeof WorkspaceArrangeKind)[keyof typeof WorkspaceArrangeKind]
/** What fills the window's content region: the panes, or the Agents overview over them. */
export const WorkspaceView = { Panes: "panes", Agents: "agents" } as const
export type WorkspaceView = (typeof WorkspaceView)[keyof typeof WorkspaceView]
/** Where a session opens: beside the focused pane (to the right if the room allows, else below, else in its place), only to its right, only below it, or in its place. */
export const WorkspaceOpenPlace = {
  Beside: "beside",
  Right: "right",
  Below: "below",
  Here: "here",
} as const
export type WorkspaceOpenPlace =
  (typeof WorkspaceOpenPlace)[keyof typeof WorkspaceOpenPlace]
/** One change the gateway asks a window to make. Each kind names exactly the fields it takes: open for sidebar, session_list and panel; widget for panel_tab; view for show; sessionId (and place, for open_conversation) for open_conversation, focus_pane and close_pane. */
export interface WorkspaceAction {
  /** The change. */
  kind: WorkspaceActionKind
  /** Whether the side column or panel is to be open, for sidebar, session_list and panel. */
  open?: boolean
  /** What fills the content region, for show. */
  view?: WorkspaceView
  /** The focused chat's panel tab to bring to the front, for panel_tab. */
  widget?: WorkspaceWidget
  /** The session to open, focus or close the pane of, for open_conversation, focus_pane and close_pane. */
  sessionId?: string
  /** Where to open it, for open_conversation. Absent is beside. */
  place?: WorkspaceOpenPlace
}
/** The change window.arrange asks for, named as a WorkspaceAction is. */
export interface WorkspaceArrangeAction {
  /** The change. */
  kind: WorkspaceArrangeKind
  /** Whether the side column or panel is to be open, for sidebar, session_list and panel. */
  open?: boolean
  /** What fills the content region, for show. */
  view?: WorkspaceView
  /** The focused chat's panel tab to bring to the front, for panel_tab. */
  widget?: WorkspaceWidget
  /** The session to open, focus or close the pane of, for open_conversation, focus_pane and close_pane. */
  sessionId?: string
  /** Where to open it, for open_conversation. Absent is beside. */
  place?: WorkspaceOpenPlace
}
/** A change the gateway asks this connection's window to make, for one of the person's agents or their own CLI. The window carries it out by its own rules, publishes what it shows after, and answers with window.answer naming the commandId. */
export interface WindowAsk {
  /** The window it is for: the windowId this connection published. */
  windowId: string
  /** The gateway's id for this command, for the answer to name. */
  commandId: number
  /** The change. */
  action: WorkspaceAction
}
/** What the window did: made the change, found it made already, or could not make it. */
export const WorkspaceAnswerOutcome = {
  Applied: "applied",
  Unchanged: "unchanged",
  Refused: "refused",
} as const
export type WorkspaceAnswerOutcome =
  (typeof WorkspaceAnswerOutcome)[keyof typeof WorkspaceAnswerOutcome]
/** Why a window could not make a change: the session is not one it lists; no pane shows it; the focused chat's panel has no such tab; this arrangement has no session list; no chat is focused to have a panel; the panes have no room on the side asked; something the person opened over it (a side rail place over the panel) keeps it from being drawn. */
export const WorkspaceCommandRefusal = {
  SessionNotListed: "session_not_listed",
  NotOnScreen: "not_on_screen",
  TabNotFound: "tab_not_found",
  NoSessionList: "no_session_list",
  NoSessionFocused: "no_session_focused",
  NoRoom: "no_room",
  Covered: "covered",
} as const
export type WorkspaceCommandRefusal =
  (typeof WorkspaceCommandRefusal)[keyof typeof WorkspaceCommandRefusal]
/** A window's answer to a window.asked (window.answer). An applied or unchanged answer names the revision that shows it, published before or after the answer; a refused one names its code. */
export interface WindowAnswerParams {
  /** The window that was asked. */
  windowId: string
  /** The command answered. */
  commandId: number
  /** What the window did. */
  outcome: WorkspaceAnswerOutcome
  /** The publication that shows the change, for applied and unchanged. */
  revision?: number
  /** Why, for refused. */
  code?: WorkspaceCommandRefusal
}
/** The answer to window.answer: whether a caller was still waiting for it. */
export interface WindowAnswerResult {
  /** False when the command was not this connection's to answer, was answered already, or nobody waits for it now. */
  settled: boolean
}
/** One desktop window the person has open, as it last published itself. */
export interface WorkspaceOpenWindow {
  /** The window's own id, which window.arrange and window.closePane take. */
  windowId: string
  /** The publication that shows it. */
  revision: number
  /** What it shows. */
  window: WorkspaceWindow
}
/** The answer to window.get: every desktop window the person has open, the most recently published first. A pane names its session by id only; reading that session is asked for separately. */
export interface WorkspaceReadResult {
  /** The windows. Empty when none is open. */
  windows: WorkspaceOpenWindow[]
  /** False when older windows were left out because they would not fit one message. */
  complete: boolean
}
/** Change what one of the person's desktop windows shows (window.arrange), as a click there would: nothing is taken off the screen, and each change is undone the same way. The window carries it out by its own rules and the answer comes once it has published what it shows after. Audited, as each window change is. */
export interface WindowArrangeParams {
  /** The window, as read_window names it. Absent is the most recently published one. */
  windowId?: string
  /** The change. */
  action: WorkspaceArrangeAction
}
/** Close the pane showing a session in one of the person's desktop windows (window.closePane), as ⌘W does. The session is kept. Audited, as each window change is. */
export interface WindowClosePaneParams {
  /** The window, as read_window names it. Absent is the most recently published one. */
  windowId?: string
  /** The session whose pane closes. */
  sessionId: string
}
/** The answer to window.arrange and window.closePane: the window changed and the publication that shows it. */
export interface WorkspaceControlResult {
  /** The window that made the change. */
  windowId: string
  /** The publication that shows it, held by the gateway when this answer is sent. */
  revision: number
  /** False when it was so already. */
  changed: boolean
}
/** The local vault state. Unlock belongs to the connection that proved its passphrase; closing its owner locks the vault. */
export const VaultState = {
  Unconfigured: "unconfigured",
  Locked: "locked",
  Unlocked: "unlocked",
} as const
export type VaultState = (typeof VaultState)[keyof typeof VaultState]
/** The current state of the local encrypted vault; never includes secret contents. */
export interface VaultStatus {
  /** Whether protected local credentials are unconfigured, locked, or available to this app session. */
  state: VaultState
  /** Whether this computer has a key store, so a password under minimumAloneCharacters (defaults/vault-contract.json) is taken once a recovery code is saved. */
  shortPassword: boolean
  /** Seconds until the gateway takes another password after wrong ones. A recovery code never waits. */
  retryAfterSeconds: number
  /** When the recovery code that opens this vault was set, in milliseconds since the Unix epoch. Absent when it has none. */
  recoveryCodeSetAtMs?: number
}
/** A confirmed passphrase change seals the vault; explicitly unlock again with the new phrase. */
export const VaultPassphraseChangeState = { Locked: "locked" } as const
export type VaultPassphraseChangeState =
  (typeof VaultPassphraseChangeState)[keyof typeof VaultPassphraseChangeState]
/** Confirmed passphrase replacement. Its complete success payload is locked; this does not confirm audit-failed or unknown publication outcomes. */
export interface VaultPassphraseChangeStatus {
  /** The vault is sealed after a confirmed passphrase change; explicitly unlock with the new phrase before protected use. */
  state: VaultPassphraseChangeState
}
/** Transient passphrase proof for creating or unlocking the local vault. Mutations must never be automatically replayed. */
export interface VaultPassphraseParams {
  /** Transient secret input, never logged or saved. Strength and byte bounds are owned by defaults/vault-contract.json. */
  passphrase: string
}
/** A new recovery code for the person to write down. It opens nothing until vault.confirmRecoveryCode is sent the same code on this connection. */
export interface VaultRecoveryCode {
  /** Seven groups of four letters and digits joined by dashes. Never logged or saved by the gateway. */
  code: string
}
/** A recovery code the person typed. Case, spaces, dashes and look-alike letters are forgiven. */
export interface VaultRecoveryCodeParams {
  /** Transient secret input, never logged or saved. */
  code: string
}
/** One key a person gave Nessa a name for. The key itself is never returned. */
export interface Secret {
  /** The name it is used by. */
  name: string
  /** Whose key it is, to show, such as OpenAI. */
  service?: string
  /** The last four letters of the key, to tell it from another one. */
  lastFour: string
  /** memory: until the gateway stops, or a day. vault: until it is deleted. */
  keptIn: "memory" | "vault"
  /** When a key kept in memory is forgotten, in Unix milliseconds. Left out for one in the vault. */
  endsAtMs?: number
}
/** The calling person's named keys (secrets.list, secrets.set, secrets.lend, secrets.delete). */
export interface Secrets {
  /** Each key, those in memory first. */
  items: Secret[]
  /** The vault is locked or not set up, so the keys in it are missing here. */
  vaultLocked: boolean
}
/** Keep a key under a name and give it to one session (secrets.set). The same name with the same key again only gives it to the session, or moves it to the vault. The same name with another key is refused. */
export interface SecretSetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The name to use it by. */
  name: string
  /** The key. It is kept as asked, and never returned, recorded or logged. */
  value: string
  /** The session that may use it. */
  sessionId: string
  /** memory: until the gateway stops, or a day. vault: until it is deleted. */
  keptIn: "memory" | "vault"
  /** Whose key it is, to show, such as OpenAI. */
  service?: string
}
/** Let one more session use a key that is kept (secrets.lend). */
export interface SecretLendParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The key. */
  name: string
  /** The session that may use it from now on. */
  sessionId: string
}
/** Forget a key (secrets.delete). A command that is running with it goes on. */
export interface SecretDeleteParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The key. */
  name: string
}
/** Why a named key was refused. secret_name_taken: the name holds another key, and nothing was replaced. secret_not_found: no saved key has this name. secret_limit_reached: there is no room for one more. vault_locked: unlock the vault or set it up first. audit_unavailable: it could not be recorded. unavailable: it could not be read or kept. Nothing was done, unless the answer says that the outcome is unknown: then list the keys. */
export const SecretErrorCode = {
  SecretNameTaken: "secret_name_taken",
  SecretNotFound: "secret_not_found",
  SecretLimitReached: "secret_limit_reached",
  VaultLocked: "vault_locked",
  AuditUnavailable: "audit_unavailable",
  Unavailable: "unavailable",
} as const
export type SecretErrorCode = (typeof SecretErrorCode)[keyof typeof SecretErrorCode]
/** Redacted local-vault failures. vault_device_key_missing: this computer's key store has no key for this vault, so only the recovery code opens it. vault_device_key_unavailable: this computer has no key store, or it would not answer. vault_recovery_code_needed: a short password needs a recovery code made and typed back first. vault_recovery_code_invalid: the code was mistyped. vault_wrong_recovery_code: a well-formed code for something else. vault_recovery_code_not_confirmed: the new code may or may not open the vault, which is locked now. vault_password_change_needed: this vault was opened with a recovery code or has an older password, so set a password first. Wrong passphrase can also mean damaged authenticated ciphertext; no failure resets the vault. */
export const VaultErrorCode = {
  Unavailable: "unavailable",
  VaultLocked: "vault_locked",
  VaultPassphrasePolicy: "vault_passphrase_policy",
  VaultWrongPassphrase: "vault_wrong_passphrase",
  Busy: "busy",
  VaultCooldown: "vault_cooldown",
  VaultConnectionClosed: "vault_connection_closed",
  VaultHeldElsewhere: "vault_held_elsewhere",
  VaultAlreadyConfigured: "vault_already_configured",
  VaultLimitReached: "vault_limit_reached",
  AuditUnavailable: "audit_unavailable",
  VaultUnchanged: "vault_unchanged",
  VaultUnchangedUnrecorded: "vault_unchanged_unrecorded",
  VaultChangeUnconfirmed: "vault_change_unconfirmed",
  VaultChangeUnconfirmedUnrecorded: "vault_change_unconfirmed_unrecorded",
  VaultChangedUnrecorded: "vault_changed_unrecorded",
  VaultDeviceKeyMissing: "vault_device_key_missing",
  VaultDeviceKeyUnavailable: "vault_device_key_unavailable",
  VaultRecoveryCodeNeeded: "vault_recovery_code_needed",
  VaultRecoveryCodeInvalid: "vault_recovery_code_invalid",
  VaultWrongRecoveryCode: "vault_wrong_recovery_code",
  VaultRecoveryCodeNotConfirmed: "vault_recovery_code_not_confirmed",
  VaultPasswordChangeNeeded: "vault_password_change_needed",
} as const
export type VaultErrorCode = (typeof VaultErrorCode)[keyof typeof VaultErrorCode]
/** Connect a user-owned Boat account. The gateway validates the token and its release worker image, configures its dedicated agent environment, then encrypts the token in the unlocked vault. Does not authenticate a model subscription. */
export interface BoatConnectParams {
  /** Boat infrastructure token. Never returned or logged. */
  token: string
}
/** Typed Boat connection refusals. boat_sign_in_unavailable: this build names no Boat OAuth app, so boat.signIn is not offered; a pasted token still is. Worker unavailable requires a matching Nessa release image; environment blocks credentials requires allowing connected agents in the dedicated Boat environment. No code or diagnostic contains credential values. */
export const BoatErrorCode = {
  VaultLocked: "vault_locked",
  InvalidRequest: "invalid_request",
  Unavailable: "unavailable",
  BoatResourceMissing: "boat_resource_missing",
  BoatUnreachable: "boat_unreachable",
  BoatEnvironmentBlocksCredentials: "boat_environment_blocks_credentials",
  BoatSignInUnavailable: "boat_sign_in_unavailable",
} as const
export type BoatErrorCode = (typeof BoatErrorCode)[keyof typeof BoatErrorCode]
/** Secret-free saved Boat connection state. Connected means validation succeeded when saved; it does not attest a current model turn or revoke credentials in existing VMs. */
export interface BoatStatus {
  /** Locked when the vault cannot be read, disconnected when no connection is saved, or connected after validation and encrypted persistence. */
  state: "locked" | "disconnected" | "connected"
  /** The dedicated Boat environment saved with this connection; present only while connected. */
  environment?: string
  /** The release-owned shared worker image saved with this connection; present only while connected. */
  image?: string
  /** How the saved connection was made: Sign in with Boat, whose access token the gateway renews itself, or a pasted API token. Present only while connected. */
  via?: "signIn" | "token"
  /** The Boat account Sign in with Boat signed in as; present only while connected via signIn. */
  login?: string
  /** Whether boat.signIn is offered: this build names a Boat OAuth app. */
  signInAvailable?: boolean
  /** The Sign in with Boat in progress, or the one that last failed; absent when none is running and none failed. */
  signIn?: BoatSignInState
}
/** Where the gateway's Sign in with Boat stands. boat.signIn starts one (ending any earlier one): the gateway listens on this machine's loopback for Boat's redirect, exchanges the code with PKCE, reads the account, validates and saves the connection like boat.connect, and renews the one-hour access token itself from then on. boat.cancelSignIn stops waiting. */
export interface BoatSignInState {
  /** Waiting for the browser to come back from Boat, or the last sign-in ended without a connection. Absent (no signIn) when no sign-in is running and none failed. */
  state: "waiting" | "failed"
  /** While waiting: the Boat page where the person approves Nessa. Holds no secret: the code it leads to is useless without the verifier the gateway keeps. */
  url?: string
  /** When failed: denied (the person chose Cancel on Boat), expired (no answer in 10 minutes), rejected (the redirect was not Boat's), boat_unreachable (Boat refused or did not answer the code exchange), or a BoatErrorCode from saving the connection. */
  cause?: string
}
/** Connect a user-owned Agent37 workspace. The gateway makes this install's SSH key, registers it with the workspace, checks the release's pinned runtime template, then encrypts the key, the SSH key and the template in the unlocked vault. */
export interface Agent37ConnectParams {
  /** Agent37 workspace API key (sk_live_...). Never returned or logged. */
  key: string
}
/** Typed Agent37 connection refusals. Not configured: no workspace is saved. Unavailable: the key was refused, the wallet or instance limit does not allow it, or the release's runtime template is not published there. No code or diagnostic contains credential values. */
export const Agent37ErrorCode = {
  VaultLocked: "vault_locked",
  Agent37NotConnected: "agent37_not_connected",
  InvalidRequest: "invalid_request",
  Unavailable: "unavailable",
  Agent37ResourceMissing: "agent37_resource_missing",
  Agent37Unreachable: "agent37_unreachable",
  Agent37Unavailable: "agent37_unavailable",
} as const
export type Agent37ErrorCode = (typeof Agent37ErrorCode)[keyof typeof Agent37ErrorCode]
/** Secret-free saved Agent37 connection state. Connected means validation succeeded when saved. */
export interface Agent37Status {
  /** Locked when the vault cannot be read, disconnected when no workspace is saved, or connected after validation and encrypted persistence. */
  state: "locked" | "disconnected" | "connected"
  /** The pinned runtime template release new VMs are made from; present only while connected. */
  template?: string
}
/** A cloud that makes thread VMs. */
export const Cloud = { Boat: "boat", Agent37: "agent37" } as const
export type Cloud = (typeof Cloud)[keyof typeof Cloud]
/** Make new thread VMs on this cloud, which must be connected. A thread whose VM exists stays on the cloud it was made on. */
export interface BoxesSetProviderParams {
  cloud: Cloud
}
/** Typed refusals of the cloud choice. Not configured: the cloud chosen has no saved connection. Storage unavailable: the choice, or its record, could not be read or kept. */
export const CloudErrorCode = {
  VaultLocked: "vault_locked",
  BoxProviderNotConnected: "box_provider_not_connected",
  InvalidRequest: "invalid_request",
  Unavailable: "unavailable",
} as const
export type CloudErrorCode = (typeof CloudErrorCode)[keyof typeof CloudErrorCode]
/** The cloud new thread VMs are made on. */
export interface CloudChoice {
  /** The cloud chosen for new thread VMs. */
  cloud: Cloud
}
/** A usual place on a computer. */
export const MachinePlaceKind = {
  Home: "home",
  Desktop: "desktop",
  Documents: "documents",
  Downloads: "downloads",
} as const
export type MachinePlaceKind = (typeof MachinePlaceKind)[keyof typeof MachinePlaceKind]
/** A usual place on this computer. */
export interface MachinePlace {
  /** Which one it is. */
  kind: MachinePlaceKind
  /** The folder's name. */
  name: string
  /** The folder, as a whole path. */
  path: string
}
/** The usual places of this computer. */
export interface MachineFoldersListPlacesResult {
  /** The home folder first, then the ones that are there. */
  items: MachinePlace[]
}
/** What a name in a folder is. */
export const MachineEntryKind = { Folder: "folder", File: "file" } as const
export type MachineEntryKind = (typeof MachineEntryKind)[keyof typeof MachineEntryKind]
/** One name in a folder of this computer. */
export interface MachineEntry {
  /** The name. */
  name: string
  /** Where it is, as a whole path. */
  path: string
  /** What it is. A link is what it leads to. */
  kind: MachineEntryKind
  /** True for a folder that git keeps. */
  repository: boolean
  /** When it was last changed, in milliseconds since 1970. Absent when the computer doesn't say. */
  changedAtMs?: number
}
/** List what is in a folder of this computer (machineFolders.list). Only for who may administer it. */
export interface MachineFoldersListParams {
  /** The folder, as a whole path. */
  path: string
  /** The previous page's next. Omit for the first page. */
  after?: string
}
/** One page of what is in a folder. */
export interface MachineFoldersListResult {
  /** The folder, as a whole path. */
  path: string
  /** Its folders and files by name, without those that begin with a dot. */
  items: MachineEntry[]
  /** Send as after to read the next page. Absent at the end. */
  next?: string
}
/** Look for a name below a folder of this computer (machineFolders.search). Only for who may administer it. */
export interface MachineFoldersSearchParams {
  /** Where to look, as a whole path. */
  path: string
  /** Part of the name, in any case. */
  words: string
}
/** The names found below a folder, the nearest first. */
export interface MachineFoldersSearchResult {
  /** The folders and files found. */
  items: MachineEntry[]
  /** True when there may be more than was found in time. */
  truncated: boolean
}
/** Make a folder on this computer (machineFolders.create). Only for who may administer it. */
export interface MachineFoldersCreateParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The folder to make it in, as a whole path. */
  path: string
  /** The new folder's name. */
  name: string
}
/** Why a folder of this computer could not be listed or made. path_not_found: there is no such folder. not_a_folder: the path is a file. folder_denied: the computer doesn't let Nessa in. folder_exists: something there has the name. folder_name_refused: a folder can't have the name. */
export const MachineFolderErrorCode = {
  PathNotFound: "path_not_found",
  NotAFolder: "not_a_folder",
  FolderDenied: "folder_denied",
  FolderExists: "folder_exists",
  FolderNameRefused: "folder_name_refused",
} as const
export type MachineFolderErrorCode =
  (typeof MachineFolderErrorCode)[keyof typeof MachineFolderErrorCode]
/** Typed refusals of the AWS setup and sign-in methods. Unavailable: this gateway does not offer the setup. Not open: no setup is open. Moved on: the press named a setup or an attempt that is over. Signed out: the profile signs in with the browser and has to be signed in again. Denied, unavailable and stuck say why opening the profile's AWS clients or reading the release failed. Region unknown: Nessa cannot sign in through that region. No browser sign-in: the profile gets its keys another way. Sign-in not open and moved on: no sign-in was started, or the press named one that is over or something that was not shown. Audit unavailable: the record of who asked could not be kept, so nothing was asked for or its record is missing. */
export const AwsSetupErrorCode = {
  InvalidRequest: "invalid_request",
  NotSupported: "not_supported",
  AwsSetupNotOpen: "aws_setup_not_open",
  AwsSetupMovedOn: "aws_setup_moved_on",
  AwsProfileUnknown: "aws_profile_unknown",
  AwsRegionNeeded: "aws_region_needed",
  AwsSignedOut: "aws_signed_out",
  AwsDenied: "aws_denied",
  AwsUnavailable: "aws_unavailable",
  AwsStackStuck: "aws_stack_stuck",
  AwsRegionUnknown: "aws_region_unknown",
  AwsNoBrowserSignIn: "aws_no_browser_sign_in",
  AwsSignInNotOpen: "aws_sign_in_not_open",
  AwsSignInMovedOn: "aws_sign_in_moved_on",
  AuditUnavailable: "audit_unavailable",
} as const
export type AwsSetupErrorCode = (typeof AwsSetupErrorCode)[keyof typeof AwsSetupErrorCode]
/** How an AWS profile gets its keys. */
export const AwsProfileKind = {
  Console: "console",
  Keys: "keys",
  SingleSignOn: "singleSignOn",
  AssumedRole: "assumedRole",
  Process: "process",
  Other: "other",
} as const
export type AwsProfileKind = (typeof AwsProfileKind)[keyof typeof AwsProfileKind]
/** One AWS profile found on this computer. */
export interface AwsProfile {
  /** Profile name as the AWS files spell it. */
  name: string
  /** Region the profile names, when it names one. */
  region?: string
  /** How the profile gets its keys. */
  kind: AwsProfileKind
  /** The AWS account the profile signs in to, for a profile that signs in with the browser. */
  account?: string
  /** Who the profile signs in as: the user or role name, for a profile that signs in with the browser. */
  identity?: string
}
/** One AWS region. */
export interface AwsRegion {
  /** The region's id. */
  id: string
  /** Where the region is, in words. */
  name: string
}
/** The AWS profiles this computer has. */
export interface AwsSetupListProfilesResult {
  /** Profiles in the AWS config and credentials files, in file order. At most 64. */
  items: AwsProfile[]
  /** True when the files hold more profiles than are listed. */
  truncated: boolean
  /** The AWS regions a person can pick. */
  regions: AwsRegion[]
}
/** Where the AWS team gateway setup stands. */
export const AwsSetupStep = {
  Looking: "looking",
  Foreign: "foreign",
  Offering: "offering",
  Planning: "planning",
  Shown: "shown",
  Executing: "executing",
  Following: "following",
  Protecting: "protecting",
  Verifying: "verifying",
  Removable: "removable",
  Removing: "removing",
  Ready: "ready",
  Undone: "undone",
  NotServing: "notServing",
} as const
export type AwsSetupStep = (typeof AwsSetupStep)[keyof typeof AwsSetupStep]
/** What the setup offers to do to the stack. */
export const AwsSetupOffer = { Create: "create", Update: "update" } as const
export type AwsSetupOffer = (typeof AwsSetupOffer)[keyof typeof AwsSetupOffer]
/** What a change set does to one resource. */
export const AwsChangeAction = { Add: "add", Modify: "modify", Remove: "remove" } as const
export type AwsChangeAction = (typeof AwsChangeAction)[keyof typeof AwsChangeAction]
/** One resource a change set would change. */
export interface AwsChange {
  /** What happens to the resource. */
  action: AwsChangeAction
  /** The resource's name in the template. */
  logicalId: string
  /** The resource's CloudFormation type. */
  kind: string
  /** True when the change replaces the resource instead of changing it in place. */
  replaces: boolean
}
/** Why the setup's last step did not finish. */
export interface AwsSetupTrouble {
  /** Stable code for the kind of trouble. */
  code: string
  /** What AWS or this computer said. */
  message: string
}
/** The AWS team gateway setup as the gateway holds it. */
export interface AwsSetupView {
  /** Names this setup; a press must carry it. */
  setup: number
  /** Names this attempt within the setup; a press must carry it. */
  run: number
  /** The AWS profile the setup uses. */
  profile: string
  /** The AWS region the setup works in. */
  region: string
  /** The Nessa release the setup installs. */
  release: string
  /** Where the setup stands. */
  step: AwsSetupStep
  /** What the setup does, from the offer to its end. Absent when it has none or AWS does not say. */
  offer?: AwsSetupOffer
  /** The form the change set was made from, for a first setup. */
  form?: AwsSetupForm
  /** The changes of the change set being shown or applied. At most 256. */
  changes: AwsChange[]
  /** The resources AWS has begun on, in the order it began. At most 256. */
  made: AwsMade[]
  /** True once AWS began to take the change back. */
  undoing: boolean
  /** True when either list holds more than is listed. */
  truncated: boolean
  /** Why the last step did not finish, when it did not. */
  trouble?: AwsSetupTrouble
}
/** The setup after a request. */
export interface AwsSetupResult {
  /** The setup after the request was taken. */
  setup: AwsSetupView
}
/** The open AWS setup, when there is one. */
export interface AwsSetupGetResult {
  /** The open setup, absent when none is open. */
  setup?: AwsSetupView
}
/** Open a setup for one AWS profile, leaving any earlier one. */
export interface AwsSetupBeginParams {
  /** The AWS profile to use. */
  profile: string
  /** The region to work in when the profile names none or another is wanted. */
  region?: string
}
/** What the admin fills in for a first setup. */
export interface AwsSetupForm {
  /** The name the gateway will answer at. */
  gatewayAddress: string
  /** The first admin's email address. */
  adminEmail: string
  /** The sizes written into the CloudFormation file. */
  sizes: AwsSetupSizes
  /** The company's own sign-in. Absent: the stack makes accounts for the team in AWS. */
  signIn?: AwsSetupSignIn
}
/** A sign-in the company already has, such as Okta or Microsoft Entra. */
export interface AwsSetupSignIn {
  /** The https address of the company's OpenID Connect sign-in. */
  issuer: string
  /** The client id Nessa has there. It has no secret. */
  clientId: string
}
/** The EC2 instance type the gateway runs on. */
export const AwsGatewaySize = {
  T3Micro: "t3.micro",
  T3Small: "t3.small",
  T3Medium: "t3.medium",
  T3Large: "t3.large",
} as const
export type AwsGatewaySize = (typeof AwsGatewaySize)[keyof typeof AwsGatewaySize]
/** The RDS instance class of the database. */
export const AwsDatabaseSize = {
  DbT4gMicro: "db.t4g.micro",
  DbT4gSmall: "db.t4g.small",
  DbT4gMedium: "db.t4g.medium",
  DbT4gLarge: "db.t4g.large",
} as const
export type AwsDatabaseSize = (typeof AwsDatabaseSize)[keyof typeof AwsDatabaseSize]
/** The sizes an admin picks for a first setup. */
export interface AwsSetupSizes {
  /** The gateway's instance type. */
  gateway: AwsGatewaySize
  /** The database's instance class. */
  database: AwsDatabaseSize
  /** Whether a standby database is kept in a second zone. */
  twoZones: boolean
}
/** Ask for the CloudFormation file a first setup uploads. */
export interface AwsSetupGetTemplateParams {
  /** The sizes to write into the file; absent, it keeps its own. */
  sizes?: AwsSetupSizes
}
/** The CloudFormation file. */
export interface AwsSetupGetTemplateResult {
  /** The CloudFormation file, exactly as it is uploaded. */
  template: string
}
/** Where one resource stands in the change AWS is applying. Stopped: AWS gave up on it because another one failed. Undone: AWS put it back as it was. Kept: AWS left it in the account on purpose when it undid the rest. Not removed: AWS could not take it back. */
export const AwsMadeState = {
  Working: "working",
  Done: "done",
  Failed: "failed",
  Stopped: "stopped",
  Undoing: "undoing",
  Undone: "undone",
  Kept: "kept",
  NotRemoved: "notRemoved",
} as const
export type AwsMadeState = (typeof AwsMadeState)[keyof typeof AwsMadeState]
/** One resource of the change AWS is applying. */
export interface AwsMade {
  /** The resource's name in the CloudFormation file. */
  logicalId: string
  /** The CloudFormation resource type. */
  kind: string
  /** Where it stands. */
  state: AwsMadeState
  /** Why AWS could not make it, in AWS's words, empty when AWS gave none. Kept while AWS takes the change back; absent for one that did not fail. */
  failure?: string
  /** When AWS began, in milliseconds since 1970. */
  beganAtMs: number
  /** When AWS ended, absent while it works. */
  endedAtMs?: number
  /** What AWS said about one it could not take back. */
  reason?: string
}
/** Ask AWS for the change set of what is offered. */
export interface AwsSetupPlanParams {
  /** The setup the window saw. */
  setup: number
  /** The attempt the window saw. */
  run: number
  /** The form, for a first setup. */
  form?: AwsSetupForm
}
/** A press on the setup the window saw. */
export interface AwsSetupPressParams {
  /** The setup the window saw. */
  setup: number
  /** The attempt the window saw. */
  run: number
}
/** Close a setup; AWS keeps whatever it was doing. */
export interface AwsSetupCloseParams {
  /** The setup to close. */
  setup: number
}
/** Ask where the gateway of the open setup answers. */
export interface AwsSetupGetGatewayParams {
  /** The open setup. */
  setup: number
}
/** Where the team gateway answers. */
export interface AwsSetupGetGatewayResult {
  /** The https origin the gateway answers at, absent while the stack names none. */
  origin?: string
  /** The gateway's public address, absent while the stack names none. */
  pointAt?: string
  /** Whether the stack made the name's DNS record. When false, the name must be pointed at pointAt by hand. */
  recorded: boolean
  /** The company's own sign-in the stack uses, absent when it made accounts in AWS. */
  issuer?: string
}
/** Where signing in to AWS stands. */
export const AwsSignInStep = {
  Opening: "opening",
  Waiting: "waiting",
  Finishing: "finishing",
  Account: "account",
  Role: "role",
  Done: "done",
  Failed: "failed",
} as const
export type AwsSignInStep = (typeof AwsSignInStep)[keyof typeof AwsSignInStep]
/** Why signing in to AWS failed. Not recorded: the profile was saved, but the record of it was not. */
export const AwsSignInCause = {
  Cancelled: "cancelled",
  Expired: "expired",
  NotAllowed: "notAllowed",
  Refused: "refused",
  Unreachable: "unreachable",
  UnknownAddress: "unknownAddress",
  NoAccess: "noAccess",
  NotSaved: "notSaved",
  NotRecorded: "notRecorded",
} as const
export type AwsSignInCause = (typeof AwsSignInCause)[keyof typeof AwsSignInCause]
/** One AWS account a company sign-in reaches. */
export interface AwsSignInAccount {
  /** The account's number. */
  id: string
  /** The account's name. */
  name: string
}
/** Signing in to AWS with the browser. */
export interface AwsSignInView {
  /** Names this sign-in; every later press must carry it. */
  attempt: number
  /** Where the sign-in stands. */
  step: AwsSignInStep
  /** The AWS page to open in the browser, while waiting for the person. */
  url?: string
  /** The accounts to choose from. */
  accounts?: AwsSignInAccount[]
  /** True when there are more accounts, or more roles, than are listed. */
  truncated?: boolean
  /** The chosen account, while its role is chosen. */
  account?: AwsSignInAccount
  /** The roles to choose from. */
  roles?: string[]
  /** The AWS profile that is signed in, once done. */
  profile?: string
  /** Why it failed. */
  cause?: AwsSignInCause
}
/** The sign-in after a request. */
export interface AwsSignInResult {
  /** The sign-in as it now stands. */
  signIn: AwsSignInView
}
/** The latest AWS sign-in, when there was one. */
export interface AwsSignInGetResult {
  /** The latest sign-in, absent when none was started. */
  signIn?: AwsSignInView
}
/** Sign in to AWS with the browser, leaving any earlier sign-in. */
export interface AwsSignInBeginParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The region to sign in through and work in. */
  region: string
  /** The company's AWS access portal address. Absent for an AWS account's own sign-in. */
  startUrl?: string
}
/** Sign a profile in again. */
export interface AwsSignInRenewParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The AWS profile to sign in again. */
  profile: string
}
/** Choose an account, or a role in the chosen account. */
export interface AwsSignInAnswerParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Names this sign-in; every later press must carry it. */
  attempt: number
  /** The account's number. */
  account: string
  /** The role, when roles are shown. */
  role?: string
}
/** Stop signing in. */
export interface AwsSignInCancelParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Names this sign-in; every later press must carry it. */
  attempt: number
}
/** Where a Cloud Box stands. asking: its cloud was asked for a machine and has not given a clear answer. setting_up: its machine is there and Nessa is installed on it. stopping: its cloud was asked to stop it and has not said that it did. refused: its machine is gone or is not what Nessa asked for (refusedFor says which). removing: it is being removed, and is asked for again until its cloud has nothing left of it. failed: it has no machine, and asking for the box again gets it one. */
export const CloudBoxState = {
  Asking: "asking",
  SettingUp: "setting_up",
  Running: "running",
  Stopping: "stopping",
  Sleeping: "sleeping",
  Refused: "refused",
  Removing: "removing",
  Failed: "failed",
} as const
export type CloudBoxState = (typeof CloudBoxState)[keyof typeof CloudBoxState]
/** Secret-free summary of a persistent cloud gateway VM. */
export interface CloudBoxSummary {
  /** Stable UUID identifying this cloud box. */
  boxId: string
  /** Human-readable display name for this cloud box. */
  name: string
  /** Cloud provider hosting this persistent gateway VM. */
  cloud: Cloud
  /** The cloud's own id for the box's machine, once the cloud gave one. */
  machine?: string
  /** Where the box's gateway was last reached (wss://), once it was set up. */
  url?: string
  /** Where the box stands. */
  state: CloudBoxState
  /** The box may have a machine that runs, and so may cost money. False only when its cloud said that it rests, or that it has none. */
  mayRun: boolean
  /** Why the box's machine is not used. Given only while the box is refused. */
  refusedFor?: CloudBoxRefusedFor
  /** Other machines the cloud has under this box's key, by the cloud's id for them. Each may cost money. Deleting the box deletes them too. */
  extraMachines: string[]
  /** The machine lost the label that names it, so Nessa cannot delete it. It has to be deleted on the cloud's own site. */
  lostItsLabel: boolean
  /** The box was made with a cloud account other than the one connected now, or none is connected. Nothing is asked about it until its own account is connected again. */
  onAnotherAccount: boolean
  /** Unix epoch timestamp in milliseconds when provisioning was requested. */
  createdAtMs: number
  /** Unix epoch timestamp in milliseconds of the latest state transition. */
  updatedAtMs: number
}
/** Why a Cloud Box's machine is not used. gone: its cloud no longer has it. another_machine: its own machine is gone and another one carries its key. not_as_agreed: the machine is not what Nessa asked for; it is kept, because it may hold work. lost_its_label: the machine exists and no longer carries its key, so Nessa can neither use nor delete it. */
export const CloudBoxRefusedFor = {
  Gone: "gone",
  AnotherMachine: "another_machine",
  NotAsAgreed: "not_as_agreed",
  LostItsLabel: "lost_its_label",
} as const
export type CloudBoxRefusedFor =
  (typeof CloudBoxRefusedFor)[keyof typeof CloudBoxRefusedFor]
/** A machine on the person's cloud account that Nessa can't tell whose it is. Nessa never deletes one. */
export interface CloudMachine {
  /** The cloud that has it. */
  cloud: Cloud
  /** The cloud's own id for it. */
  id: string
}
/** Create and bootstrap a persistent cloud gateway VM, or finish the creation of the one the caller already named. */
export interface BoxesCreateParams {
  /** UUID the caller chose for this cloud box. Asking again with the same boxId resumes the same creation (a lost answer, a failed enrollment) instead of making a second VM; a box already admitted answers with a fresh credential. */
  boxId: string
  /** Display name for the new persistent cloud gateway VM. */
  name: string
  /** Connected cloud provider on which to create the VM. */
  cloud: Cloud
}
/** Answer the person's box on a cloud (boxes.ensure): the newest one this gateway holds being made or made is created again under its own id, resuming it or enrolling it again; with none, a new one named Cloud box is made. Nothing is deleted. Answered as boxes.create answers. */
export interface BoxesEnsureParams {
  /** The cloud whose box to find or make. */
  cloud: Cloud
}
/** Identify a persistent cloud gateway VM by its box ID. */
export interface CloudBoxIdParams {
  /** UUID identifying the target cloud box. */
  boxId: string
}
/** Rename a persistent cloud gateway VM. */
export interface BoxesRenameParams {
  /** UUID identifying the cloud box to rename. */
  boxId: string
  /** New display name for the cloud box. */
  name: string
}
/** Every Cloud Box, and what else the connected cloud accounts have. */
export interface BoxesListResult {
  /** Every box, machine and unread cloud is included. */
  complete: true
  /** Every box that has not been removed, whatever became of its machine, ordered by creation time. */
  items: CloudBoxSummary[]
  /** Machines on the connected accounts that belong to nothing Nessa knows, as the last list of each account had them. */
  otherMachines: CloudMachine[]
  /** The connected clouds whose machines could not be listed the last time, or were not listed yet. otherMachines and extraMachines may be old or missing for them. */
  unread: Cloud[]
}
/** Newly created cloud gateway VM summary and one-time enrollment credential. */
export interface CloudBoxCreateResult {
  /** Summary of the newly created cloud gateway VM. */
  cloudBox: CloudBoxSummary
  /** Enrollment credential the box's gateway issued for this answer, so the caller can pair immediately. Never the gateway's owner token. */
  credential: string
}
/** Endpoint returned after waking a persistent cloud gateway VM; which gateway answers there is checked from its own handshake. */
export interface BoxesWakeResult {
  /** UUID of the woken cloud box. */
  boxId: string
  /** Current wss:// endpoint URL, refreshed if rotated on wake. */
  url: string
}
/** Updated persistent cloud gateway VM summary. */
export interface CloudBoxResult {
  /** Updated cloud box summary. */
  cloudBox: CloudBoxSummary
}
/** What became of a Cloud Box that was asked to be deleted. */
export interface BoxesDeleteResult {
  /** UUID of the deleted cloud box. */
  boxId: string
  /** True once the box's cloud answered that it has nothing left of the box. False while the box is still being removed: it stays on the list as removing, and Nessa asks again by itself. */
  deleted: boolean
}
/** Take a box off the list without touching its machine. Only for a box whose own cloud account is not the one connected (box_on_this_account otherwise). */
export interface BoxesRemoveParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** UUID of the box to take off the list. */
  boxId: string
}
/** The box is off the list. Its machine was not touched and may still cost money on the account it was made with. */
export interface BoxesRemoveResult {
  /** The requestId that was sent. */
  requestId: string
  /** UUID of the box. */
  boxId: string
}
/** Typed refusal codes for persistent cloud gateway VM lifecycle operations. box_in_use: boxes.delete named a box some project's new sessions start on (projects.setHome); nothing was deleted. box_stopping: the box was asked to stop and its cloud does not yet say whether it did; asking again shortly settles it. box_still_running: its cloud did not stop it. box_being_removed: the box is being removed and can only go. box_on_another_account: the box was made with another account of its cloud; nothing was asked about it. box_on_this_account: boxes.remove named a box whose own account is connected; boxes.delete removes it. box_not_offered: the cloud cannot make such a box. box_not_running: the box's machine does not run yet. box_held: the machine is being moved. box_sign_in_refused: the cloud no longer accepts the saved sign-in. box_no_funds: the cloud account has no money or room left for this. box_account_not_ready: the cloud account is not ready to make boxes. box_no_clear_answer: the cloud did not answer clearly, so a machine may exist; asking again with the same box id never makes a second one. box_several_machines: the cloud has more than one machine for this box. box_still_being_set_up: the machine is not finished yet. box_admission_refused: the machine is not what Nessa asked for. box_machine_gone: the cloud no longer has the machine. box_another_machine: the box's own machine is gone and another one carries its key. box_lost_its_label: the box's machine exists and no longer carries its key. box_image_missing: the cloud no longer has the system Nessa starts boxes from. Whether anything changed is said by the refusal's applied field, never by its code. */
export const CloudBoxErrorCode = {
  InvalidRequest: "invalid_request",
  VaultLocked: "vault_locked",
  BoxProviderNotConnected: "box_provider_not_connected",
  BoxNotFound: "box_not_found",
  BoxExists: "box_exists",
  BoxNotActive: "box_not_active",
  BoxActiveWork: "box_active_work",
  BoxInUse: "box_in_use",
  BoxStopping: "box_stopping",
  BoxStillRunning: "box_still_running",
  BoxBeingRemoved: "box_being_removed",
  BoxOnAnotherAccount: "box_on_another_account",
  BoxOnThisAccount: "box_on_this_account",
  BoxNotOffered: "box_not_offered",
  BoxNotRunning: "box_not_running",
  BoxHeld: "box_held",
  BoxSignInRefused: "box_sign_in_refused",
  BoxNoFunds: "box_no_funds",
  BoxAccountNotReady: "box_account_not_ready",
  BoxNoClearAnswer: "box_no_clear_answer",
  BoxSeveralMachines: "box_several_machines",
  BoxStillBeingSetUp: "box_still_being_set_up",
  BoxAdmissionRefused: "box_admission_refused",
  BoxMachineGone: "box_machine_gone",
  BoxAnotherMachine: "box_another_machine",
  BoxLostItsLabel: "box_lost_its_label",
  BoxImageMissing: "box_image_missing",
  BoxBootstrapFailed: "box_bootstrap_failed",
  Unavailable: "unavailable",
} as const
export type CloudBoxErrorCode = (typeof CloudBoxErrorCode)[keyof typeof CloudBoxErrorCode]
/** Disable automatic stop or stop after a positive duration, including active work. */
export const VmLifetimeMode = { Never: "never", After: "after" } as const
export type VmLifetimeMode = (typeof VmLifetimeMode)[keyof typeof VmLifetimeMode]
/** Positive whole seconds representable by the Boat provider. */
export type VmLifetimeSeconds = number
/** Use the default (or reset the global initial choice), disable auto-stop, or choose a finite lifetime. */
export const BoatRuntimeSelection = {
  Default: "default",
  Never: "never",
  After: "after",
} as const
export type BoatRuntimeSelection =
  (typeof BoatRuntimeSelection)[keyof typeof BoatRuntimeSelection]
/** Read the owner-only registered webhook checkpoint. Performs no canonical record I/O or delivery control. */
export interface SessionsGetWebhookCursorParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The actual registered webhook target credential owned by this session owner; this is not a paired-device selector. */
  credentialId: string
  /** Explicitly request a separately observed canonical Head under current owner read authority. Omitted/false performs no canonical admission or physical Head I/O. This does not reconcile or mutate the native checkpoint. */
  includeSourceHead?: boolean
}
/** Reset only a frozen webhook checkpoint. requestId is its server-issued frozen capture UUID. Fresh owner authorization applies on replay; no caller-supplied scope or offset is accepted. */
export interface SessionsResetWebhookCursorParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The actual registered webhook target credential owned by this session owner; this is not a paired-device selector. */
  credentialId: string
  /** The frozen capture UUID returned by the owner cursor query. Explicit retries retain this exact identity. */
  requestId: string
}
/** Current native scoped checkpoint, without reconciliation or publication. An explicitly requested observedSourceHead is read afterward under current owner authority; compare complete scopes before positions. requestId is available only while reset-required. Neither observation grants receiver or send authority. */
export interface SessionsGetWebhookCursorResult {
  /** Complete scope/incarnation bound to the native checkpoint; its presence grants no read or delivery authority. */
  scope: RecordScope
  /** Canonical unsigned decimal position committed in this native scope. */
  position: string
  /** Whether fresh source capture requires an explicit owner reset for this frozen generation. */
  resetRequired: boolean
  /** Frozen capture UUID when resetRequired is true; null otherwise. Not a caller-selected rewind identity. */
  requestId: string | null
  /** Present only when explicitly requested and successfully read. Observed after the native checkpoint; these are separate non-atomic observations. Not a delivery, reset, publication or current-at-commit acknowledgement. */
  observedSourceHead?: SessionsGetRecordsHeadResult
}
/** Immutable result: reset applied for this explicitly observed scope at position zero. Does not promise current-at-commit, resumed delivery or current resetRequired status. Same request replays this result without another rewind. */
export interface SessionsResetWebhookCursorResult {
  /** Original frozen capture request UUID; matching replay returns the same selection without another rewind. */
  requestId: string
  /** Immutable native selection and audit receipt UUID for this applied reset. */
  receiptId: string
  /** Complete server-observed incarnation selected by this reset. It need not remain current when the native commit completes. */
  scope: RecordScope
  /** Scoped checkpoint selected by the reset, always zero in the returned observed incarnation. */
  position: "0"
  /** Original native selection observation time in Unix milliseconds, retained unchanged on replay. */
  appliedAtMs: number
}
/** Result of voice.getStatus, voice.setKey and voice.deleteKey: whether the gateway holds a realtime voice key. The key itself is never returned. */
export interface VoiceStatus {
  /** Whether a key is saved in the gateway's vault. */
  keySaved: boolean
  /** The realtime model a call runs. */
  model: string
}
/** Save the realtime voice provider's API key in the gateway's vault, replacing any saved one (voice.setKey). */
export interface VoiceSetKeyParams {
  /** The key: printable ASCII with no spaces. */
  key: string
}
/** A section-wide voice session: decisions covers every waiting, already-shown ask asked of the caller. */
export const VoiceCallPlace = { Decisions: "decisions" } as const
export type VoiceCallPlace = (typeof VoiceCallPlace)[keyof typeof VoiceCallPlace]
/** Start a voice call about one session or over the Decisions queue (voice.startCall): pass either sessionId for a chat call or place: "decisions" for a Decisions session. */
export interface VoiceStartCallParams {
  /** A chat call: the session the call talks to. Mutually exclusive with place. */
  sessionId?: string
  /** A Decisions session call: one call grant over the person's waiting, shown asks, with a 30-second call lease pausing auto-pick. Mutually exclusive with sessionId. */
  place?: VoiceCallPlace
}
/** Renew or end a Decisions voice session grant and its auto-pick lease (voice.renewCall, voice.endCall). */
export interface VoiceCallLeaseParams {
  /** The Decisions call grant returned by voice.startCall. */
  grantId: string
}
/** Result of voice.renewCall: the new Unix millisecond deadline of the call's auto-pick lease. */
export interface VoiceRenewCallResult {
  /** Unix milliseconds when the lease expires if not renewed. */
  expiresAtMs: number
}
/** How the window connects a call. webrtc: OpenAI's realtime calls over WebRTC, with the microphone and spoken audio. scripted: a WebSocket carrying the same realtime events and no audio, served by a scripted provider the gateway was started with (the stress check's fake). */
export const VoiceTransport = { Webrtc: "webrtc", Scripted: "scripted" } as const
export type VoiceTransport = (typeof VoiceTransport)[keyof typeof VoiceTransport]
/** The functions a voice call may call. A chat call: send_to_agent sends what the person asked, in their own transcribed words, to the session as a message; stop_agent stops the agent's running turn, as the Stop button does. A Decisions session call: every tool names its askId; the six reads are answered by voice.callTool; open_decision, pick_choice, decide, undo, later, and rethink act through the window's Decisions viewer. */
export const VoiceToolName = {
  SendToAgent: "send_to_agent",
  StopAgent: "stop_agent",
  ReadSession: "read_session",
  ListChanges: "list_changes",
  ReadChange: "read_change",
  ListFiles: "list_files",
  ReadFile: "read_file",
  SearchFiles: "search_files",
  OpenDecision: "open_decision",
  PickChoice: "pick_choice",
  Decide: "decide",
  Undo: "undo",
  Later: "later",
  Rethink: "rethink",
} as const
export type VoiceToolName = (typeof VoiceToolName)[keyof typeof VoiceToolName]
/** What a decision call reads. read_session: earlier turns of the session, newest first, a page at a time. list_changes: the files the session changed. read_change: one changed file's diff. list_files: a folder inside the session's folder. read_file: a text file inside the session's folder. search_files: lines that contain a word, inside the session's folder. */
export const VoiceReadTool = {
  ReadSession: "read_session",
  ListChanges: "list_changes",
  ReadChange: "read_change",
  ListFiles: "list_files",
  ReadFile: "read_file",
  SearchFiles: "search_files",
} as const
export type VoiceReadTool = (typeof VoiceReadTool)[keyof typeof VoiceReadTool]
/** What to read, as the voice asked. Each tool reads only the fields it names. */
export interface VoiceReadArguments {
  /** list_files, read_file, read_change: a path relative to the session's folder. Empty or absent is the folder itself. */
  path?: string
  /** read_file and read_change: the byte to start from. read_session: how many turns to skip from the newest. */
  offset?: number
  /** search_files: the words to look for, matched without regard to case. */
  query?: string
}
/** One read a Decisions voice session asked for (voice.callTool). Answered only for a live Decisions grant minted for this caller while the named ask still waits and is shown. */
export interface VoiceCallToolParams {
  /** The grant voice.startCall returned for the call. */
  grantId: string
  /** The waiting ask whose asking chat and folder to read. */
  askId: string
  /** Which read. */
  tool: VoiceReadTool
  /** What to read. */
  arguments: VoiceReadArguments
}
/** Result of voice.callTool: plain text for the voice to read, at most 16 KiB, and where the next page starts when more follows. */
export interface VoiceCallToolResult {
  /** What was read, as plain text. A refused path or a file that cannot be read says so here in one line. */
  text: string
  /** read_session, read_file and read_change: present when more follows, the offset to read on from. Absent when this is the end. */
  next?: number
}
/** Result of voice.startCall: how to connect one call. The secret is good for one connection before expiresAtMs; what the call is told and may call was fixed when it was minted. */
export interface VoiceCall {
  /** How to connect. */
  transport: VoiceTransport
  /** Where to connect: the WebRTC offer's address, or the scripted provider's WebSocket. */
  callUrl: string
  /** The short-lived secret the connection presents. Never the saved key. */
  clientSecret: string
  /** Unix milliseconds after which the secret connects nothing. */
  expiresAtMs: number
  /** The realtime model the call runs. */
  model: string
  /** A Decisions session call's grant, named by each voice.callTool, voice.renewCall, voice.endCall, and voice-settled send. Absent for a chat call. */
  grantId?: string
  /** Unix milliseconds when the Decisions session's auto-pick lease expires unless renewed. Absent for a chat call. */
  leaseExpiresAtMs?: number
}
/** Why the gateway refused a voice method. not_supported: this gateway has no voice provider. voice_key_missing: no key is saved. voice_key_rejected: the provider refused the saved key. voice_unreachable: the provider could not be reached or answered something unreadable. unavailable: the vault could not save or delete the key; what was saved still is. audit_unavailable: the change could not be recorded, so nothing changed and no call started. vault_locked: unlock Nessa first. decision_not_waiting: the ask a decision call is about is not waiting in that session, or is not this caller's. voice_grant_unknown: no live grant by that id for this caller: the grant expired or was let go, or it was never this caller's. A grant whose ask stopped waiting answers decision_not_waiting. */
export const VoiceErrorCode = {
  NotSupported: "not_supported",
  VoiceKeyMissing: "voice_key_missing",
  VoiceKeyRejected: "voice_key_rejected",
  VoiceUnreachable: "voice_unreachable",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
  VaultLocked: "vault_locked",
  DecisionNotWaiting: "decision_not_waiting",
  VoiceGrantUnknown: "voice_grant_unknown",
} as const
export type VoiceErrorCode = (typeof VoiceErrorCode)[keyof typeof VoiceErrorCode]
/** Which agents a style is for: a project's coordinator, or every other session (a thread). */
export const ReplyStyleRole = { Coordinator: "coordinator", Session: "session" } as const
export type ReplyStyleRole = (typeof ReplyStyleRole)[keyof typeof ReplyStyleRole]
/** plain: Nessa's own plain style for the role. off: no style instructions; the agent talks as its harness does. custom: the person's own text. */
export const ReplyStyleMode = { Plain: "plain", Off: "off", Custom: "custom" } as const
export type ReplyStyleMode = (typeof ReplyStyleMode)[keyof typeof ReplyStyleMode]
/** One reply style. */
export interface ReplyStyleChoice {
  /** Which style. */
  mode: ReplyStyleMode
  /** The person's own style, as the agent is told it. Present only in custom mode. */
  text?: string
}
/** One level's own choices, one per role. A role left out follows the level above. */
export interface ReplyStyleRoles {
  /** The coordinator's own choice; omitted inherits. */
  coordinator?: ReplyStyleChoice
  /** Threads' own choice; omitted inherits. */
  session?: ReplyStyleChoice
}
/** Read how agents talk: the caller's Nessa-level choices and, for a project, its own. */
export interface ReplyStylesGetParams {
  /** Stored project identity; omitted, or default, reads the Nessa level. */
  projectId?: string
}
/** default: remove this level's choice, so it follows the level above (Nessa's plain style above the Nessa level). plain, off, custom: keep that choice. */
export const ReplyStyleSelection = {
  Default: "default",
  Plain: "plain",
  Off: "off",
  Custom: "custom",
} as const
export type ReplyStyleSelection =
  (typeof ReplyStyleSelection)[keyof typeof ReplyStyleSelection]
/** Save how one role's agents talk, at the Nessa level or for one project. Reaches sessions created after it: a session keeps the style it started with, because changing its prompt would start a fresh session that has forgotten it. Recorded in the settings audit. */
export interface ReplyStylesSetParams {
  /** Stored project identity; omitted saves the Nessa level. */
  projectId?: string
  /** Whose style changes. */
  role: ReplyStyleRole
  /** The choice; custom requires text. */
  mode: ReplyStyleSelection
  /** The person's own style. Leading and trailing space is removed and nothing may be left. Present only in custom mode. */
  text?: string
}
/** How agents talk, as one read: each level's own choices and what each role gets. */
export interface ReplyStyles {
  /** The stored project read or saved; omitted for the Nessa level. */
  projectId?: string
  /** The caller's Nessa-level choices. */
  nessa: ReplyStyleRoles
  /** The project's own choices; omitted for the Nessa level. */
  project?: ReplyStyleRoles
  /** The style each role's new sessions start with here. */
  effective: ReplyStyleEffective
}
/** The style each role's new sessions start with. */
export interface ReplyStyleEffective {
  /** What a new coordinator here is told. */
  coordinator: ReplyStyleChoice
  /** What a new thread here is told. */
  session: ReplyStyleChoice
}
/** One step of a piece of work. planning: works out the steps first. plan_review: looks for gaps in the plan. work: does the task. work_review: checks the result before it's done. docs: writes down what was done. */
export const WorkStep = {
  Planning: "planning",
  PlanReview: "plan_review",
  Work: "work",
  WorkReview: "work_review",
  Docs: "docs",
} as const
export type WorkStep = (typeof WorkStep)[keyof typeof WorkStep]
/** An agent, one of its models and a thinking level. */
export interface StepPick {
  /** The agent that does it. */
  agent: string
  /** The model it runs on. */
  model: string
  /** The thinking level it works at, one the model lists; omitted leaves the agent's own. */
  effort?: string
}
/** Read who does each step of a made project's work. A project the caller may not change, and the default project, are refused project_not_found. */
export interface StepAgentsGetParams {
  /** The made project. */
  projectId: string
}
/** Choose who does steps of a made project's work, or go back to what is suggested. An agent, model or level that can't start here is refused invalid_request and nothing changes. The project's main agent is told with its next turn. Recorded in the settings audit. */
export interface StepAgentsSetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The made project. */
  projectId: string
  /** The steps that change, all of them or none. */
  steps: WorkStep[]
  /** Who does them; omitted takes their picks back, so each is suggested again. */
  pick?: StepPick
}
/** One step and who does it. */
export interface StepAgent {
  /** Which step. */
  step: WorkStep
  /** Who Nessa suggests, from the agents that can start here; omitted when none can. */
  suggested?: StepPick
  /** Who a person picked; omitted when nobody did. */
  picked?: StepPick
  /** Who does it: the pick while it can start, else the suggestion. The project's main agent is told this. */
  used?: StepPick
}
/** Who does each step of a project's work. */
export interface StepAgents {
  /** The made project. */
  projectId: string
  /** Every step, in the order the work goes. */
  steps: StepAgent[]
}
/** The gateway's id for one terminal. */
export type TerminalId = string
/** The window's id for one view of a terminal (a pane, or a Run block's output). Unique within this connection. */
export type TerminalViewId = string
/** Start a terminal for the person (terminals.open). projectId: a shell in that project's folder and place (⌘J); sessionId with command: runs the command where that session's agent works (Run). Neither: a shell in no project. The gateway resolves the folder; a request never names one. */
export interface TerminalsOpenParams {
  /** Stable action identifier; a retry answers the terminal the first call started. */
  requestId: string
  /** The project the shell starts in; omitted is no project. */
  projectId?: string
  /** The session whose agent's folder a Run starts in. */
  sessionId?: string
  /** What Run runs, given to the person's login shell with -c. */
  command?: string
  /** Columns that fill the view. */
  cols: number
  /** Rows that fill the view. */
  rows: number
}
/** One of the person's terminals. */
export interface TerminalSummary {
  /** The terminal's id. */
  terminalId: TerminalId
  /** The shell's name, or the first line of what Run runs. */
  title: string
  /** shell: opened with ⌘J. run: started by Run in a reply. */
  kind: "shell" | "run"
  /** The project it belongs to; omitted is no project. */
  projectId?: string
  /** The session whose Run started it. */
  sessionId?: string
  /** The terminals.open request that started it, so the window can match a Run block to its terminal. */
  ofRequestId: string
  /** Where it started, on the machine it runs on. */
  folder: string
  /** The shell program. */
  shell: string
  /** The machine: here is the gateway's own, boat or agent37 for a cloud VM, or an SSH host name. */
  runsOn: string
  /** When it started, in milliseconds since the Unix epoch. */
  startedAtMs: number
  /** running until the program ends, then exited. */
  state: "running" | "exited"
  /** The exit code once exited; omitted when it was ended by a signal or is running. */
  exitStatus?: number
  /** When it ended, in milliseconds since the Unix epoch; only once exited. */
  endedAtMs?: number
  /** Most urgent active OSC 7501 program status record (or detected agent app) for this terminal. */
  programStatus?: TerminalProgramStatus
  /** While the terminal's program has asked to come back after a restart (OSC 7577): the command it would come back as, escaped for display. Shown, never run, by a surface. */
  resumeCommand?: string
  /** When a gateway restart opened this terminal again and started its kept program. */
  resumedAtMs?: number
}
/** Active program status for a terminal, from OSC 7501 (Program Status Protocol, rev 0.4). */
export interface TerminalProgramStatus {
  /** The program's reported state. */
  state: "idle" | "working" | "done" | "blocked" | "error"
  /** With blocked: what the program waits on the person for. */
  kind?: "permission" | "question" | "auth"
  /** Progress percentage (0 to 100) when working or blocked. */
  progress?: number
  /** Stable machine-readable program name (for example claude-code or codex). */
  app?: string
  /** Short human-readable label for the active status record. */
  title?: string
  /** Single-line human-readable status message. */
  msg?: string
  /** When this program status last changed, in milliseconds since the Unix epoch. */
  updatedAtMs: number
}
/** The terminal terminals.open started, or the one this requestId already started. */
export interface TerminalsOpenResult {
  /** The terminal that opened, or the one the same requestId opened before. */
  terminal: TerminalSummary
}
/** The person's terminals on this gateway, oldest first. After this answer the connection is sent terminals.listChanged whenever the list changes. */
export interface TerminalsListResult {
  /** The person's terminals, oldest first. */
  items: TerminalSummary[]
}
/** Which browser tabs an agent is acting in (window.agentTabsChanged). A reset is the whole list; any other is one tab starting or ending. */
export interface BrowserAgentChanged {
  /** The tab that changed; empty in a reset. */
  tab: string
  /** Whether an agent is acting in `tab` now. */
  active: boolean
  /** Forget every tab heard of before and take `tabs`. */
  reset: boolean
  /** Every tab an agent is acting in, in a reset; otherwise empty. */
  tabs: string[]
}
/** The person's terminals, whole, after a change (terminals.listChanged). Sent to a connection that has called terminals.list. */
export interface TerminalListed {
  /** The whole list after the change, oldest first. */
  terminals: TerminalSummary[]
}
/** Show a terminal in a view (terminals.attach), or make the view the size owner (terminals.focus), or report its new fit (terminals.fit). Attach sends a checkpoint of the screen then live terminals.outputAdded. Focus resizes the terminal to the view's fit when it differs; fit resizes it only when this view owns the size. */
export interface TerminalViewParams {
  /** The terminal. */
  terminalId: TerminalId
  /** The view, chosen by the window, unique per connection. */
  viewId: TerminalViewId
  /** Columns that fill the view. */
  cols: number
  /** Rows that fill the view. */
  rows: number
}
/** Stop showing a terminal in a view (terminals.detach). The terminal keeps running; if this view owned the size, the size is kept. */
export interface TerminalsDetachParams {
  /** The terminal. */
  terminalId: TerminalId
  /** The view, chosen by the window, unique per connection. */
  viewId: TerminalViewId
}
/** Bytes the person typed or pasted, for the terminal's program (terminals.write). */
export interface TerminalsWriteParams {
  /** The terminal. */
  terminalId: TerminalId
  /** The bytes, base64. */
  data: string
}
/** Read retained rows for one view (terminals.getHistory); the rows arrive as a history terminals.outputAdded for that view. Reading moves no other view. */
export interface TerminalsGetHistoryParams {
  /** The terminal. */
  terminalId: TerminalId
  /** The view, chosen by the window, unique per connection. */
  viewId: TerminalViewId
  /** The first history row to read, counted from the oldest kept. */
  start: number
  /** How many rows to read. */
  count: number
}
/** Read a terminal's lines as text (terminals.getText), without showing it anywhere. Nothing about the terminal changes. */
export interface TerminalsGetTextParams {
  /** The terminal. */
  terminalId: TerminalId
  /** The first line to read, counted from the oldest kept. Omitted, the newest lines are read, ending at the last one with text. */
  start?: number
  /** How many lines to read. */
  count: number
}
/** A terminal's lines as text, without colours or trailing spaces. Fewer lines than asked for come back when they do not fit one message: read on from start plus the lines received. A terminal printing fast may drop its oldest lines while it is read. */
export interface TerminalsGetTextResult {
  /** The first line answered, counted from the oldest kept. */
  start: number
  /** The lines, oldest first, one per row of the terminal: a long line wraps into several. */
  lines: string[]
  /** How many lines the terminal keeps now, its screen included. */
  total: number
}
/** End a terminal and remove it from the list (terminals.close): its program is hung up, then killed after 5 s. */
export interface TerminalsCloseParams {
  /** The terminal. */
  terminalId: TerminalId
}
/** Give a terminal the person's own name (terminals.rename); every window's list shows it. Kept while the terminal runs. */
export interface TerminalsRenameParams {
  /** The terminal. */
  terminalId: TerminalId
  /** The new name: 1 to 80 characters, no control characters, not only spaces. */
  title: string
}
/** One rule for which terminal programs come back after a restart. Never rules win over Allow rules; a program no Allow rule matches does not come back. */
export interface TerminalResumeRule {
  /** * for every program, a name (claude, nvim) for a program by the last part of its path, or an absolute path for exactly that file. */
  program: string
  /** Only where the program works in this absolute folder or one inside it. */
  folder?: string
  /** Only when every one of these is an argument of the command, exactly. */
  args?: string[]
  /** allow: matching programs come back. never: they never do. */
  action: "allow" | "never"
}
/** Whether terminal programs come back after the gateway restarts (OSC 7577), and which. Off until the person turns it on. */
export interface TerminalsSetResumeSettingsParams {
  /** On: terminals opened from now on are given an OSC7577_TOKEN, and programs the rules allow come back after a restart. Off: no token, and every kept program is forgotten. */
  enabled: boolean
  /** The rules, at most 64. */
  rules: TerminalResumeRule[]
}
/** One terminal program kept to come back after a restart. */
export interface TerminalSavedProgram {
  /** The terminal it comes back in, by the same id. */
  terminalId: TerminalId
  /** The terminal's name. */
  title: string
  /** The command, escaped for display. */
  command: string
  /** Where it runs, when known. */
  folder?: string
  /** When the program last reported it. */
  savedAtMs: number
  /** Whether the next restart starts it, under the settings as they are now. */
  comesBack: boolean
  /** Whether its terminal is running now. */
  open: boolean
}
/** Why the gateway did not get a window to change, or cannot say it did: the change could not be written down; the session is gone or not the person's to read; no such window is open; the window still owes too many answers; or it did not answer in time. */
export const WindowErrorCode = {
  SessionNotFound: "session_not_found",
  WindowUnavailable: "window_unavailable",
  WindowBusy: "window_busy",
  WindowNotAnswering: "window_not_answering",
  AuditUnavailable: "audit_unavailable",
} as const
export type WindowErrorCode = (typeof WindowErrorCode)[keyof typeof WindowErrorCode]
export const PreviewErrorCode = {
  PreviewUnavailable: "preview_unavailable",
  PreviewServiceUnavailable: "preview_service_unavailable",
  PreviewLimit: "preview_limit",
} as const
export type PreviewErrorCode = (typeof PreviewErrorCode)[keyof typeof PreviewErrorCode]
/** Why the gateway refused a terminal method. invalid_request: a size, title, origin or view the method does not take. unavailable: this gateway runs no terminals, its terminal helper did not answer, or it is stopping. terminal_not_found: the caller has no such terminal, or this connection no such view of it; a terminal that ended takes no input. project_not_found and session_not_found: the place the terminal was to open in. terminal_folder_missing: that place's folder is not on this machine. terminal_limit_reached: the caller holds as many terminals, or the terminal as many views, as it may. terminal_start_failed: the program did not start, or the helper did not say in time that it did. terminal_closing: a close of this terminal waits for its answer. terminal_resume_unavailable: the programs that come back could not be read or saved. terminal_resume_rule_limit_reached: too many rules. terminal_resume_rule_invalid: a rule names no program, folder or arguments it could match (details: TerminalResumeRuleDetails). */
export const TerminalErrorCode = {
  InvalidRequest: "invalid_request",
  Unavailable: "unavailable",
  ProjectNotFound: "project_not_found",
  SessionNotFound: "session_not_found",
  TerminalFolderMissing: "terminal_folder_missing",
  TerminalLimitReached: "terminal_limit_reached",
  TerminalStartFailed: "terminal_start_failed",
  TerminalNotFound: "terminal_not_found",
  TerminalClosing: "terminal_closing",
  TerminalResumeUnavailable: "terminal_resume_unavailable",
  TerminalResumeRuleLimitReached: "terminal_resume_rule_limit_reached",
  TerminalResumeRuleInvalid: "terminal_resume_rule_invalid",
} as const
export type TerminalErrorCode = (typeof TerminalErrorCode)[keyof typeof TerminalErrorCode]
/** Attached to a refusal coded terminal_resume_rule_invalid. */
export interface TerminalResumeRuleDetails {
  /** The part of the rule that was refused. */
  field: TerminalResumeRulePart
}
/** A part of a resume rule. */
export const TerminalResumeRulePart = {
  Program: "program",
  Folder: "folder",
  Args: "args",
} as const
export type TerminalResumeRulePart =
  (typeof TerminalResumeRulePart)[keyof typeof TerminalResumeRulePart]
/** The person's terminal resume settings and the programs kept under them. */
export interface TerminalResumeState {
  /** The settings as kept. */
  settings: TerminalsSetResumeSettingsParams
  /** The most recently kept programs, ordered oldest first. */
  saved: TerminalSavedProgram[]
  /** Whether older kept programs were omitted. */
  more: boolean
}
/** Forget one kept terminal program (terminals.deleteSaved): it does not come back. The terminal keeps running. */
export interface TerminalsDeleteSavedParams {
  /** The terminal whose program to forget. */
  terminalId: TerminalId
}
/** One message of pty-runtime's terminal client protocol, version 1 (ready, styles, modes, frame, history, exit, error), for one view (terminals.outputAdded). The server renders: the window paints the rows it is given and runs no terminal emulator. */
export interface TerminalOutput {
  /** The terminal. */
  terminalId: TerminalId
  /** The view, chosen by the window, unique per connection. */
  viewId: TerminalViewId
  /** The protocol message as JSON text. */
  message: string
}
/** Where an issue stands. Handing the lead to a thread from todo or backlog starts the work; only the lead moves working, review and done; closing (done, canceled) ends every assignment. */
export const IssueStatus = {
  Backlog: "backlog",
  Todo: "todo",
  Working: "working",
  Review: "review",
  Done: "done",
  Canceled: "canceled",
} as const
export type IssueStatus = (typeof IssueStatus)[keyof typeof IssueStatus]
/** How soon an issue matters. */
export const IssuePriority = {
  None: "none",
  Urgent: "urgent",
  High: "high",
  Medium: "medium",
  Low: "low",
} as const
export type IssuePriority = (typeof IssuePriority)[keyof typeof IssuePriority]
/** What a comment is for. */
export const IssueIntent = {
  Note: "note",
  Plan: "plan",
  Update: "update",
  Question: "question",
  Review: "review",
  Done: "done",
} as const
export type IssueIntent = (typeof IssueIntent)[keyof typeof IssueIntent]
/** Who did something to an issue. */
export interface IssueActor {
  /** person: someone in the issue's owner, or someone it is shared with to comment. plugin: an installed app acting for the person named in person. session: a session working on it. tracker: the outside tracker the project takes its issues from, named by its source (github). */
  kind: "person" | "plugin" | "session" | "tracker"
  /** The principal id, the app id, the session id, or the tracker's source. */
  id: string
  /** For an app, and only then: the principal id of the person it acted for, the one who set it up. */
  person?: string
}
/** An issue in another tracker, linked to this one. Nessa keeps only the link. */
export interface IssueExternal {
  /** The tracker the outside issue is in. provider: the project's MCP issue provider, whose sync alone makes such a link; a person cannot link to one. */
  source: "github" | "provider"
  /** The tracker's own reference: owner/repository#number for GitHub; for a provider, the item's address, cut to 256 bytes. */
  reference: string
}
/** A thread on the issue now. Whether it is running or waiting is the thread's own fact, read from the session. */
export interface IssueAssignment {
  /** A session working on the issue, by its session id. */
  sessionId: string
  /** When the thread was put on the issue, in Unix milliseconds. */
  startedAtMs: number
}
/** One issue: a durable piece of work in a project, and the threads on it. */
export interface Issue {
  /** An issue's identity, minted when it was opened. */
  issueId: string
  /** Counted per owner from 1, shown as #n. */
  number: number
  /** The project (project) the issue is in: default for no project. */
  projectId: string
  /** What the issue is called. */
  title: string
  /** What should be true when it is done, in Markdown. */
  description: string
  /** Present on a mirror whose tracker text was longer than a description holds: description is its start. The whole text is on the tracker. */
  descriptionCut?: true
  /** With descriptionCut: the tracker text's size in bytes. */
  descriptionSourceBytes?: number
  /** Where it stands. */
  status: IssueStatus
  /** How soon it matters. */
  priority: IssuePriority
  /** Its labels, each once. */
  labels: string[]
  /** The issue this is part of; absent for a top-level issue. */
  parentId?: string
  /** Outside issues linked to it. */
  external: IssueExternal[]
  /** Present on a mirror: the outside issue it stands for, which is also in external. Its tracker keeps it; it is not linked work of its own. */
  mirrorOf?: IssueExternal
  /** Who opened it. */
  createdBy: IssueActor
  /** When it was opened, in Unix milliseconds. */
  createdAtMs: number
  /** When it last changed, in Unix milliseconds. */
  updatedAtMs: number
  /** Moves on by one with every accepted change. A write names the version it read. */
  revision: number
  /** The number of the issue's last reader-visible change: every field, status, assignment, comment and timeline entry moves it. Numbers come from one counter per owner, in the order writes land, so a reader that holds an issue at changeSeq n has every change up to n. */
  changeSeq: number
  /** The thread that leads it; absent when nobody does. */
  lead?: IssueAssignment
  /** Threads helping, in the order they joined; at most 16. */
  helpers: IssueAssignment[]
  /** How many issues are directly under this one. */
  childCount: number
  /** How many of the issues directly under this one are done. Canceled ones are not counted. */
  doneChildren: number
  /** How many timeline entries the issue has. */
  entryCount: number
  /** When its newest timeline entry was written, in Unix milliseconds. */
  lastEntryAtMs: number
}
/** A change to the issue, as its timeline records it. Fields a type has no use for are absent. Replayed from opened, each event's to gives the fields as stored, and each from is the value before. */
export interface IssueEvent {
  /** What happened. */
  change:
    | "opened"
    | "statusChanged"
    | "priorityChanged"
    | "titleChanged"
    | "descriptionChanged"
    | "labelsChanged"
    | "parentChanged"
    | "handedTo"
    | "leadRemoved"
    | "helperAdded"
    | "helperRemoved"
    | "linked"
    | "unlinked"
    | "subIssueOpened"
  /** The value before: a status, a priority, a title, the description (empty when there was none), or a parent issue id; for handedTo the thread that led before. In a page a long description is cut to its first 512 bytes with fromCut and fromBytes; issues.getText has it whole. */
  from?: string
  /** The value after, as from. */
  to?: string
  /** With fromCut: the whole value's size in bytes. */
  fromBytes?: number
  /** With toCut: the whole value's size in bytes. */
  toBytes?: number
  /** from is the start of a longer value. */
  fromCut?: true
  /** to is the start of a longer value. */
  toCut?: true
  /** For labelsChanged: the labels before. */
  fromLabels?: string[]
  /** For labelsChanged: the labels after. */
  toLabels?: string[]
  /** A session working on the issue, by its session id. */
  sessionId?: string
  /** For linked and unlinked: the tracker. */
  source?: "github" | "provider"
  /** For linked and unlinked: the tracker's reference. */
  reference?: string
  /** For subIssueOpened: the issue opened under this one. */
  childId?: string
  /** For subIssueOpened: its number. */
  childNumber?: number
  /** For opened: what the issue opened with. */
  opened?: IssueOpenedValues
}
/** A question the thread asked the owner on this issue. */
export interface IssueDecision {
  /** A session working on the issue, by its session id. */
  sessionId: string
  /** The decision in that session (sessions.listDecisions), which owns the question and its answer. */
  decisionId: string
}
/** One timeline entry, appended and never edited. */
export interface IssueEntry {
  /** The entry's identity. */
  entryId: string
  /** When it was written, in Unix milliseconds. */
  atMs: number
  /** Who wrote it. */
  author: IssueActor
  /** A comment, or a change to the issue. */
  kind: "comment" | "event"
  /** For a comment: what it says, in Markdown. In a page a body that does not fit is cut to its first 512 bytes with bodyCut and bodyBytes; issues.getText has it whole. */
  body?: string
  /** With bodyCut: the whole body's size in bytes. */
  bodyBytes?: number
  /** body is the start of a longer comment. */
  bodyCut?: true
  /** For a comment: what it is for. */
  intent?: IssueIntent
  /** For a question a thread asked: the decision that holds it. */
  decision?: IssueDecision
  /** For an event: what changed. */
  event?: IssueEvent
}
/** Why the gateway refused an issue method. invalid_request: a value an issue cannot hold. issue_not_found: no such issue for this caller (or none this thread is on). revision_moved: the issue moved on since the version named; read it again. issue_closed: a closed issue takes no work until reopened. issue_status_move: that move does not exist from where the issue stands. already_linked / not_linked: the thread already holds, or does not hold, that place. issue_unchanged: the write would change nothing. issue_own_parent: an issue cannot be its own parent. issue_link_limit_reached: at most 16 outside issues. session_not_found: no session by that id that this caller can see. project_issues_external: the project takes its issues from an outside tracker, where they are opened. project_issues_not_external: the project takes its issues from Nessa, so there is nothing to read. issue_source_not_connected: no sign-in to that tracker. issue_source_not_found: the tracker has no such project for this sign-in. issue_source_unauthorized: the tracker refused the sign-in. issue_source_unreachable: the tracker did not answer. not_allowed: policy refused this thread's write, or the caller may not use this project. unavailable: the issue store could not answer; nothing was written. issue_parent_cycle: the issue would end up under itself. issue_parent_too_deep: the issue, with everything under it, would sit deeper than 8 levels. issue_parent_other_project: a parent is in the same project. issue_helper_limit_reached: at most 16 helpers. issue_mirror_field: a mirror's title and description are its tracker's. revision_moved: the ifSourceRevision named is no longer the project's; read the source again. issue_source_pending: the project is still being made with this source; nothing syncs it yet. issue_source_rate_limited: GitHub's rate limit holds reads back and nothing is held; try again in a minute. session_not_started: a new lead thread could not be started (an agent this gateway does not run, or a refused creation); nothing changed. issue_slot_closed: the slot page instance named is not open on this connection (ended, its source moved, its grant ended), or the issue has no page in that slot now; read the slot again. issue_slot_limit_reached: this connection already holds 16 open slot pages; end one with issues.closeSlot. request_reused: the requestId already asked for something else; nothing was made. */
export const IssueErrorCode = {
  InvalidRequest: "invalid_request",
  IssueNotFound: "issue_not_found",
  RevisionMoved: "revision_moved",
  IssueClosed: "issue_closed",
  IssueStatusMove: "issue_status_move",
  AlreadyLinked: "already_linked",
  NotLinked: "not_linked",
  IssueUnchanged: "issue_unchanged",
  IssueOwnParent: "issue_own_parent",
  IssueLinkLimitReached: "issue_link_limit_reached",
  SessionNotFound: "session_not_found",
  ProjectIssuesExternal: "project_issues_external",
  ProjectIssuesNotExternal: "project_issues_not_external",
  IssueSourceNotConnected: "issue_source_not_connected",
  IssueSourceNotFound: "issue_source_not_found",
  IssueSourceUnauthorized: "issue_source_unauthorized",
  IssueSourceUnreachable: "issue_source_unreachable",
  NotAllowed: "not_allowed",
  Unavailable: "unavailable",
  IssueParentCycle: "issue_parent_cycle",
  IssueParentTooDeep: "issue_parent_too_deep",
  IssueParentOtherProject: "issue_parent_other_project",
  IssueHelperLimitReached: "issue_helper_limit_reached",
  IssueMirrorField: "issue_mirror_field",
  IssueSourcePending: "issue_source_pending",
  IssueSourceRateLimited: "issue_source_rate_limited",
  SessionNotStarted: "session_not_started",
  IssueSlotClosed: "issue_slot_closed",
  IssueSlotLimitReached: "issue_slot_limit_reached",
  RequestReused: "request_reused",
} as const
export type IssueErrorCode = (typeof IssueErrorCode)[keyof typeof IssueErrorCode]
/** Open an issue (issues.create). The same requestId with the same params, from the same person or app, is answered with the issue it opened before, however long after, and starts no second lead; other params under it are refused request_reused. */
export interface IssuesCreateParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The project (project) the issue is in: default for no project. */
  projectId: string
  /** What the issue is called. Trimmed; may not be empty. */
  title: string
  /** What should be true when it is done, in Markdown. */
  description?: string
  /** How soon it matters; none when absent. */
  priority?: IssuePriority
  /** Its labels. */
  labels?: string[]
  /** The issue this is part of. */
  parentIssueId?: string
  /** Outside issues to link. */
  external?: IssueExternal[]
  /** Hand the lead to this existing session as the issue opens; it is sent the issue and the issue starts in working. Not with startLead. */
  leadSessionId?: string
  /** Start a new lead thread for the issue as it opens. Not with leadSessionId. */
  startLead?: IssueStartLead
}
/** The issue opened. */
export interface IssuesCreateResult {
  /** The issue as it now stands. */
  issue: Issue
}
/** Which of the caller's issues to list (issues.list), most recently changed first, a page at a time. */
export interface IssuesListParams {
  /** With ifSourceRevision only, request a fresh projection of linked review metadata for one board issue ID. Absent and inaccessible links are indistinguishable. */
  providerReviewsFor?: string
  /** With ifSourceRevision only and never with providerReviewsFor, request the description and comments of one board issue ID at its committed version. */
  providerDiscussionFor?: string
  /** Opt into the configured provider on the personal project at exactly this source version. Sync takes one page. List returns a separate current read-only projection on the unfiltered first page. */
  ifSourceRevision?: number
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** Only this project's issues. */
  projectId?: string
  /** Only issues in this status. */
  status?: IssueStatus
  /** Also list done and canceled issues. Implied by status. */
  includeClosed?: boolean
  /** Continue below this cursor: the before of the page before. One from another incarnation starts again from the newest. */
  after?: IssueCursor
}
export const ProviderReviewLifecycle = {
  Draft: "draft",
  Open: "open",
  Closed: "closed",
  Merged: "merged",
  Unavailable: "unavailable",
} as const
export type ProviderReviewLifecycle =
  (typeof ProviderReviewLifecycle)[keyof typeof ProviderReviewLifecycle]
export const ProviderReviewSide = { Before: "before", After: "after" } as const
export type ProviderReviewSide =
  (typeof ProviderReviewSide)[keyof typeof ProviderReviewSide]
export type ProviderReviewLine = number
/** The complete discussion of one issue version. Never partial. */
export interface ProviderIssueDiscussion {
  /** Issue description as Markdown. */
  body: string
  /** Every current comment in provider order, oldest first. */
  comments: ProviderIssueComment[]
}
export interface ProviderIssueComment {
  /** Provider display key of the author. */
  author: string
  /** Comment as Markdown. */
  body: string
}
export interface ProviderReviewDiscussion {
  side: ProviderReviewSide
  line: ProviderReviewLine
  resolved: boolean
  comments: string[]
}
export interface ProviderReviewFile {
  /** One-based source number within this review snapshot. */
  originNumber: number
  /** True for a snapshot, false for a repository. */
  uploaded: boolean
  path: string
  /** Literal provider patch. Absent for checkout-only files. */
  patch?: string
  discussions: ProviderReviewDiscussion[]
}
export interface ProviderReviewRevision {
  files: ProviderReviewFile[]
}
export interface ProviderReviewSummary {
  title: string
  lifecycle: ProviderReviewLifecycle
  revisionCount: number
  /** Host identity for this linked review at this board checkpoint. Compare only within the original issue, project and source version. */
  snapshotId?: string
  /** Provider order within this authorized snapshot. File and discussion positions have no meaning outside their parent. */
  revisions?: ProviderReviewRevision[]
}
/** Read-only provider projection with a host identity. No local issue mutation or issues.get is defined for this identity. */
export interface ProviderBoardCard {
  /** Opaque version precondition. Grants no permission. */
  closeToken?: string
  /** Linked reviews returned only when providerReviewsFor selects this issue and access is current. */
  reviews?: ProviderReviewSummary[]
  /** Returned only when providerDiscussionFor selects this issue and access is current. */
  discussion?: ProviderIssueDiscussion
  /** Host-assigned issue ID that follows the same provider item across address changes. */
  issueId: string
  /** Current title supplied by the provider. */
  title: string
  /** Board state mapped from the provider workflow. */
  status: IssueStatus
  /** Provider-specific workflow state preserved alongside the board state. */
  native: string
  /** Labels on this issue in the provider workflow. */
  labels: string[]
}
/** All currently staged issue descriptors, hydrated and checked at delivery. Independent of the local issue feed. */
export interface ProviderBoard {
  /** Project source version used for this read. Discard the board when the source changes. */
  sourceRevision: number
  /** The last sync reported another page. Request another sync. */
  more: boolean
  /** Issues from the committed pages that the gateway verified for this read. */
  issues: ProviderBoardCard[]
}
/** A page of the caller's issues. */
export interface IssuesListResult {
  providerBoard?: ProviderBoard
  /** Up to 256 issues that fit one answer, most recently changed first. */
  items: IssueCard[]
  /** The oldest change on this page: pass it as before for the next. Absent when the page is empty. */
  next?: IssueCursor
  /** The store's newest change number, read with the page: where a feed of later changes starts. */
  head: IssueCursor
  /** Issues with older changes exist below before. */
  more: boolean
  /** The before sent was from another incarnation, or past the head: this is the newest page. Drop what earlier pages gave. */
  restarted?: true
}
/** Read one issue and a page of its timeline (issues.get). */
export interface IssuesGetParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** Read the entries older than this one: the oldest entry of the page before. */
  before?: string
}
/** One issue and its timeline. */
export interface IssuesGetResult {
  /** The issue as it now stands. */
  issue: Issue
  /** The newest entries older than `before` (the newest of all without it) that fit one answer, oldest first. An entry that does not fit whole comes with its texts cut to their first 512 bytes, so a page always holds one. */
  entries: IssueEntry[]
  /** Older entries exist: read them with `before` set to the first entry here. */
  moreEntries: boolean
}
/** Edit an issue's fields (issues.update). Fields left out stay as they are. */
export interface IssuesUpdateParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** The issue's version this write is based on, as last read. Refused revision_moved when the issue has moved on since. */
  ifRevision: number
  /** A new title. */
  title?: string
  /** A new description. */
  description?: string
  /** A new priority. */
  priority?: IssuePriority
  /** The labels, replacing the old ones. */
  labels?: string[]
  /** The new parent issue, or null for none. */
  parentIssueId?: string | null
}
/** The issue as edited. */
export interface IssuesUpdateResult {
  /** The issue as it now stands. */
  issue: Issue
}
/** Move an issue's status as its owner (issues.setStatus). */
export interface IssuesSetStatusParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** The issue's version this write is based on, as last read. Refused revision_moved when the issue has moved on since. */
  ifRevision: number
  /** close: to done. cancel: to canceled. reopen: a closed issue back to todo. park: todo to backlog. unpark: backlog to todo. Closing ends every assignment. */
  action: "close" | "cancel" | "reopen" | "park" | "unpark"
}
/** The issue as moved. */
export interface IssuesSetStatusResult {
  /** The issue as it now stands. */
  issue: Issue
}
/** Hand an issue's lead to a thread, or take it back (issues.setLead). */
export interface IssuesSetLeadParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** The issue's version this write is based on, as last read. Refused revision_moved when the issue has moved on since. */
  ifRevision: number
  /** The existing session to lead the issue (it is sent the issue), or null to take the lead back (work in progress then waits in todo). Exactly one of sessionId and startLead. */
  sessionId?: string | null
  /** Start a new thread to lead the issue. Exactly one of sessionId and startLead. */
  startLead?: IssueStartLead
}
/** The issue as handed. */
export interface IssuesSetLeadResult {
  /** The issue as it now stands. */
  issue: Issue
}
/** Add or remove a helper thread (issues.setHelper). */
export interface IssuesSetHelperParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** The issue's version this write is based on, as last read. Refused revision_moved when the issue has moved on since. */
  ifRevision: number
  /** A session working on the issue, by its session id. */
  sessionId: string
  /** true adds the thread as a helper; false removes it. */
  helping: boolean
}
/** The issue as changed. */
export interface IssuesSetHelperResult {
  /** The issue as it now stands. */
  issue: Issue
}
/** A named place a provider fills with its own page. issue.details: the extras under an opened issue. */
export const IssueSlotName = { IssueDetails: "issue.details" } as const
export type IssueSlotName = (typeof IssueSlotName)[keyof typeof IssueSlotName]
/** Read an opened provider issue's slot page (issues.openSlot): the ui:// page its provider lists for the slot, and the one input it may see. Only the board's owner reads it, under the issue policy as issues.get: a slot page writes to the provider as its owner, so a share does not reach it. */
export interface IssuesOpenSlotParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** Which slot. */
  slot: IssueSlotName
}
/** An issue's slot page, inline or as a transfer. With neither, the provider offers no page for the slot (or the issue is no provider's), and the plain issue is shown. */
export interface IssuesOpenSlotResult {
  /** The issue's version this answer was read at, as its card names it. A window paints it only while it was told of no newer one. */
  issueRevision: number
  /** The project's source version this answer was read under. A window that was told of another drops the answer. */
  sourceRevision: number
  /** This page's instance, opened on this connection by this read, with the page or its transfer: name it in issues.callSlot, and end it with issues.closeSlot once the page is no longer shown. It also ends with the connection, and when a call finds the project's source moved, the provider's grant ended or the board out of reach. A connection holds at most 16 open; issues.openSlot past them is refused issue_slot_limit_reached. */
  pageId?: string
  /** The page, when it fits one frame. */
  page?: IssueSlotPage
  /** The page's JSON (an IssueSlotPage), held for this connection when it is too large for one frame: read it with plugins.readTransfer. */
  transfer?: PluginTransfer
}
/** A provider's slot page and its input. */
export interface IssueSlotPage {
  /** The ui:// resource the provider listed for the slot. */
  uri: string
  /** The page's HTML (text/html;profile=mcp-app). The host renders it in the sandboxed MCP Apps host with no network access, whatever CSP the provider declared. */
  html: string
  /** The one input the page sees, as one JSON object: the provider contract's slotInput for this issue (scope, handle, version, shared fields, native), checked by the gateway against its own copy of that contract. */
  inputJson: string
  /** Whether the page asked for a border, when it said. */
  prefersBorder?: boolean
}
/** A slot page's call (issues.callSlot): only a comment or a reaction, on its own issue, from a page instance still open on this connection. The gateway names the issue's scope, handle and version and mints the intent; the page names none of them. Only the board's owner may, under the issue policy asked again now; a share does not reach it. */
export interface IssuesCallSlotParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The page instance asking, as issues.openSlot named it. The gateway calls the provider about that page's issue only while the instance is open on this connection; otherwise issue_slot_closed. */
  page: string
  /** What the page asks. */
  call: IssueSlotCall
}
/** End a slot page instance on this connection (issues.closeSlot): the window no longer shows it, and no call names it any more. */
export interface IssuesCloseSlotParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The page instance to end, as issues.openSlot named it. Ending one already ended, or never opened here, changes nothing. */
  page: string
}
/** A slot page's call: provider_comment or provider_react with only what the page may name. */
export interface IssueSlotCall {
  /** provider_comment: post a comment, with body and nothing else. provider_react: set a reaction on or off, with target, reaction and on and nothing else. Anything else is refused invalid_request. */
  tool: "provider_comment" | "provider_react"
  /** For provider_comment: what the comment says. */
  body?: string
  /** For provider_react: the issue, or one of its comments. */
  target?: IssueSlotReactionTarget
  /** For provider_react: the reaction's name. */
  reaction?: string
  /** For provider_react: set it on, or off. */
  on?: boolean
}
/** What a reaction is on. */
export interface IssueSlotReactionTarget {
  /** issue: the issue itself. comment: one of its comments. */
  kind: "issue" | "comment"
  /** For comment: the provider's key for it. */
  comment?: string
}
/** What came of a slot page's call. */
export interface IssuesCallSlotResult {
  /** applied: the provider took it. pending: a reaction waits behind another write to the same target and is sent after it. unknown: the reply was lost; a comment is never sent again, so look for it before writing it again. */
  outcome: "applied" | "pending" | "unknown"
  /** For an applied comment: the provider's key for it. */
  comment?: string
}
/** Comment on an issue as its owner (issues.addComment). A comment does not move the version. The same requestId with the same params, from the same person or app, is answered with the comment it wrote before; other params under it are refused request_reused. */
export interface IssuesAddCommentParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** What the comment says, in Markdown. */
  body: string
  /** What it is for; note when absent. */
  intent?: IssueIntent
}
/** The comment written: the same shape as IssueEntryAck. */
export interface IssuesAddCommentResult {
  /** The entry written. */
  entryId: string
  /** The issue it is on. */
  issueId: string
  /** When it was written, in Unix milliseconds. */
  atMs: number
}
/** Link or unlink an outside issue (issues.setExternalLink). */
export interface IssuesSetExternalLinkParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** The issue's version this write is based on, as last read. Refused revision_moved when the issue has moved on since. */
  ifRevision: number
  /** The outside issue. */
  external: IssueExternal
  /** true links it; false unlinks it. */
  linked: boolean
}
/** The issue as linked. */
export interface IssuesSetExternalLinkResult {
  /** The issue as it now stands. */
  issue: Issue
}
/** Where a project takes its issues from. */
export interface IssueSource {
  /** nessa: the project keeps its own issues. github: it takes them from a GitHub repository, read only. provider: a configured read-only registration without automatic sync. */
  kind: "nessa" | "github" | "provider"
  /** Required only for provider selection. Names the configured registration on this personal project. */
  providerId?: string
  /** For github: owner/repository. */
  repository?: string
}
/** Where a project takes its issues from, as stored. */
export interface IssueSourceView {
  /** nessa: the project keeps its own issues. github: it takes them from a GitHub repository, read only. provider: a configured read-only registration without automatic sync. */
  kind: "nessa" | "github" | "provider"
  /** For github: owner/repository as GitHub last named it. A rename shows here; the source follows the repository's id. */
  repository?: string
  /** For github: GitHub's numeric repository id. */
  repositoryId?: number
  /** pending: stored with a project that is still being made; nothing syncs it yet. armed: in force. */
  state: "pending" | "armed"
}
/** How a project's syncs with its source stand. */
export interface IssueSyncStatus {
  /** off: the project keeps its own issues, its source is pending or provider sync requires an explicit request. idle: no sync is running. syncing: one is. */
  state: "off" | "idle" | "syncing"
  /** Moves on with every change of source, back to an earlier one too; 0 when the project never had one. Name it in issue.setSource to refuse a change decided on an older one. */
  sourceRevision: number
  /** When a sync of this source version last finished reading everything, in Unix milliseconds. A failed sync leaves it as it was. */
  lastSyncedAtMs?: number
  /** How the last sync of this source version ended. complete: read everything. paging: a sync is still reading a large repository through the built-in GitHub provider. too_many_changes: more changed than one read lists, as after a bulk import; it starts over next time. not_connected: no GitHub sign-in. unauthorized / not_found: GitHub refused this sign-in, or has no such repository for it. unreachable / rate_limited: GitHub did not answer, or asked to wait; it is tried again. */
  lastOutcome?:
    | "complete"
    | "paging"
    | "not_connected"
    | "unauthorized"
    | "not_found"
    | "unreachable"
    | "rate_limited"
    | "too_many_changes"
  /** When the last sync of this source version ended, in Unix milliseconds. */
  lastAttemptAtMs?: number
}
/** Where a project takes its issues from (issues.getSource). */
export interface IssuesGetSourceParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The project (project): default for no project. */
  projectId: string
}
/** Choose where a project takes its issues from (issues.setSource). */
export interface IssuesSetSourceParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The project (project): default for no project. */
  projectId: string
  /** The new source. A repository is resolved to GitHub's numeric id first. A new setting starts unread; issues already in the project stay, and mirrors of an earlier repository are no longer followed. */
  source: IssueSource
  /** Use the current version from issues.getSource, or 0 if the project has never had a source. Required when either the current or requested source is a provider. To switch between GitHub and a provider, select Nessa first and use the returned version for the next change. Other changes may omit the version. A stale version is refused with revision_moved. */
  ifSourceRevision?: number
}
/** A project's issue source and its syncs. */
export interface IssueSourceResult {
  /** Public identifier of the configured provider offered for this personal project by issues.getSource. It grants no access. */
  availableProvider?: string
  /** The project (project): default for no project. */
  projectId: string
  /** Where the project takes its issues from. */
  source: IssueSourceView
  /** How the project's syncs stand: the runner, the source version and how the last read ended. */
  sync: IssueSyncStatus
}
/** Ask for a sync of a project's GitHub source now (issues.syncSource). It answers at once; whoever follows the project's issues is told when it ends. With ifSourceRevision, poll one shareable provider page and return its committed outcome. */
export interface IssuesSyncSourceParams {
  /** Opt into the configured provider on the personal project at exactly this source version. Sync takes one page. List returns a separate current read-only projection on the unfiltered first page. */
  ifSourceRevision?: number
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The project (project): default for no project. */
  projectId: string
}
/** A sync was asked for. */
export interface IssuesSyncSourceResult {
  /** How the project's syncs stand as the sync is asked for. */
  status: IssueSyncStatus
}
/** A place in an owner's issue changes. A cursor from another incarnation, or past the store's newest number, is answered as a restart, never refused. */
export interface IssueCursor {
  /** The issue store's incarnation. A new store, a restore, or a migration that starts the numbers again mints a new one. */
  incarnation: string
  /** A change number in that incarnation. */
  changeSeq: number
}
/** One issue as a list or the change feed shows it: everything but its description. issues.get has the description and the timeline. */
export interface IssueCard {
  /** An issue's identity, minted when it was opened. */
  issueId: string
  /** Counted per owner from 1, shown as #n. */
  number: number
  /** The project (project) the issue is in: default for no project. */
  projectId: string
  /** What the issue is called. */
  title: string
  /** The description's size in bytes; issues.get has the text. */
  descriptionBytes: number
  /** Where it stands. */
  status: IssueStatus
  /** How soon it matters. */
  priority: IssuePriority
  /** Its labels, each once. */
  labels: string[]
  /** The issue this is part of; absent for a top-level issue. */
  parentId?: string
  /** Outside issues linked to it. */
  external: IssueExternal[]
  /** Present on a mirror: the outside issue it stands for, which is also in external. Its tracker keeps it; it is not linked work of its own. */
  mirrorOf?: IssueExternal
  /** Who opened it. */
  createdBy: IssueActor
  /** When it was opened, in Unix milliseconds. */
  createdAtMs: number
  /** When it last changed, in Unix milliseconds. */
  updatedAtMs: number
  /** Moves on by one with every accepted change. A write names the version it read. */
  revision: number
  /** The number of the issue's last reader-visible change: every field, status, assignment, comment and timeline entry moves it. Numbers come from one counter per owner, in the order writes land, so a reader that holds an issue at changeSeq n has every change up to n. */
  changeSeq: number
  /** The thread that leads it; absent when nobody does. */
  lead?: IssueAssignment
  /** Threads helping, in the order they joined; at most 16. */
  helpers: IssueAssignment[]
  /** How many issues are directly under this one. */
  childCount: number
  /** How many of the issues directly under this one are done. Canceled ones are not counted. */
  doneChildren: number
  /** How many threads help: helpers holds all of them. */
  helperCount: number
  /** How many timeline entries the issue has. */
  entryCount: number
  /** When its newest timeline entry was written, in Unix milliseconds. */
  lastEntryAtMs: number
}
/** The values an issue opened with, so its timeline replays from the start. */
export interface IssueOpenedValues {
  /** What the issue is called. */
  title: string
  /** The description it opened with; in a page cut to its first 512 bytes with descriptionCut. */
  description: string
  /** The whole description's size in bytes. */
  descriptionBytes: number
  /** description is the start of a longer text; issues.getText has it whole. */
  descriptionCut?: true
  /** working when it opened with a lead, else todo. */
  status: IssueStatus
  priority: IssuePriority
  /** Its labels, each once. */
  labels: string[]
  /** The issue it opened under. */
  parentId?: string
  /** Outside issues linked to it. */
  external: IssueExternal[]
  /** The thread it opened led by. */
  leadSessionId?: string
}
/** A timeline entry written. issues.get has it as stored. */
export interface IssueEntryAck {
  /** The entry written. */
  entryId: string
  /** The issue it is on. */
  issueId: string
  /** When it was written, in Unix milliseconds. */
  atMs: number
}
/** One whole text of an issue that a page cut (issues.getText). */
export interface IssuesGetTextParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** One of the issue's entries; without it, the issue's description. */
  entryId?: string
  /** Which text: description (the default without entryId), body (a comment's, the default with entryId), from or to (a description edit's, or an opened entry's description as to). */
  field?: "description" | "body" | "from" | "to"
}
/** One whole text. */
export interface IssuesGetTextResult {
  /** The whole text. */
  text: string
  /** Its size in bytes. */
  bytes: number
}
/** Follow the issues of one project, or of every project. A fresh start has each issue as it stands; then each issue that changed. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface IssuesFollowParams {
  followId: FollowId
  /** The place of the last change taken. Without it, or when it no longer counts, the follow begins with a fresh start. */
  after?: FollowPlace
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only a project shared with them, named with projectId. */
  owner?: WorkOwner
  /** The project (project): default for no project. Without it, every project the person may read is followed, with their open counts. */
  projectId?: string
  /** A fresh start also has the done and canceled issues changed at or after this time, in Unix milliseconds. Without it, only open ones. An issue that changes later is told whatever its status. */
  closedSince?: number
}
/** One thing a follow of issues tells. Exactly one field is there. An issue comes with its place. The others are facts: each is told whole, and replaces the last one of its kind. */
export interface IssuesFollowed {
  /** One issue as it stands now, lowest changeSeq first. */
  issue?: IssueCard
  /** Where the followed project takes its issues from, and how its syncs stand. Told only to its owner. */
  source?: IssueSourceState
  /** There instead of source when it can't be read now. What was told of it before no longer counts, and the gateway looks again within a minute. */
  sourceUnreadable?: true
  /** The open count of every project, when every project is followed. */
  counts?: IssueCounts
  /** Which issues had their linked GitHub work read again. Told only to the project's owner. */
  github?: IssueGithubReads
}
/** Where a project takes its issues from, as it stands now. */
export interface IssueSourceState {
  /** Public identifier of the configured provider offered for this personal project, as issues.getSource answers it. It grants no access. */
  availableProvider?: string
  /** The project (project): default for no project. */
  projectId: string
  /** The project's issue source as it stands now. */
  source: IssueSourceView
  /** How the project's syncs stand now. */
  sync: IssueSyncStatus
  /** Which reading of the provider's board stands now. It differs after each complete reading, so a caller that shows the board reads it again. Absent for a source without one. */
  boardRevision?: number
}
/** A sheet that shows one of these with another mark asks issues.getGithub again with cached. Nothing reads GitHub because of it. */
export interface IssueGithubReads {
  /** Every issue of this project whose held GitHub read changed, newest first. */
  reads: IssueGithubMark[]
}
/** One issue whose linked GitHub work was read again and changed. */
export interface IssueGithubMark {
  /** The issue. */
  issueId: string
  /** Another number each time the read changed. It says nothing across gateway restarts. */
  mark: number
}
/** Where the next issues.listChildren continues: above this number. */
export interface IssueChildrenCursor {
  /** The highest issue number the page before held. */
  number: number
}
/** Read the issues directly under one issue, closed ones included, by number (issues.listChildren). It takes the whole project: someone an issue alone is shared with is refused. */
export interface IssuesListChildrenParams {
  /** The issue: its identity, or its number as digits (12 for #12). */
  parentIssueId: string
  /** Whose issue. Omitted is the caller; a guest from another gateway must name it. */
  owner?: WorkOwner
  /** The cursor of the page before; without it, the first page. */
  after?: IssueChildrenCursor
}
/** One page of the issues under an issue. */
export interface IssuesListChildrenResult {
  /** Up to 256 issues that fit one answer, by number. */
  items: IssueCard[]
  /** No issue above cursor is left. */
  complete: boolean
  /** Pass it to read the next page. Absent when complete. */
  next?: IssueChildrenCursor
}
/** One project the person may read that has issues. */
export interface IssueProjectCount {
  /** The project (project): default for no project. */
  projectId: string
  /** Its issues not done or canceled. */
  open: number
}
/** The open count of every project the person may read, as a whole list that replaces the last one. */
export interface IssueCounts {
  /** Every project the person may read that has issues, by projectId (an owner has at most x-channelRules.maxChannels projects). A project not named is not shown. */
  projects: IssueProjectCount[]
}
/** cached: the gateway's read while it is fresh (30 seconds while a check runs, else 5 minutes), read again past that. now: read again unless the held read is under 10 seconds old. */
export const IssueGithubRefresh = { Cached: "cached", Now: "now" } as const
export type IssueGithubRefresh =
  (typeof IssueGithubRefresh)[keyof typeof IssueGithubRefresh]
/** Read an issue's linked GitHub work: its pull requests, their checks and reviews, and its linked GitHub issues (issues.getGithub). Only the person who holds the gateway's GitHub sign-in may; agents may not. The gateway keeps what it read in memory only. */
export interface IssuesGetGithubParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** How old a held read may be. */
  refresh: IssueGithubRefresh
}
/** One check run on a pull request's head commit. */
export interface IssueGithubCheck {
  /** The check's name. */
  name: string
  /** Where the check stands. */
  state: "passed" | "failed" | "running" | "queued" | "skipped"
  /** How long a finished check took. */
  seconds?: number
}
/** A pull request linked to the issue, or one that cross-references a linked GitHub issue. */
export interface IssueGithubPull {
  /** owner/repository#number on GitHub. */
  reference: string
  /** The pull request's title. */
  title: string
  /** Where the pull request stands. */
  state: "open" | "draft" | "merged" | "closed"
  /** Merged; else failed when any check failed; else passed when every check passed or was skipped; else running. noChecks when it has none. */
  roll: "merged" | "failed" | "passed" | "running" | "noChecks"
  /** Its commits. */
  commits: number
  /** The branch it merges into. */
  base: string
  /** Who merged it. */
  mergedBy?: string
  /** Whether it conflicts with its base. Missing while GitHub has not worked it out. */
  conflicts?: boolean
  /** Who reviewed it, first review first. */
  reviewers: string[]
  /** Changes requested when any reviewer's latest review asks for them; else approved when any approved; else commented; else none. Unknown when the pull has more reviews than are read, so no decision is claimed. */
  review: "none" | "commented" | "approved" | "changesRequested" | "unknown"
  /** Its head commit's check runs, at most 50. */
  checks: IssueGithubCheck[]
  /** It has more checks than shown. */
  checksTruncated: boolean
  /** Not merged, and a check on its head commit is still running or queued, or it has more check runs than are read. Worked out from every run read, not only the ones shown. */
  checking: boolean
}
/** A GitHub issue linked to the issue. */
export interface IssueGithubIssue {
  /** owner/repository#number on GitHub. */
  reference: string
  /** The GitHub issue's title. */
  title: string
  /** It is closed on GitHub. */
  closed: boolean
}
/** What GitHub says about an issue's links, as the gateway last read it. */
export interface IssuesGetGithubResult {
  /** The issue read. */
  issueId: string
  /** When the gateway read GitHub for this, in Unix milliseconds. */
  readAtMs: number
  /** The read is inside its freshness window. False when GitHub could not be read again and this is the read held from before. */
  fresh: boolean
  /** GitHub's rate limit holds reads back until then, in Unix milliseconds. */
  retryAtMs?: number
  /** At most 10, open ones first. */
  pullRequests: IssueGithubPull[]
  /** The linked GitHub issues. */
  issues: IssueGithubIssue[]
  /** More pull requests are linked than shown. */
  truncated: boolean
}
/** Start a new thread in the issue's project, named after the issue, and hand it the lead. The thread is sent the issue as its first message and starts work. */
export interface IssueStartLead {
  /** Coding agent the new thread runs on. Omitted takes the gateway's configured default. */
  agent?: string
  /** Initial catalog model identifier for the new thread. Omitted takes the agent's default. */
  model?: string
}
/** Open an HTTP preview for a service in the active session process group. */
export interface PreviewsOpenParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  port: number
}
/** An answer that carries nothing: the call was done. The terminal view and input methods answer with it. */
export interface EmptyResult {}
/** One thing a folder grant allows inside its one folder, through Nessa's directory tools only. read: list folders and read files. write: create or replace files, and only once this computer's owner allows each write. Running commands is never granted: no capability lets a remote turn run a program here. */
export const DirectoryCapability = { Read: "read", Write: "write" } as const
export type DirectoryCapability =
  (typeof DirectoryCapability)[keyof typeof DirectoryCapability]
/** Grant (folderGrants.set) one paired device or peer gateway one folder on this computer, replacing the folder and capabilities it held. Only this computer's owner shares; a paired connection is refused not_allowed. While a party holds or held a folder grant, every turn it starts here can use only Nessa's directory tools, inside that folder, and every call is decided by Cedar and recorded. A path that is not an existing folder is refused path_not_found or not_a_folder; a credential with no paired receiver is refused device_not_paired. */
export interface FolderGrantsSetParams {
  /** Stable action identifier retained for retries of one logical command. Reused with other values it is refused request_reused. */
  requestId: string
  /** The paired device or peer gateway's credential, as credentials.list names it. */
  credentialId: string
  /** The folder, as an absolute path on this computer. It is shared by its canonical path. */
  path: string
  /** What the grant allows, in any order. */
  capabilities: DirectoryCapability[]
}
/** Result of folderGrants.set. */
export interface FolderGrantsSetResult {
  /** The revision of the folder grant change. */
  revision: number
}
/** Revoke (folderGrants.revoke) the folder a paired device or peer gateway holds. It stays revoked, not ungranted: its later turns here still use only the directory tools, and each is refused. */
export interface FolderGrantsRevokeParams {
  /** Stable action identifier retained for retries of one logical command. Reused with other values it is refused request_reused. */
  requestId: string
  /** The paired device or peer gateway's credential, as credentials.list names it. */
  credentialId: string
}
/** Result of folderGrants.revoke. revision is absent when the party held no live folder grant, and nothing changed. */
export interface FolderGrantsRevokeResult {
  /** The revision of the folder grant change. */
  revision?: number
}
/** One party's folder grant: live with its folder and capabilities, or revoked without them. */
export interface DirectoryGrant {
  /** The paired receiver the grant is for. */
  receiverId: string
  /** The revision of the folder grant change. */
  revision: number
  /** The folder's canonical path. Absent once revoked. */
  path?: string
  /** What it allows. Empty once revoked. */
  capabilities: DirectoryCapability[]
}
/** Request one page of live and revoked folder grants. */
export interface FolderGrantsListParams {
  /** The previous page's next cursor. Omit for the first page. */
  after?: string
}
/** One page of parties that hold or held a folder grant on this computer. */
export interface FolderGrantsListResult {
  /** The grants, live and revoked. */
  items: DirectoryGrant[]
  /** Send as after to read the next page. Absent at the end. */
  next?: string
}
/** A gateway on another machine this gateway keeps, added with `nessa host add <ssh-name>`. Its credential stays in this gateway's vault; only remoteGateways.getCredential reads it. */
export interface RemoteGateway {
  /** This laptop's id for the registration. */
  remoteGatewayId: string
  /** The host as the person's ssh config names it (what `nessa host add` was given). */
  sshAlias: string
  /** The remote gateway's id, as its ready reply names it. Pinned when the host was added. */
  gatewayId: string
  /** The remote gateway's build, from its ready reply when it was last added or updated. */
  buildVersion: string
  /** The loopback port the desktop app holds for this gateway's listener, kept across restarts. */
  localPort: number
  /** Unix seconds when the host was first added. */
  addedAtSeconds: number
}
/** Result of remoteGateways.list. */
export interface RemoteGatewaysListResult {
  /** Every remote gateway this gateway keeps. */
  items: RemoteGateway[]
}
/** Notice that this gateway's remote gateways list changed (remoteGateways.listChanged). Sent to a connection that has called remoteGateways.list. */
export interface RemoteGatewaysChanged {}
/** Why the gateway refused a remote gateway method. vault_locked: the vault keeps the list, and it is locked. wrong_gateway: another remote with that SSH alias is kept, and it is a different gateway. remote_exists: this remote is already kept. remote_not_found: no remote with that id. remote_limit_reached: this gateway keeps as many remotes as it may. remote_no_port: no local port is free for the connection. audit_unavailable: the record of the change could not be kept, so the change was taken back. */
export const RemoteErrorCode = {
  VaultLocked: "vault_locked",
  WrongGateway: "wrong_gateway",
  RemoteExists: "remote_exists",
  RemoteNotFound: "remote_not_found",
  RemoteLimitReached: "remote_limit_reached",
  RemoteNoPort: "remote_no_port",
  AuditUnavailable: "audit_unavailable",
} as const
export type RemoteErrorCode = (typeof RemoteErrorCode)[keyof typeof RemoteErrorCode]
/** Wire input for remoteGateways.add: register a gateway `nessa host add` installed and checked. The same ssh host and gateway again updates its build and credential and keeps its id and port; the same host with another gateway is refused wrong_gateway (a reinstalled host: remove it, then add it). */
export interface RemoteGatewaysAddParams {
  /** The host as the person's ssh config names it (what `nessa host add` was given). */
  sshAlias: string
  /** The remote gateway's id, as its ready reply names it. Pinned when the host was added. */
  gatewayId: string
  /** The remote gateway's build, from its ready reply when it was last added or updated. */
  buildVersion: string
  /** The credential the remote gateway minted for this laptop and accepted in its ready reply. Kept in the vault, never shown. */
  credential: string
}
/** Wire input for remoteGateways.remove and remoteGateways.getCredential: the registration, by its id. */
export interface RemoteIdParams {
  /** This laptop's id for the registration. */
  remoteGatewayId: string
}
/** Result of remoteGateways.getCredential: the credential for one remote gateway, for Nessa's own clients to connect with. */
export interface RemoteGatewaysGetCredentialResult {
  /** This laptop's id for the registration. */
  remoteGatewayId: string
  /** The bearer credential the remote gateway accepts from this laptop. */
  credential: string
}
/** Wire request for connection.refresh on a hosted organization gateway: renew the signed-in connection with a new identity token before the current one expires, without reconnecting. The answer is ConnectionReady with the new expiresAtSeconds. A refused token closes the connection as credential_expired or authorization_lost. */
export interface ConnectionRefreshParams {
  /** A fresh OpenID Connect ID token from the identity provider named by IdentityProviderDiscovery, issued for this gateway's audience. Send it only to the host it was issued for; do not log it. */
  identityToken: string
}
/** One extra authorization-request parameter an identity provider needs. */
export interface AuthorizeParameter {
  /** The query parameter's name on the authorization URL, such as organization_id. */
  name: string
  /** The query parameter's value, added to the authorization URL as it is. */
  value: string
}
/** What a hosted organization gateway answers at GET /.well-known/nessa-identity before sign-in: which OpenID Connect provider signs its members in. Clients speak plain OIDC to that issuer and send the token named by presentedToken to connection.authenticate or connection.refresh on this host only. */
export interface IdentityProviderDiscovery {
  /** The OpenID Connect issuer URL. The client reads the provider's own /.well-known/openid-configuration from it; nothing here names a vendor. */
  issuer: string
  /** The OAuth client id this gateway registered with the issuer for its sign-in clients. */
  clientId: string
  /** The organization deployment's id. A client keys the tokens it holds for this gateway by it together with the gateway's origin. */
  audience: string
  /** Scopes the client asks for; always includes openid. */
  scopes: string[]
  /** Extra parameters the provider needs on the authorization request, such as the organization to sign in to. Clients add them to the authorization URL as they are and read nothing else from them. */
  authorizeParameters?: AuthorizeParameter[]
  /** Which token from the provider's token answer the client sends to this gateway: the ID token for plain OpenID Connect, the access token for a provider that names the organization only there (WorkOS). The client keeps and refreshes that token. */
  presentedToken: "id_token" | "access_token"
}
/** The caller's organization and the keys its gateway signs statements with. */
export interface OrganizationListKeysResult {
  /** The organization's id. */
  organizationId: string
  /** What the organization is called; its id when no name is set. */
  organizationName: string
  /** Every key a statement may be signed by. At most 4. */
  items: string[]
  /** The organization's relay, when it runs one: where linked gateways serve and guests connect. */
  relay?: string
}
/** Register a gateway to the caller so its owner can link it to the organization. */
export interface OrganizationAttestGatewayParams {
  /** The gateway's Ed25519 public key, lowercase hex. */
  gatewayKey: string
  /** The gateway's signature, lowercase hex, that the caller may register it with this organization, made at provedAtMs (organization.proveGateway on that gateway). */
  proof: string
  /** When the gateway made the proof, in Unix milliseconds. It must be at most five minutes old and newer than the proof the key is registered with. */
  provedAtMs: number
}
/** A sealed statement and when it lapses. */
export interface OrganizationStatementResult {
  /** A statement the organization's gateway sealed: base64url JSON, a dot, base64url Ed25519 signature. */
  statement: string
  /** When the statement lapses, in Unix milliseconds. */
  untilMs: number
  /** The organization gateway's clock when it answered: untilMs minus this is how long the statement holds, whatever the caller's clock says. */
  serverNowMs: number
}
/** Vouch for the caller on one gateway: a guest statement naming the caller, their teams and the guest key their own gateway holds. */
export interface OrganizationAttestGuestParams {
  /** The gateway the statement is for. */
  gatewayKey: string
  /** The guest key the caller's own gateway holds. */
  guestKey: string
}
/** Who an offer reaches: one person of the organization, or one team and everyone in it and the teams under it. */
export interface OfferSubject {
  /** A person, or a team (group). */
  kind: "person" | "group"
  /** The person's principal id or the group's id. */
  id: string
}
/** Tell a person or a team that work on the caller's own gateway is shared with them. The offer is only a pointer; the gateway decides every read. */
export interface ShareOffersCreateParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The gateway holding the work. The caller must hold its live registration. */
  gatewayKey: string
  /** A relay's host:port. */
  relay?: string
  /** The person or team the work is shared with. */
  subject: OfferSubject
  /** What the sender calls the work. */
  title?: string
}
/** The offer kept. */
export interface ShareOffersCreateResult {
  /** The offer's id. */
  offerId: string
}
/** Withdraw one of the caller's offers. */
export interface ShareOffersRevokeParams {
  /** The offer's id. */
  offerId: string
}
/** Which offers to read. */
export interface ShareOffersListParams {
  /** true: every offer the caller posted and has not withdrawn, whether or not its gateway's registration is live, instead of the live offers reaching them. */
  sent?: boolean
}
/** One offer reaching the caller. */
export interface ShareOfferView {
  /** The offer's id. */
  offerId: string
  /** The gateway holding the work. */
  gatewayKey: string
  /** A relay's host:port. */
  relay?: string
  /** The sender's principal id. */
  from: string
  subject: OfferSubject
  /** What the sender calls the work. */
  title?: string
  /** When it was posted, in Unix milliseconds. */
  offeredAtMs: number
}
/** Every live offer reaching the caller or a team they are in, or with sent every offer the caller posted. */
export interface ShareOffersListResult {
  /** At most 1024. */
  items: ShareOfferView[]
}
/** Why the gateway refused an org or offer method; nothing changed. invalid_request: malformed keys, proof, title or relay. not_a_member: the caller is no active person of the organization. gateway_proof_invalid: the proof is not that gateway's for this organization and the caller. no_offer: no live offer for that gateway reaches the caller. not_registered: the caller holds no live registration of that gateway. subject_not_found: no active person or live team has that id. offer_not_found: no offer of the caller has that id. offer_limit_reached: the caller or the organization keeps the most offers it may. unavailable: the registry or signing key could not be used. */
export const OrganizationErrorCode = {
  InvalidRequest: "invalid_request",
  NotAMember: "not_a_member",
  GatewayProofInvalid: "gateway_proof_invalid",
  NoOffer: "no_offer",
  NotRegistered: "not_registered",
  SubjectNotFound: "subject_not_found",
  OfferNotFound: "offer_not_found",
  OfferLimitReached: "offer_limit_reached",
  Unavailable: "unavailable",
} as const
export type OrganizationErrorCode =
  (typeof OrganizationErrorCode)[keyof typeof OrganizationErrorCode]
/** Link this personal gateway to an organization, so its people and teams can be shared with. The registration is the organization's signed statement that this gateway is the caller's. Linking again with a newer registration of the same organization renews it. */
export interface OrganizationLinkParams {
  /** The organization's id at its org gateway. */
  organizationId: string
  /** The organization's name, as its org gateway gives it. */
  organizationName: string
  /** The organization's signing keys, as organization.listKeys gives them. */
  keys: string[]
  /** The sealed gateway registration organization.attestGateway answered. */
  registration: string
  /** The organization's relay, where teammates reach this gateway. Absent when it has none. */
  relay?: string
  /** The registeredUntilMs of the link this one renews. When given, the link is taken only while that exact link is still held, so a renewal never brings back a link that was removed or replaced (revision_moved). */
  renews?: number
}
/** The organization this gateway is linked to. */
export interface OrganizationLinkView {
  /** The organization's id at its org gateway. */
  organizationId: string
  /** The organization's name. */
  organizationName: string
  /** The signing keys guest connections are checked against. */
  keys: string[]
  /** When the registration ends, in Unix milliseconds. Link again before it does. */
  registeredUntilMs: number
  /** From when the registration is due for renewal, in Unix milliseconds: half its life gone. */
  renewFromMs: number
  /** The organization's relay, if it has one. */
  relay?: string
}
/** Result of organization.link and organization.getLink. */
export interface OrganizationLinkStatusResult {
  /** The organization this gateway is linked to; absent when it is not linked. */
  link?: OrganizationLinkView
  /** organization.getLink only: this gateway's Ed25519 public key, the one its offers name, linked or not. */
  gatewayKey?: string
  /** organization.getLink only, with a link: the linked organization's people and teams that hold a live share on this gateway, at most 128, each once. */
  sharedWith?: OfferSubject[]
  /** organization.getLink only, with a link: whether sharedWith names every one of them. When false, more hold a live share than it lists, so it must not be read as who does not. */
  sharedWithComplete?: boolean
}
/** Result of organization.unlink: the link is gone, every share with that organization's people and teams is removed, and their open connections end. */
export interface OrganizationUnlinkResult {
  /** How many shares were removed. */
  removedShares: number
}
/** Have this gateway prove, now, that the named person of an organization may register it there (organization.attestGateway at the organization's gateway). */
export interface OrganizationProveGatewayParams {
  /** The organization's id at its org gateway. */
  organizationId: string
  /** The caller's own principal id at the organization's gateway. */
  person: string
}
/** This gateway's possession proof, to pass to organization.attestGateway unchanged. */
export interface OrganizationProveGatewayResult {
  /** This gateway's Ed25519 public key, lowercase hex. */
  gatewayKey: string
  /** The gateway's signature, lowercase hex. */
  proof: string
  /** When the gateway signed it, in Unix milliseconds. */
  provedAtMs: number
}
/** Why the gateway refused an org link method; nothing changed. invalid_request: malformed params. organization_mismatch: another organization is linked; unlink it first. person_mismatch: this gateway is linked for another person of the organization; unlink it first. unavailable: the link could not be read or saved. statement_*: the registration failed that check (statement_older: not newer than the held one). revision_moved: the renewal named a link that is no longer held. */
export const OrganizationLinkErrorCode = {
  InvalidRequest: "invalid_request",
  OrganizationMismatch: "organization_mismatch",
  PersonMismatch: "person_mismatch",
  Unavailable: "unavailable",
  StatementMalformed: "statement_malformed",
  StatementBadSignature: "statement_bad_signature",
  StatementWrongKind: "statement_wrong_kind",
  StatementUnknownSigner: "statement_unknown_signer",
  StatementOtherOrganization: "statement_other_organization",
  StatementOtherGateway: "statement_other_gateway",
  StatementOtherKey: "statement_other_key",
  StatementNotYetValid: "statement_not_yet_valid",
  StatementExpired: "statement_expired",
  StatementTooLong: "statement_too_long",
  StatementOlder: "statement_older",
  RevisionMoved: "revision_moved",
} as const
export type OrganizationLinkErrorCode =
  (typeof OrganizationLinkErrorCode)[keyof typeof OrganizationLinkErrorCode]
/** A guest of a linked organization presents a newer signed guest statement for this gateway and the same key, before the held one ends. Its groups and end time replace the held ones at once. */
export interface GuestsRefreshParams {
  /** The sealed guest statement organization.attestGuest answered. */
  statement: string
}
/** Result of guests.refresh. */
export interface GuestsRefreshResult {
  /** When the connection ends unless refreshed again, in Unix milliseconds. */
  untilMs: number
}
/** This gateway's dedicated guest key, made once when native pairing first starts. It is never the gateway's native or peer key. */
export interface GuestsGetKeyResult {
  /** The guest key's Ed25519 public half, hex. */
  guestKey: string
}
/** Ask this person's home organization to vouch for them to visit another organization in the same enterprise. */
export interface VisitorsAttestParams {
  /** The organization being visited. */
  toward: string
  /** The visiting window's Ed25519 public key, hex. */
  windowKey: string
}
/** Result of visitors.attest: a sealed VisitorSession statement for the target organization. */
export interface VisitorsAttestResult {
  /** The sealed VisitorSession statement. */
  statement: string
  /** When the statement expires, Unix milliseconds. */
  untilMs: number
  /** The origin of the organization being visited. */
  origin: string
  /** The gateway's clock when it vouched, Unix milliseconds. */
  serverNowMs: number
}
/** Result of visitors.listOffers: the organizations of this enterprise that share something with the caller, each once, sorted by name. */
export interface VisitorsListOffersResult {
  /** At most 256. */
  items: VisitorOffer[]
  /** The gateway's clock when it read them, Unix milliseconds. */
  serverNowMs: number
  /** False when more organizations share with the caller than one answer lists. */
  complete: boolean
}
/** One organization that shares something with the caller, and what to name when visiting it. */
export interface VisitorOffer {
  organization: DirectoryOrganization
  /** Who the organization shares with: the caller, or a team the caller reaches. organizationId is the caller's own organization. */
  subject: ShareSubjectRef
  /** The offer's revision, which the visit names. */
  offerRevision: number
}
/** Keep the caller's dial to a teammate's personal gateway with a guest statement the organization signed for this gateway's guest key. The dial belongs to the person behind the caller; their windows share it. An older statement than the held one is kept out, not refused. */
export interface GuestsDialParams {
  /** The personal gateway's key, hex. */
  gatewayKey: string
  /** The sealed guest statement organization.attestGuest answered for this gateway's guest key. */
  statement: string
}
/** Where the caller's window opens the bridged connection. */
export interface GuestsDialResult {
  /** The bridged connection's path on this gateway; the window authenticates there with its own credential for this gateway. */
  path: string
}
/** End the caller's person's dial to a gateway and close its bridge. */
export interface GuestsHangUpParams {
  /** The personal gateway's key, hex. */
  gatewayKey: string
}
/** Why the gateway refused guests.getKey, guests.dial or guests.hangUp; nothing changed. organization_not_linked: this gateway is not linked to an organization. guest_limit_reached: it holds the most dials it keeps. unavailable: the guest key could not be read or made. statement_*: the statement failed that check against this gateway's org link (statement_other_key: for another guest key or person; statement_other_gateway: for another gateway than gatewayKey). */
export const GuestDialErrorCode = {
  InvalidRequest: "invalid_request",
  OrganizationNotLinked: "organization_not_linked",
  GuestLimitReached: "guest_limit_reached",
  Unavailable: "unavailable",
  StatementMalformed: "statement_malformed",
  StatementBadSignature: "statement_bad_signature",
  StatementWrongKind: "statement_wrong_kind",
  StatementUnknownSigner: "statement_unknown_signer",
  StatementOtherOrganization: "statement_other_organization",
  StatementOtherGateway: "statement_other_gateway",
  StatementOtherKey: "statement_other_key",
  StatementNotYetValid: "statement_not_yet_valid",
  StatementExpired: "statement_expired",
  StatementTooLong: "statement_too_long",
} as const
export type GuestDialErrorCode =
  (typeof GuestDialErrorCode)[keyof typeof GuestDialErrorCode]
/** Why the gateway refused guests.refresh; the held connection is unchanged. busy (shared by every method): the link could not be read or the change not written down. not_a_guest: the caller is not a guest connection. guest_ended: the held connection was replaced, released or has ended. statement_*: the statement failed that check (statement_older: not newer than the held one; statement_other_key: for another key or person). */
export const GuestErrorCode = {
  InvalidRequest: "invalid_request",
  NotAGuest: "not_a_guest",
  GuestEnded: "guest_ended",
  StatementMalformed: "statement_malformed",
  StatementBadSignature: "statement_bad_signature",
  StatementWrongKind: "statement_wrong_kind",
  StatementUnknownSigner: "statement_unknown_signer",
  StatementOtherOrganization: "statement_other_organization",
  StatementOtherGateway: "statement_other_gateway",
  StatementOtherKey: "statement_other_key",
  StatementNotYetValid: "statement_not_yet_valid",
  StatementExpired: "statement_expired",
  StatementTooLong: "statement_too_long",
  StatementOlder: "statement_older",
} as const
export type GuestErrorCode = (typeof GuestErrorCode)[keyof typeof GuestErrorCode]
/** One agent profile: which agent and model a team chat runs, and the team or org connectors attached. Who pays is not here: it is the owning team's model account, or the organization's when the team has no key. */
export interface AgentProfile {
  /** A profile id. */
  profileId: string
  /** A live group of the caller's organization; the root group is the organization itself. */
  ownerId: string
  /** 1 to 80 characters, no surrounding whitespace or control characters. */
  name: string
  /** The agent team chats on this profile run. */
  agent: "claude" | "codex"
  /** Catalogue model identifier for that agent; applied from the next turn after a change. */
  model: string
  approvalMode: ApprovalMode
  /** Connectors attached. A detach stops the next connector call, even in a running turn; an attach is offered from the next agent start. */
  connectorIds: string[]
  /** How many sessions are bound to this profile. */
  boundSessions: number
}
export interface BudgetChangeResult {
  revision: number
}
/** Why the gateway refused a budget or usage method. The refusal's outcome says whether anything may have changed. invalid_request: malformed scope, period, amount or date. revision_moved: limits moved past the revision the change named (details: BudgetRevisionConflictDetails). budget_subject_not_found: no live team or active person of the organization has that id. budget_limit_reached: the organization already has 1024 limits. unavailable: the ledger scope could not be read or written. usage_window_too_long: to is more than 366 days after from. */
export const BudgetErrorCode = {
  InvalidRequest: "invalid_request",
  RevisionMoved: "revision_moved",
  BudgetSubjectNotFound: "budget_subject_not_found",
  BudgetLimitReached: "budget_limit_reached",
  Unavailable: "unavailable",
  UsageWindowTooLong: "usage_window_too_long",
} as const
export type BudgetErrorCode = (typeof BudgetErrorCode)[keyof typeof BudgetErrorCode]
export interface BudgetLimitView {
  scope: BudgetScopeRef
  period: BudgetPeriod
  limitMicros: CostMicros
  spentMicros: CostMicros
  /** Worst case of requests in flight now. */
  reservedMicros: CostMicros
  periodEndMs: number
  setBy?: string
  setAtMs?: number
  /** The limits' revision when this limit was last set. */
  revision: number
}
/** Request one page of the organization's cost limits. */
export interface BudgetsListParams {
  /** The previous page's next cursor. Omit for the first page. */
  after?: string
}
/** One page of the organization's cost limits. */
export interface BudgetsListResult {
  /** The limits' revision; every change names it. */
  revision: number
  items: BudgetLimitView[]
  /** Send as after to read the next page. Absent on the last page. */
  next?: string
}
/** A UTC calendar day or month, by the ledger store's clock. */
export const BudgetPeriod = { Day: "day", Month: "month" } as const
export type BudgetPeriod = (typeof BudgetPeriod)[keyof typeof BudgetPeriod]
export interface BudgetsDeleteParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The revision budgets.list last read; any other is refused revision_moved. */
  ifRevision: number
  scope: BudgetScopeRef
  period: BudgetPeriod
}
export interface BudgetRevisionConflictDetails {
  revision: number
}
/** Whose spend a limit caps. organization: every model request of the organization, whoever pays. team: requests of turns in chats the team owned directly when the turn started, whichever key pays. person: requests of turns the person started, whichever team pays. */
export interface BudgetScopeRef {
  kind: "organization" | "team" | "person"
  /** The team's group id or the person's principal id; absent for organization. */
  id?: string
}
/** Set how much one scope may spend in each period, in place of the limit it had. */
export interface BudgetsSetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The revision budgets.list last read; any other is refused revision_moved. */
  ifRevision: number
  /** Whose spend the limit caps. */
  scope: BudgetScopeRef
  /** How often the spend counts from zero again. */
  period: BudgetPeriod
  /** The most the scope may spend in one period. */
  limitMicros: CostMicros
}
/** No parameters. */
export interface GithubAppGetParams {}
/** The organization's own GitHub App, which every GitHub App connector is an installation of. Its private key never leaves the gateway. */
export interface GithubAppGetResult {
  /** Whether the organization registered its App. */
  registered: boolean
  /** Present when registered. */
  githubAppId?: number
  /** Present when registered. */
  slug?: string
  /** The GitHub account or organization that owns the App. Present when registered. */
  owner?: string
  /** Where an admin installs the App on repositories. Present when registered. */
  installUrl?: string
}
/** Start registering the organization's GitHub App through GitHub's manifest flow. */
export interface GithubAppRegisterParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The GitHub organization to create the App in. Absent: the admin's own GitHub account. */
  githubOrganization?: string
}
/** Result of githubApp.register. pending carries a start link on this gateway's own origin: the browser that opens it first is the attempt's browser session, creates the App on GitHub, and confirms the App GitHub names before it is kept. Starting again supersedes an open attempt. */
export interface GithubAppRegisterResult {
  /** registered: the organization already has its App. */
  status: "pending" | "registered"
  /** Present for pending. */
  startUrl?: string
  /** When the attempt expires. Present for pending. */
  deadlineMs?: number
}
/** Result of connectors.authorize. pending_consent carries the consent URL, whose redirect is the cell's one callback host and whose state is <deployment>.<attempt nonce>: the nonce is 128 random bits held only by this attempt on the leader, with the attempt's PKCE verifier. The callback stores nothing: the admin who started the attempt confirms the account the provider returned, in the browser session that started it, before the token is kept. An attempt the leader holds when it loses the lease is gone: authorize again. */
export interface ConnectorsAuthorizeResult {
  /** What authorize settled to. */
  status: "not_required" | "pending_consent" | "ready"
  /** Present for pending_consent. */
  attemptId?: string
  /** Present for pending_consent. */
  consentUrl?: string
  /** When the attempt expires. Present for pending_consent. */
  deadlineMs?: number
  /** Present for ready. */
  generation?: number
}
/** A saved connector change. */
export interface ConnectorChangeResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether anything changed. */
  applied: boolean
  /** The connectors revision that saved it. */
  revision: number
  /** A team or org connector id. */
  connectorId: string
}
/** Create a team or org connector. Name url for remote_mcp and installationId for github_app. */
export interface ConnectorsCreateParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** As connectors.list. */
  ifRevision: number
  /** A live group of the caller's organization; the root group is the organization itself. */
  ownerId: string
  kind: ConnectorKind
  /** Display name. */
  name: string
  /** remote_mcp: the server's https URL. */
  url?: string
  /** github_app: the installation id. */
  installationId?: number
}
/** Why the gateway refused a connector method. github_app_not_registered: a github_app connector needs the organization's GitHub App (githubApp.register). github_installation_unknown: GitHub has no installation of the organization's App with that id. github_app_unavailable: the App's key or GitHub could not be reached. connector_in_use: a profile still attaches it (remove). unavailable: connectors or their sign-ins could not be read or saved; when a save got no answer, the refusal says that the change may have happened. connector_url_invalid, connector_registration_unsupported and connector_discovery_failed as their mcpServers counterparts. revision_moved: the connectors.list revision moved (details: ConnectorRevisionConflictDetails). not_allowed: the caller may see the connector or its owner but may not change it (an organization-owned connector is changed only by an admin). */
export const ConnectorErrorCode = {
  InvalidRequest: "invalid_request",
  RevisionMoved: "revision_moved",
  ConnectorNotFound: "connector_not_found",
  ConnectorOwnerNotFound: "connector_owner_not_found",
  ConnectorInUse: "connector_in_use",
  ConnectorUrlInvalid: "connector_url_invalid",
  ConnectorRegistrationUnsupported: "connector_registration_unsupported",
  ConnectorDiscoveryFailed: "connector_discovery_failed",
  ConnectorLimitReached: "connector_limit_reached",
  Unavailable: "unavailable",
  NotAllowed: "not_allowed",
  GithubAppNotRegistered: "github_app_not_registered",
  GithubAppUnavailable: "github_app_unavailable",
  GithubInstallationUnknown: "github_installation_unknown",
} as const
export type ConnectorErrorCode =
  (typeof ConnectorErrorCode)[keyof typeof ConnectorErrorCode]
/** remote_mcp: a remote MCP server authorized with OAuth (Slack and other services through their MCP servers). github_app: a GitHub App installation; the gateway mints installation tokens. */
export const ConnectorKind = { RemoteMcp: "remote_mcp", GithubApp: "github_app" } as const
export type ConnectorKind = (typeof ConnectorKind)[keyof typeof ConnectorKind]
/** List the team and org connectors the caller may see. */
export interface ConnectorsListParams {
  /** A live group of the caller's organization; the root group is the organization itself. */
  ownerId?: string
}
/** Result of connectors.list. */
export interface ConnectorsListResult {
  /** The connectors revision this list was read at. */
  revision: number
  items: TeamConnector[]
}
/** Name one connector at a revision. */
export interface ConnectorRefParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** As connectors.list. */
  ifRevision: number
  /** A team or org connector id. */
  connectorId: string
}
/** Attached to a refusal coded revision_moved. */
export interface ConnectorRevisionConflictDetails {
  /** The revision now. Call connectors.list again before making the change again. */
  revision: number
}
/** ready: a token is usable. needs_consent: never authorized, revoked, or a refresh could not complete (a leader change inside a refresh ends here, by design). consent_pending: an attempt is open. not_required: the server accepted a probe with no credentials. unavailable: the store could not be read. */
export const ConnectorStatus = {
  Ready: "ready",
  NeedsConsent: "needs_consent",
  ConsentPending: "consent_pending",
  NotRequired: "not_required",
  Unavailable: "unavailable",
} as const
export type ConnectorStatus = (typeof ConnectorStatus)[keyof typeof ConnectorStatus]
/** The turn ended because a cost limit had no room for its next model request; the egress refused it (403 nessa_budget_exhausted) and the leader read the refusal row. Never auto-continued. Amounts are shown only to admins (budgets.list). An admin raising the limit lets the turn be resumed; otherwise it can resume after periodEndMs. */
export interface SessionBudgetExhausted {
  scope: "organization" | "team" | "person"
  period: BudgetPeriod
  periodEndMs: number
}
/** Destroy every generation of the session's org sandbox and its snapshot; the next turn starts from a fresh clone. Refused turn_running while a run or background task is live, and sandbox_reset_denied when Cedar sandbox.reset denies the caller. */
export interface SessionsResetSandboxParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Identity of this deliberate control action; an uncertain acknowledgement requires a fresh read, not replay. */
  requestId: string
  /** The revision of the session's latest lease the caller read (its view's lease.revision; 0 when it showed none). Every turn takes a new lease, so the reset is made only while no turn has run since that read (session_setup_changed otherwise). A view's own revision is not used: it is new on every read of a session with no live agent. */
  ifLease?: number
}
/** The reset was recorded. The sandbox is asleep with no snapshot; the old generations are stopped and deleted after the record is written. */
export interface SessionsResetSandboxResult {
  /** The requestId of the reset. */
  requestId: string
  sandbox: SessionSandbox
}
/** The org sandbox this session's turns run in, projected from the leader's sandbox record; never set by a client. Present only for a session that runs in an org sandbox. waking: a message is held until the sandbox answers, within wakeBudgetMs. sleeping: a snapshot is committed and the instance is being stopped; the next message wakes a new generation from it. unavailable: the last wake failed; the next message tries again. */
export interface SessionSandbox {
  /** The record's state. */
  state: "asleep" | "waking" | "awake" | "sleeping" | "unavailable"
  /** The record's generation; every wake starts a new one. 0 before the first wake. Compare for equality only. */
  generation: number
  /** When the record entered this state, in Unix milliseconds on the gateway's clock; measure against the view's serverNowMs. */
  sinceMs: number
  /** Present exactly while state is waking: how long after sinceMs the controller waits for the runner before it gives the wake up. */
  wakeBudgetMs?: number
}
/** Bind a team-owned session to a profile its owning group may use (owned by that group or by the organization). Applies from the next turn; a running turn keeps the agent, model and payer it started with. A session owned by a person cannot be bound: personal chats keep their own agent and subscription. A retry returns the original applied result. Reusing a request ID for a different session, profile or binding condition is an idempotency conflict. */
export interface SessionsSetProfileParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** A profile id. */
  profileId: string
  /** For an implicit composer default, bind only if the session is still unbound. An existing binding is kept and the result is applied: false. Omit or pass false for an explicit choice. */
  ifUnbound?: boolean
}
/** Who a turn ran for and who paid, fixed in the turn record when the turn started; a successor turn after a leader change carries its predecessor's facts unchanged. Present on the turn's messages in a group-owned session. */
export interface SessionTurnFacts {
  /** The person the turn is attributed to. */
  initiatorId: string
  /** The group that owned the session when the turn started. */
  owningGroupId: string
  /** Whose key pays this turn. */
  payerKind: "team" | "organization"
  /** The paying group's id; the root group for the organization. */
  payerId: string
  /** True when the owning team had no key and the organization pays. */
  payerFallback: boolean
  /** The profile the turn ran on. */
  profileId: string
  /** The profile set's revision read at turn start. */
  profileRevision: number
}
/** US dollars times 1,000,000, from the gateway's price table. */
export type CostMicros = number
/** A saved model account change. */
export interface ModelAccountChangeResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether anything changed. */
  applied: boolean
  /** The model accounts revision that saved it. */
  revision: number
}
/** Remove a group's provider key. A running turn whose payer is this account fails its next model request with model_account_key_removed; it never moves to another payer. */
export interface ModelKeysDeleteParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** As modelKeys.list. */
  ifRevision: number
  /** A group of the caller's organization, or a deleted one, so a key left behind can be removed; the root group is the organization itself. */
  groupId: string
  provider: ModelProviderName
}
/** Why the gateway refused a model account method. The refusal's outcome says whether anything may have changed. model_key_rejected: the provider refused the key on the probe. model_provider_unanswered: the provider did not answer the probe; try again. revision_moved: the modelKeys.list revision moved (details: ModelAccountRevisionConflictDetails). */
export const ModelAccountErrorCode = {
  InvalidRequest: "invalid_request",
  RevisionMoved: "revision_moved",
  GroupNotFound: "group_not_found",
  ModelKeyRejected: "model_key_rejected",
  ModelProviderUnanswered: "model_provider_unanswered",
  Unavailable: "unavailable",
} as const
export type ModelAccountErrorCode =
  (typeof ModelAccountErrorCode)[keyof typeof ModelAccountErrorCode]
/** Name one group's model account; the root group is the organization's. Organization admins only. */
export interface ModelKeysListParams {
  /** A live group of the caller's organization; the root group is the organization itself. */
  groupId: string
}
/** Attached to a refusal coded revision_moved. */
export interface ModelAccountRevisionConflictDetails {
  /** The revision now. Call modelKeys.list again before making the change again. */
  revision: number
}
/** Set or replace a group's provider key. The gateway probes the provider once with it before saving. Running turns keep their payer; a replaced key is used from the next request. */
export interface ModelKeysSetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** As modelKeys.list. */
  ifRevision: number
  /** A live group of the caller's organization; the root group is the organization itself. */
  groupId: string
  provider: ModelProviderName
  /** The provider API key. Never echoed, logged or returned. */
  apiKey: string
}
/** One group's model account: which providers it holds a key for. A key is never returned. A team chat is billed to its owning group's account when that account has a key for the agent's provider, otherwise to the organization's; which one is fixed in the turn record when the turn starts. Cost limits are budget.* (organization admins). */
export interface ModelAccountView {
  /** A live group of the caller's organization; the root group is the organization itself. */
  groupId: string
  /** The model accounts revision this was read at. */
  revision: number
  /** Providers this account holds a key for. */
  items: ModelProviderName[]
  /** True when this is a team account with no key for a provider the organization holds a key for, so that provider's turns are billed to the organization. */
  fallsBackToOrganization: boolean
}
/** The provider wire the key is for: Anthropic Messages (Claude) or OpenAI Responses (Codex). */
export const ModelProviderName = { Anthropic: "anthropic", Openai: "openai" } as const
export type ModelProviderName = (typeof ModelProviderName)[keyof typeof ModelProviderName]
/** Page through the organization's model usage ledger, oldest admission first. A request still in flight holds back every row admitted after it, so no row is skipped: a page with rows then carries a cursor even when it is short, and the held-back rows appear after that cursor (or after the cursor you sent, if the page was empty) once the request ends. Organization admins only (grant usage.read). */
export interface UsageListModelRequestsParams {
  /** Rows written at or after this instant. */
  sinceMs?: number
  /** A live group of the caller's organization; the root group is the organization itself. */
  groupId?: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId?: string
  /** The cursor the previous page returned. */
  after?: string
  /** At most this many rows; default 100. */
  limit?: number
}
/** Result of usage.listModelRequests. */
export interface UsageListModelRequestsResult {
  items: ModelUsageRow[]
  /** Absent on the last page. */
  next?: string
}
/** settled: the provider reported usage; costMicros is the price of it. forfeit: the request was forwarded and no usage arrived (stream cut, proxy crash); costMicros is the reservation, an upper bound. refused_budget: a cost limit had no room; not forwarded, cost 0. refused_key_removed: the payer's key was removed after the turn started; not forwarded, cost 0. provider_refused: the provider answered 4xx or 5xx before any stream; cost 0. */
export const ModelUsageOutcome = {
  Settled: "settled",
  Forfeit: "forfeit",
  RefusedBudget: "refused_budget",
  RefusedKeyRemoved: "refused_key_removed",
  ProviderRefused: "provider_refused",
} as const
export type ModelUsageOutcome = (typeof ModelUsageOutcome)[keyof typeof ModelUsageOutcome]
/** One model request that reached the egress with a valid turn token: the egress ledger row, written only by the egress, once per upstream request (key: requestId), and kept when usage arrives after the turn ended, the leader changed or the deployment was restored. Every attribution field was fixed when the turn started. */
export interface ModelUsageRow {
  /** The egress's own UUIDv7 for this upstream request; never the agent's. */
  requestId: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The turn (execution) the token was minted for. */
  turnId: string
  /** The leader epoch of the run the token was minted for. */
  runEpoch: number
  /** The deployment store incarnation the token was minted under. */
  storeIncarnation: string
  /** The provider's own id for the request (Anthropic request-id, OpenAI x-request-id). Absent when the provider sent none (refused before forwarding) or sent one longer than 256 bytes. */
  providerRequestId?: string
  /** The group that owned the session when the turn started. Hosted gateways refuse person-owned sessions (owner_required), so every row has one. */
  owningGroupId: string
  /** The person the turn is attributed to (plan contract 19). */
  initiatorId: string
  /** TurnOrigin::kind() of the turn (nessa-session turn_origins.rs). A successor turn is resumed and keeps its predecessor's attribution. */
  originKind:
    | "person"
    | "grant"
    | "agent"
    | "resumed"
    | "continued"
    | "event"
    | "autoPick"
    | "decisionHelper"
    | "plugin"
    | "internal"
  /** Whose key paid: the owning team's, or the organization's. */
  payerKind: "team" | "organization"
  /** The paying group's id; the root group for the organization. */
  payerId: string
  /** True when the owning team had no key for this provider and the organization paid. */
  payerFallback: boolean
  provider: ModelProviderName
  /** The model the request named, cut to 256 bytes. Absent when the request named none (a body the egress could not read, refused before forwarding). */
  model?: string
  /** Absent unless outcome is settled. */
  usage?: ModelUsageTokens
  /** Cost in millionths of a US dollar from the price table named by priceVersion. */
  costMicros: number
  /** The reservation W the request was admitted with (0 when refused). */
  reservedMicros: number
  /** The catalog/model-prices.json version the cost was computed with. */
  priceVersion: string
  outcome: ModelUsageOutcome
  /** When the egress store admitted the request, on the store's clock. The request counts in the cost-limit period this instant falls in. */
  admittedAtMs: number
  /** When the row was settled, on the store's clock. Absent while the request is in flight. */
  settledAtMs?: number
}
/** Provider-reported usage of one request, as the provider counted it. */
export interface ModelUsageTokens {
  /** Input tokens billed at the uncached input rate. Disjoint from every cache bucket. */
  uncachedInput: number
  /** Output tokens, reasoning included. */
  output: number
  /** Reasoning tokens (a part of output). */
  reasoning: number
  /** Input tokens read from the prompt cache. */
  cacheRead: number
  /** Input tokens written to the cache with a 5-minute lifetime. */
  cacheWrite5m: number
  /** Input tokens written to the cache with a 30-minute lifetime. */
  cacheWrite30m: number
  /** Input tokens written to the cache with a 1-hour lifetime. */
  cacheWrite1h: number
  /** Input tokens written to the cache with a 12-hour lifetime. */
  cacheWrite12h: number
  /** Input tokens whose bucket the provider did not report, priced at the unsplitCeiling rate. */
  unsplitInput: number
  /** The costliest bucket the unsplit tokens could be in. Present exactly when unsplitInput is above 0. */
  unsplitCeiling?:
    "uncached" | "cacheWrite5m" | "cacheWrite30m" | "cacheWrite1h" | "cacheWrite12h"
  /** Provider-side tool uses billed per use, such as web search. */
  serverToolUses: number
}
/** A saved profile change. */
export interface ProfileChangeResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether anything changed. */
  applied: boolean
  /** The profiles revision that saved it. */
  revision: number
  /** A profile id. */
  profileId: string
}
/** Attach or detach one team or org connector. Cedar connector.attach decides: only a connector owned by the profile's group or by the organization can be attached; a person's own sign-in never can. */
export interface ProfileConnectorParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** As agentProfiles.save. */
  ifRevision: number
  /** A profile id. */
  profileId: string
  /** A team or org connector id. */
  connectorId: string
}
/** Why the gateway refused a profile method. invalid_request: a malformed id, name or field. revision_moved: the organization's profiles moved past the revision the change named (details: ProfileRevisionConflictDetails). profile_not_found: no profile has that id in the caller's organization, or the caller may not see it. profile_owner_not_found: the owner is not a live group of the organization. profile_agent_unsupported: the agent cannot run a team chat on an API key (OpenCode and Kiro until their egress path exists). profile_model_unknown: the model is not in the catalogue for that agent. connector_not_found: no team or org connector has that id. connector_not_attachable: the connector is owned by a person, or by a team other than the profile's owner, and only the profile's team or the organization may own a connector it uses. profile_in_use: sessions are still bound to the profile. profile_limit_reached: the organization already holds 256 profiles, or the profile 32 connectors. unavailable: profiles could not be read or saved; when a save got no answer, the refusal says that the change may have happened. not_allowed: the caller may see the profile or its owner but may not change it (an organization-owned profile is changed only by an admin). */
export const ProfileErrorCode = {
  InvalidRequest: "invalid_request",
  RevisionMoved: "revision_moved",
  ProfileNotFound: "profile_not_found",
  ProfileOwnerNotFound: "profile_owner_not_found",
  ProfileAgentUnsupported: "profile_agent_unsupported",
  ProfileModelUnknown: "profile_model_unknown",
  ConnectorNotFound: "connector_not_found",
  ConnectorNotAttachable: "connector_not_attachable",
  ProfileInUse: "profile_in_use",
  ProfileLimitReached: "profile_limit_reached",
  Unavailable: "unavailable",
  NotAllowed: "not_allowed",
} as const
export type ProfileErrorCode = (typeof ProfileErrorCode)[keyof typeof ProfileErrorCode]
/** List the profiles the caller may see: those of the groups they are in and the organization's, at one revision. With sessionId, only the profiles that session may be bound to, as sessions.setProfile decides, and the one it is bound to now; with projectId, the profiles a new session there may be bound to. Neither with ownerId. */
export interface AgentProfilesListParams {
  /** A live group of the caller's organization; the root group is the organization itself. */
  ownerId?: string
  /** A session the caller may use. One owned by a person may be bound to no profile, so none is listed. */
  sessionId?: string
  /** A project the caller may use: only the profiles a new session in it may be bound to. Not with ownerId or sessionId. */
  projectId?: string
}
/** One model an agent profile can run. */
export interface TeamProfileModel {
  /** The agent that runs it. */
  agent: "claude" | "codex"
  /** Exact catalog model identifier. */
  modelId: string
  /** Catalog display name. */
  displayName: string
}
/** Result of agentProfiles.list. */
export interface AgentProfilesListResult {
  /** The organization's profiles revision this list was read at. The next change names it. */
  revision: number
  /** The profiles the caller may see, or, with a session or project named, the ones it can run on: a profile whose model the paying key does not list is left out. */
  items: AgentProfile[]
  /** With sessionId: the profile the session is bound to now, which its next turn runs on. Absent when it is bound to none. */
  sessionProfileId?: string
  /** With ownerId: the models a profile of that group can run now. These are the priced catalog models that the key paying for the group's chats lists, or every priced one while there is no key or its provider did not say. Absent when the caller may not read the group's profiles. */
  models?: TeamProfileModel[]
}
/** Remove a profile no session is bound to. */
export interface AgentProfilesDeleteParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** As agentProfiles.save. */
  ifRevision: number
  /** A profile id. */
  profileId: string
}
/** Attached to a refusal coded revision_moved. */
export interface ProfileRevisionConflictDetails {
  /** The revision now. Call agentProfiles.list again before making the change again. */
  revision: number
}
/** Create a profile (profileId absent) or replace one's name, agent, model and approval mode. Connectors are attached separately. The caller must be in the owning group, or an organization admin; for an organization-owned profile, an admin. */
export interface AgentProfilesSaveParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The revision agentProfiles.list last read; any other is refused revision_moved. */
  ifRevision: number
  /** A profile id. */
  profileId?: string
  /** A live group of the caller's organization; the root group is the organization itself. */
  ownerId: string
  /** 1 to 80 characters, no surrounding whitespace or control characters. */
  name: string
  /** The agent team chats on this profile run. */
  agent: "claude" | "codex"
  /** Catalogue model identifier for that agent; applied from the next turn after a change. */
  model: string
  approvalMode?: ApprovalMode
}
/** One team- or org-owned connector. Its credential never leaves the leader and is used only for turns of chats whose profile attaches it. */
export interface TeamConnector {
  /** A team or org connector id. */
  connectorId: string
  /** A live group of the caller's organization; the root group is the organization itself. */
  ownerId: string
  kind: ConnectorKind
  /** Display name. */
  name: string
  /** remote_mcp: the server's https URL. */
  url?: string
  /** github_app: the installation id. */
  installationId?: number
  status: ConnectorStatus
  /** The token generation now; absent before the first consent. */
  generation?: number
  /** Profiles it is attached to. */
  attachedTo: string[]
}
/** One subject's spend and work in the window. A person's cost is what turns they started cost, though their team paid; a team's is what its chats cost; issues an agent opened count under the owning team, not a person. */
export interface UsageRow {
  subject: BudgetScopeRef
  costMicros: CostMicros
  requests: number
  /** Turns with at least one model request. */
  turns: number
  /** Chats with at least one model request in the window. */
  sessionsActive: number
  sessionsCreated: number
  issuesCreated: number
  /** Moves to done or canceled in the window. */
  issuesClosed: number
}
/** Ask what model requests cost in a span of days, for each organization, team or person. */
export interface UsageGetSummaryParams {
  /** The first UTC day counted. */
  from: string
  /** Exclusive. At most 366 days after from. */
  to: string
  /** What each row stands for. */
  by: "organization" | "team" | "person"
  /** With by=person: only turns of chats this team owns. */
  teamId?: string
  /** The next value of the previous page; absent for the first page. */
  after?: string
}
/** What model requests cost in the days asked for, one page of rows at a time. */
export interface UsageGetSummaryResult {
  /** The first UTC day counted, as asked for. */
  from: string
  /** The first UTC day after those counted, as asked for. */
  to: string
  /** Every request settled by this instant is counted; requests still in flight are not. */
  asOfMs: number
  /** The last UTC day checked against the provider's own usage report, or null. */
  reconciledThrough: string | null
  /** Provider-reported spend no ledger row explains, organization level only. */
  unattributedMicros?: CostMicros
  /** One row for each subject with something to count. */
  rows: UsageRow[]
  /** Everything counted, on every page. */
  total: UsageRow
  /** Present when more rows follow: pass it as cursor to read them. Absent on the last page. */
  next?: string
}
/** The plan of a Nessa Cloud account. */
export const NessaCloudTier = {
  Free: "free",
  Pro: "pro",
  Max: "max",
  Custom: "custom",
} as const
export type NessaCloudTier = (typeof NessaCloudTier)[keyof typeof NessaCloudTier]
/** Typed Nessa Cloud account management refusals. No code or diagnostic contains credential values. */
export const NessaCloudErrorCode = {
  VaultLocked: "vault_locked",
  CloudNotSetUp: "cloud_not_set_up",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
  CloudSignInUnavailable: "cloud_sign_in_unavailable",
} as const
export type NessaCloudErrorCode =
  (typeof NessaCloudErrorCode)[keyof typeof NessaCloudErrorCode]
/** Whose Nessa Cloud account this gateway is signed in to. Holds no secret. */
export interface NessaCloudAccount {
  /** The account's id at Nessa Cloud. */
  account: string
  /** The person's name, when they gave one. */
  name?: string
  /** The person's email address, when Nessa Cloud knows it. */
  email?: string
}
/** Why the last Nessa Cloud sign-in attempt ended without saving a connection, or signed_out_by_nessa_cloud when the account removed this gateway. */
export const NessaCloudSignInCause = {
  Denied: "denied",
  Expired: "expired",
  Rejected: "rejected",
  VaultLocked: "vault_locked",
  NessaCloudUnreachable: "nessa_cloud_unreachable",
  SignedOutByNessaCloud: "signed_out_by_nessa_cloud",
  NessaCloudStorageUnavailable: "nessa_cloud_storage_unavailable",
  NessaCloudAuditUnavailable: "nessa_cloud_audit_unavailable",
} as const
export type NessaCloudSignInCause =
  (typeof NessaCloudSignInCause)[keyof typeof NessaCloudSignInCause]
/** State of the gateway's active or last-failed Nessa Cloud sign-in attempt. */
export interface NessaCloudSignInState {
  /** Waiting for the browser to return to the local callback, or failed on the last attempt. */
  state: "waiting" | "failed"
  /** While waiting, and only for the person who started it: the Nessa Cloud sign-in page to open in the external browser. */
  url?: string
  /** When failed: why the attempt ended without saving a connection. */
  cause?: NessaCloudSignInCause
  /** When failed because this computer could not save the connection or its record: the id of the sign-in's run, shown to the person as the error code. */
  runId?: string
}
/** Secret-free Nessa Cloud account status. */
export interface NessaCloudStatus {
  /** Locked when the vault is locked, disconnected when no Nessa Cloud account is saved, or connected. */
  state: "locked" | "disconnected" | "connected"
  /** Present when state is connected. */
  account?: NessaCloudAccount
  /** Present when a sign-in is waiting for the browser or last ended in failure. */
  signIn?: NessaCloudSignInState
  /** Present when state is connected: whether this gateway is on the account's device list, so a phone signed in to the same account can find it. */
  directory?: NessaCloudDirectoryState
}
/** This gateway's place on the Nessa Cloud account device list. */
export interface NessaCloudDirectoryState {
  /** Listed when the account's device list holds this gateway's current record. */
  state: "listed" | "notListed"
  /** When the current record was last listed, Unix milliseconds. Present when state is listed. */
  listedAtMs?: number
  /** Why it is not listed. Present when state is notListed: native linking is off, no relay is served, the last attempt failed (it is tried again), or it has not been listed yet. */
  reason?: "linkingOff" | "noRelay" | "failed" | "pending"
}
/** Webhook sender preset determining which signature header and payload extractor the gateway applies locally. */
export const NessaCloudHookProvider = {
  Github: "github",
  GithubApp: "github_app",
  Linear: "linear",
  Stripe: "stripe",
  Sentry: "sentry",
  Custom: "custom",
} as const
export type NessaCloudHookProvider =
  (typeof NessaCloudHookProvider)[keyof typeof NessaCloudHookProvider]
/** Whether the gateway follows its webhook inbox at Nessa Cloud over a live connection. */
export const NessaCloudHooksStreamState = {
  Idle: "idle",
  Connecting: "connecting",
  Live: "live",
  Reconnecting: "reconnecting",
} as const
export type NessaCloudHooksStreamState =
  (typeof NessaCloudHooksStreamState)[keyof typeof NessaCloudHooksStreamState]
/** Why a webhook was set aside. given_up: Nessa Cloud no longer had it, so nobody read it. no_signing_secret: it came before the sending service's signing secret was given. turn_unconfirmed: a turn may have started, so look in the chat before sending it again. */
export const NessaCloudDeadLetterReason = {
  GivenUp: "given_up",
  UnknownHook: "unknown_hook",
  CannotBeOpened: "cannot_be_opened",
  Unreadable: "unreadable",
  NoSigningSecret: "no_signing_secret",
  MissingSignature: "missing_signature",
  DuplicateSignature: "duplicate_signature",
  InvalidSignature: "invalid_signature",
  StaleTimestamp: "stale_timestamp",
  BudgetExceeded: "budget_exceeded",
  UnauthorizedCreator: "unauthorized_creator",
  SessionUnavailable: "session_unavailable",
  TurnRefused: "turn_refused",
  TurnUnconfirmed: "turn_unconfirmed",
  EventIdReused: "event_id_reused",
} as const
export type NessaCloudDeadLetterReason =
  (typeof NessaCloudDeadLetterReason)[keyof typeof NessaCloudDeadLetterReason]
/** Typed Nessa Cloud encrypted webhook management refusals. No code or diagnostic contains secret values. */
export const NessaCloudHooksErrorCode = {
  VaultLocked: "vault_locked",
  CloudNotSetUp: "cloud_not_set_up",
  CloudNotConnected: "cloud_not_connected",
  HookLimitReached: "hook_limit_reached",
  HookNotFound: "hook_not_found",
  DeadLetterNotFound: "dead_letter_not_found",
  SessionNotFound: "session_not_found",
  NotAllowed: "not_allowed",
  WebhooksPaused: "webhooks_paused",
  CloudUnreachable: "cloud_unreachable",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type NessaCloudHooksErrorCode =
  (typeof NessaCloudHooksErrorCode)[keyof typeof NessaCloudHooksErrorCode]
/** Secret-free summary of a registered encrypted incoming webhook. */
export interface NessaCloudHookSummary {
  /** Nessa Cloud's identifier of the webhook address (hook_...). */
  hookId: string
  /** Human-readable webhook label shown in Settings. */
  label: string
  /** Provider signature verifier and payload extractor preset bound to this hook. */
  provider: NessaCloudHookProvider
  /** Target Nessa session receiving verified turns from this webhook. */
  sessionId: string
  /** Address at Nessa Cloud that another service sends to. Whoever knows it can send, so it is a secret. */
  url: string
  /** Unix timestamp in seconds when this webhook was registered. */
  createdAtSeconds: number
  /** Unix timestamp in seconds when this webhook last admitted a verified session turn. */
  lastDeliveredAtSeconds?: number
  /** Total count of verified turns admitted into the target session by this webhook. */
  deliveredCount: number
  /** True until the signing secret that the sending service made is given with webhooks.setSigningSecret. Webhooks that arrive before that are set aside. */
  needsSigningSecret: boolean
}
/** Current Nessa Cloud webhook connection, stream state, and registered hooks. */
export interface NessaCloudHooksListResult {
  /** Locked when the vault is locked, disconnected when Nessa Cloud is not signed in, or connected. */
  state: "locked" | "disconnected" | "connected"
  /** Lifecycle state of the gateway's outbound encrypted webhook inbox stream. */
  streamState: NessaCloudHooksStreamState
  /** All encrypted incoming webhooks stored on this gateway. */
  items: NessaCloudHookSummary[]
}
/** Make a webhook address at Nessa Cloud bound to a target session. */
export interface WebhooksCreateParams {
  /** Human-readable name for the new webhook. */
  label: string
  /** Provider signature verification and payload formatting preset. */
  provider: NessaCloudHookProvider
  /** Existing writable session that will receive verified webhook turns. */
  sessionId: string
}
/** New webhook address, and its signing secret when the gateway made it. */
export interface WebhooksCreateResult {
  /** Secret-free summary of the newly created webhook. */
  hook: NessaCloudHookSummary
  /** The signing secret the gateway made, to paste into the sending service. Never returned again. Left out for services that make their own (stripe, linear, sentry) and for github_app, which Nessa Cloud signs. */
  signingSecret?: string
  /** HTTP header that carries the sender's signature, checked on this gateway. */
  signatureHeader: string
}
/** Remove a webhook address. */
export interface WebhooksRevokeParams {
  /** Webhook address to remove. It leaves the list at once. */
  hookId: string
}
/** Give the signing secret that the sending service made. Refused for github_app, which Nessa Cloud signs. */
export interface WebhooksSetSigningSecretParams {
  /** Webhook address whose signing secret this is. */
  hookId: string
  /** The signing secret as the sending service shows it. Never returned by any method. */
  signingSecret: string
}
/** One webhook that was set aside, or a number of them that Nessa Cloud gave up on. */
export interface NessaCloudDeadLetter {
  /** Identifier of this entry on this gateway. */
  deadLetterId: string
  /** Webhook address it came to. Absent for given_up, and for an entry about several addresses. */
  hookId?: string
  /** Label of that address, when this gateway still has it. */
  hookLabel?: string
  /** Sending service of that address, when this gateway still has it. */
  provider?: NessaCloudHookProvider
  /** Chat it was sent to, where a turn may have started. */
  sessionId?: string
  /** How many webhooks this entry is about, at most. Webhooks set aside for the same reason share one entry when the same address sent them or when room is short. */
  count: number
  /** Unix timestamp in seconds when the newest of them arrived, or for given_up when this gateway found out. */
  atSeconds: number
  /** Why it was set aside. */
  reason: NessaCloudDeadLetterReason
}
/** Webhooks that were set aside, newest last. */
export interface NessaCloudDeadLettersResult {
  /** The newest webhooks that were set aside. */
  items: NessaCloudDeadLetter[]
}
/** Dismiss one local webhook dead-letter entry. */
export interface WebhooksRemoveDeadLetterParams {
  /** Dead-letter entry identifier to remove from the local ring. */
  deadLetterId: string
}
/** The committed selection required before admitting new work. */
export interface SessionExpectedSelection {
  /** The agent expected to run this session. A different agent is refused with selection_changed. */
  agent: string
  /** Exact model identifier within the session provider. */
  model: string
}
/** A switch receipt includes the committed approval mode exactly when applied. */
export interface SessionsSetAgentResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether the requested change was applied or already acknowledged. */
  applied: boolean
  /** Approval preset committed by this switch. */
  approvalMode?: ApprovalMode
}
/** Why the gateway refused a directory method; nothing changed. invalid_request: the query is longer than 128 characters or has control characters, or after is not a cursor a page answered. not_supported: this gateway runs no organization link. unavailable: the gateway holds no enterprise view yet, or (enterprise.listTeams of the caller's own organization) the registry could not be read. not_allowed (not in this list, shared by every method): a paired device asked; the directory is for the person's own window. directory_view_too_old: the held view is older than its maximum age, so it may still list people who are no longer findable; the gateway is fetching a newer one, ask again. page_expired: the view held now is older than the one the search's first page was read from, or a person the query matches has changed since that view (a rename moves their place in the order), so reading on could repeat or skip them; start the search again without after. */
export const DirectoryErrorCode = {
  InvalidRequest: "invalid_request",
  NotSupported: "not_supported",
  Unavailable: "unavailable",
  DirectoryViewTooOld: "directory_view_too_old",
  PageExpired: "page_expired",
} as const
export type DirectoryErrorCode =
  (typeof DirectoryErrorCode)[keyof typeof DirectoryErrorCode]
/** Why this gateway vouches for nobody in visitors.attest, or lists no offers in visitors.listOffers; nothing was sealed, and a refused vouch is recorded when the journal can be written. not_active_member: the caller is no active member of this organization in the enterprise. not_a_person: only a person's own window may ask. sharing_in_off: this organization takes nothing shared from others. target_has_no_origin: the organization has no address to visit. target_not_joined: toward is not another organization of this enterprise. view_too_old: this gateway holds no enterprise view, or one past its maximum age; ask again. */
export const VisitorStatementErrorCode = {
  NotActiveMember: "not_active_member",
  NotAPerson: "not_a_person",
  SharingInOff: "sharing_in_off",
  TargetHasNoOrigin: "target_has_no_origin",
  TargetNotJoined: "target_not_joined",
  ViewTooOld: "view_too_old",
} as const
export type VisitorStatementErrorCode =
  (typeof VisitorStatementErrorCode)[keyof typeof VisitorStatementErrorCode]
/** Why a chat's grants were not changed or read. capabilities_refused: the policy does not let this party comment or drive; details.policies are the ids of the policies that refused. session_deleted: a deleted chat takes no new grant; one can still be taken away. session_not_found: the caller has no such chat. unavailable: the grants could not be read or saved; try again. not_supported: this gateway runs no chats. revision_moved: the grant is no longer at ifRevision. device_not_paired: the credential is no active paired device, peer gateway or registered webhook of the chat's owner that may read. */
export const DeviceGrantErrorCode = {
  CapabilitiesRefused: "capabilities_refused",
  SessionDeleted: "session_deleted",
  SessionNotFound: "session_not_found",
  Unavailable: "unavailable",
  NotSupported: "not_supported",
  RevisionMoved: "revision_moved",
  DeviceNotPaired: "device_not_paired",
} as const
export type DeviceGrantErrorCode =
  (typeof DeviceGrantErrorCode)[keyof typeof DeviceGrantErrorCode]
/** A folder on this computer that every chat of a project may read and change, also from another machine. */
export interface LinkedFolder {
  /** The folder's canonical path. */
  path: string
}
/** The folders linked to one project. */
export interface LinkedFolderList {
  /** The folders, in the order of their paths. */
  items: LinkedFolder[]
}
/** List the folders linked to a project (linkedFolders.list). */
export interface LinkedFoldersListParams {
  /** The project. */
  projectId: string
}
/** Let every chat of a project read and change a folder on this computer, also from another machine (linkedFolders.add). Every use is decided by Cedar and recorded. Only who may change the project's settings links, and not from a paired device. */
export interface LinkedFoldersAddParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The project. */
  projectId: string
  /** The folder, as a whole path. */
  path: string
}
/** Take a linked folder back from a project (linkedFolders.remove). A folder that isn't linked is passed over. */
export interface LinkedFoldersRemoveParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The project. */
  projectId: string
  /** The folder, as a whole path. */
  path: string
}
/** Say yes or no to a chat that waits for a folder (folderAsks.answer). Yes links the folder to the chat's project. */
export interface FolderAsksAnswerParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The question, as sessionPlaces.list shows it. */
  askId: string
  /** Whether the project's chats may use the folder. */
  allow: boolean
}
/** Why a project's linked folders could not be read or changed. folder_ask_gone: the chat no longer waits for an answer. too_many_folders: the project's linked folders no longer fit in one list. path_not_found: there is no such folder. not_a_folder: the path is not a folder. folder_not_supported: the folder's path is not text. unavailable: they could not be read or saved, or the decision could not be recorded. */
export const LinkedFolderErrorCode = {
  FolderAskGone: "folder_ask_gone",
  TooManyFolders: "too_many_folders",
  NotAFolder: "not_a_folder",
  PathNotFound: "path_not_found",
  FolderNotSupported: "folder_not_supported",
  Unavailable: "unavailable",
} as const
export type LinkedFolderErrorCode =
  (typeof LinkedFolderErrorCode)[keyof typeof LinkedFolderErrorCode]
/** Why the gateway refused folderGrants.set, folderGrants.revoke or folderGrants.list. unavailable: the grants or the pairing could not be read or saved, or the decision could not be recorded; when the answer says so, a change may have been saved. path_not_found: there is no such folder. not_a_folder: the path is not a folder. folder_not_supported: the folder's path is not text. request_reused: the request id was used for something else. device_not_paired: no device is paired with that credential. */
export const FolderGrantErrorCode = {
  Unavailable: "unavailable",
  NotAFolder: "not_a_folder",
  PathNotFound: "path_not_found",
  RequestReused: "request_reused",
  DeviceNotPaired: "device_not_paired",
  FolderNotSupported: "folder_not_supported",
} as const
export type FolderGrantErrorCode =
  (typeof FolderGrantErrorCode)[keyof typeof FolderGrantErrorCode]
/** Find people across the enterprise by name or email, a page at a time. */
export interface EnterpriseSearchPeopleParams {
  /** Text to find in a person's name or verified email, case ignored, surrounding spaces ignored; empty finds everyone. */
  query: string
  /** The after of the previous page, to read the next one; left out or null for the first page. A page always starts strictly after it in the view held then, so a person never comes back on a later page; every after of one search keeps the revision of the view its first page was read from, and when a person the query matches changed after that view, the page is refused with page_expired. */
  after?: string | null
}
/** An organization a person is a member of, as the held view lists it. */
export interface DirectoryOrganization {
  /** The organization's id. */
  organization: string
  /** What the organization is called. */
  name: string
}
/** A person the held view holds. */
export interface DirectoryPerson {
  /** The person's enterprise id (PersonId). */
  person: string
  /** The person's name at the enterprise. */
  name: string
  /** The verified email the enterprise holds, or null when it holds none. */
  email: string | null
  /** The person's standing at the enterprise; a removed person is never listed. */
  standing: "active" | "suspended"
  /** The person's organizations the caller may see: the caller's own organization first, then Joined organizations that are Listed; never a Hidden one. Empty for someone the caller's organization shares with whose only organizations are Hidden. At most 32. */
  organizations: DirectoryOrganization[]
}
/** One page of enterprise.searchPeople, sorted by name and then person id, read from the enterprise view the gateway holds: only people that view holds (the caller's organization's members, members of Joined Listed organizations, and people the caller's organization shares with). */
export interface EnterpriseSearchPeopleResult {
  /** At most 32 people; fewer when the next would not fit one frame. */
  items: DirectoryPerson[]
  /** Pass it back as after for the next page; null on the last page. */
  next: string | null
}
/** List one organization's teams. */
export interface EnterpriseListTeamsParams {
  /** The caller's own organization, or another organization of the enterprise. */
  organization: string
}
/** A team of an organization. */
export interface DirectoryTeam {
  /** The team's group id in its organization. */
  group: string
  /** The team's name. */
  name: string
  /** Every member, the team's sub-teams included, by enterprise id. For the caller's own organization: its members now, as its registry holds them, except one the enterprise has not bound yet. For another organization: null unless the caller's organization shares with the team. */
  members: string[] | null
}
/** An organization's teams, sorted by name. The caller's own organization's teams come from its registry; another organization's only while the held view names them, which it does while that organization is Joined and Listed, so a Hidden or unknown organization answers no teams. */
export interface EnterpriseListTeamsResult {
  /** The teams that fit the answer. */
  items: DirectoryTeam[]
  /** False when teams were left out because the answer would not fit one frame. */
  complete: boolean
}
/** Where the next page of a list starts. Opaque: pass back exactly what the previous page answered. One the owner cannot read any more is refused invalid_request, and the reader starts again from the first page. A page also ends, with next present, before its rows pass its answer's x-pageBytes. */
export type ListCursor = string
/** One folder of artifacts: 128 random bits as 32 lowercase hexadecimal digits. Never reused. */
export type ArtifactFolderId = string
/** Why the gateway refused to read what an artifact holds, or to comment on it or record a new version. artifact_not_found and session_not_found also answer for one the caller may not reach, and session_not_found for a chat that was deleted. capabilities_refused: the chat is one another gateway shares, and it can't be changed from here. comment_target_gone: the artifact, or the comment that was answered, is no longer there. quota: the artifact holds as many comments, or the gateway as many bytes, as it keeps. rate_limited: the person wrote too many comments in a minute. request_reused: the request id was already used for something else. revision_moved: a newer version came after ifVersion. replace_required: someone else changed the same text since ifVersion. not_a_document: only a markdown or HTML artifact can be revised. version_limit_reached: the artifact has as many versions as the gateway keeps. attachment_not_found: the uploaded bytes are not held. */
export const ArtifactErrorCode = {
  ArtifactNotFound: "artifact_not_found",
  SessionNotFound: "session_not_found",
  CapabilitiesRefused: "capabilities_refused",
  CommentTargetGone: "comment_target_gone",
  Quota: "quota",
  RateLimited: "rate_limited",
  RequestReused: "request_reused",
  RevisionMoved: "revision_moved",
  ReplaceRequired: "replace_required",
  NotADocument: "not_a_document",
  VersionLimitReached: "version_limit_reached",
  AttachmentNotFound: "attachment_not_found",
} as const
export type ArtifactErrorCode = (typeof ArtifactErrorCode)[keyof typeof ArtifactErrorCode]
/** Why the gateway refused to change or list artifacts and folders. artifact_not_found, folder_not_found, project_not_found and session_not_found also answer for one the caller may not reach. revision_moved: it changed since the caller read it. folder_cycle: a folder can't go inside itself or a folder it holds. different_owner: a folder holds only what its own owner, a person or a team, has. type_changed: a new name keeps the artifact's type, which its extension says. library_limit_reached: the owner has as many folders, or folders inside each other, as the gateway keeps. artifact_storage_full: the artifacts hold as many bytes as the gateway keeps. link_limit_reached: the chat links as many artifacts as it may. request_reused: the request id was already used for something else. unavailable: the store did not answer, so a change may have been made; the same request again answers what became of it. */
export const LibraryErrorCode = {
  InvalidRequest: "invalid_request",
  ArtifactNotFound: "artifact_not_found",
  FolderNotFound: "folder_not_found",
  ProjectNotFound: "project_not_found",
  SessionNotFound: "session_not_found",
  RevisionMoved: "revision_moved",
  FolderCycle: "folder_cycle",
  DifferentOwner: "different_owner",
  TypeChanged: "type_changed",
  LibraryLimitReached: "library_limit_reached",
  ArtifactStorageFull: "artifact_storage_full",
  LinkLimitReached: "link_limit_reached",
  RequestReused: "request_reused",
  Unavailable: "unavailable",
} as const
export type LibraryErrorCode = (typeof LibraryErrorCode)[keyof typeof LibraryErrorCode]
/** Where an artifact or folder is: in a folder, or at the top of a project, or, with neither, at the top of the Library outside any project. Naming both is refused invalid_request, since a folder is already in one place. */
export interface ArtifactPlace {
  /** The folder it is directly in. */
  folderId?: ArtifactFolderId
  /** The project whose top it is at. */
  projectId?: string
}
/** An artifact's name and place after a change. */
export interface ArtifactPlacement {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Its name. */
  name: string
  /** Where it is. */
  place: ArtifactPlace
  /** The artifact's change number: the owner counts every change to it. Apply an answer only when its number is higher than the one shown. */
  revision: number
}
/** Make an artifact without a chat. It is a document that holds one empty line, so only a Markdown name is allowed (invalid_request otherwise). It belongs to the owner of the folder or project it is made in, and to the caller elsewhere. The same request again answers the same artifact, as it is then. */
export interface ArtifactsCreateBlankParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Its file name. */
  name: string
  /** Where to put it. */
  place: ArtifactPlace
}
/** Rename an artifact. Its id, versions, comments and links stay. */
export interface ArtifactsRenameParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The artifact's name when the caller began to type the new one. Another name since then refuses the call revision_moved and changes nothing. */
  ifName: string
  /** The new name. */
  name: string
}
/** Put an artifact somewhere else. Two moves are ordered by the gateway, and the later one stands. */
export interface ArtifactsMoveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Where to put it. */
  place: ArtifactPlace
}
/** Delete an artifact with all its versions and comments, whichever chats link to it. A published page of it stays until pages.unpublish. */
export interface ArtifactsDeleteParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
}
/** Acknowledgement for a change that leaves nothing to show. */
export interface LibraryChangeResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** True when this request made the change, or made it earlier; false when it was already so. */
  applied: boolean
}
/** List the chats that link to an artifact and that the caller may read, the one that made it first. */
export interface ArtifactsListSessionsParams {
  /** The artifact. */
  artifactId: ArtifactId
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One chat that links to an artifact. */
export interface ArtifactSession {
  /** The chat. */
  sessionId: string
  /** Its title. Absent when none is on record. */
  title?: string
  /** Whether the artifact was made in it. */
  made: boolean
  /** When it was linked, in milliseconds since the Unix epoch. */
  linkedAtMs: number
}
/** One page of the chats that link to an artifact. Empty when every one was deleted. */
export interface ArtifactsListSessionsResult {
  /** The artifact. */
  artifactId: ArtifactId
  /** This page's chats. */
  items: ArtifactSession[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Link a chat to an artifact, so the chat's agent can read and edit it and Show chat opens that chat (artifacts.linkSession), or end that link (artifacts.unlinkSession). The artifact and the chat both stay. Linking is for the artifact's owner, into a chat they may act in; the chat's owner may also end a link. */
export interface ArtifactLinkParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The chat to link or unlink. */
  sessionId: string
}
/** Follow one artifact, without following a chat's messages. Where it stands is told at once and each time it changed. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface ArtifactsFollowParams {
  followId: FollowId
  /** The chat it is followed through, by whoever may read that chat. Absent, the gateway uses any way the caller may reach the artifact. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** The artifact. */
  artifactId: ArtifactId
}
/** Where a followed artifact stands. Several changes made close together come as one. */
export interface ArtifactsFollowed {
  /** Its newest version. */
  version: ArtifactVersion
  /** The artifact's change number: the owner counts every change to it. Apply an answer only when its number is higher than the one shown. */
  revision: number
}
/** One folder. */
export interface ArtifactFolder {
  /** The folder. */
  folderId: ArtifactFolderId
  /** Its name. */
  name: string
  /** Where it is. */
  place: ArtifactPlace
  /** The project it is in, however deep inside other folders. Absent outside every project. */
  projectId?: string
  /** Whose it is: own, or group for one a team of the caller has. It holds only what the same owner has. */
  reach: ArtifactReach
  /** The folder's change number: the owner counts every change to it. Apply an answer only when its number is higher than the one shown. */
  revision: number
}
/** A folder's name and place after a change. */
export interface FolderPlacement {
  /** The folder. */
  folderId: ArtifactFolderId
  /** Its name. */
  name: string
  /** Where it is. */
  place: ArtifactPlace
  /** The folder's change number: the owner counts every change to it. Apply an answer only when its number is higher than the one shown. */
  revision: number
}
/** List the folders the caller may read, at any depth, everywhere or in one project. Each names where it is. A page can hold fewer folders while next is present: page on next, never on the count. */
export interface FoldersListParams {
  /** Only folders in this project. */
  projectId?: string
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of folders, in the order they were made. */
export interface FoldersListResult {
  /** This page's folders. */
  items: ArtifactFolder[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Make a folder. */
export interface FoldersCreateParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Its name. */
  name: string
  /** Where to put it. */
  place: ArtifactPlace
}
/** Rename a folder. */
export interface FoldersRenameParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The folder. */
  folderId: ArtifactFolderId
  /** The folder's name when the caller began to type the new one. Another name since then refuses the call revision_moved and changes nothing. */
  ifName: string
  /** The new name. */
  name: string
}
/** Put a folder, with everything in it, somewhere else. Two moves are ordered by the gateway, and the later one stands unless it would put a folder inside itself (folder_cycle). */
export interface FoldersMoveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The folder. */
  folderId: ArtifactFolderId
  /** Where to put it. */
  place: ArtifactPlace
}
/** Delete a folder. What it held moves to where the folder was; no artifact is deleted. */
export interface FoldersDeleteParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The folder. */
  folderId: ArtifactFolderId
}
/** The folder after a change. */
export interface FolderChangeResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The folder. */
  folder: FolderPlacement
}
/** One doc joined on one connection. It ends with docs.leave, with docs.followEnded, or when the connection closes. */
export type DocLiveId = string
/** Why the gateway refused a live doc method. not_supported: this gateway knows the method and its part of the work is not built yet; nothing was read or changed, and asking again answers the same until the gateway is updated. artifact_not_found also answers for one the caller may not open. not_a_document: only Markdown documents can be edited live. read_only: the caller may read this doc and not change it. missing_changes: the change builds on others the gateway does not have; join again with what you have. invalid_change: the bytes are not a Yjs update of this doc. doc_too_large: the doc would be larger than a document may be. live_limit_reached: as many docs, or people in one doc, are joined as the gateway keeps. live_ended: this connection holds no such joined doc; join again. version_limit_reached: the artifact holds as many versions as it may, or there is no storage left for another; what was typed stays in the doc. */
export const DocErrorCode = {
  NotSupported: "not_supported",
  ArtifactNotFound: "artifact_not_found",
  NotADocument: "not_a_document",
  ReadOnly: "read_only",
  MissingChanges: "missing_changes",
  InvalidChange: "invalid_change",
  DocTooLarge: "doc_too_large",
  LiveLimitReached: "live_limit_reached",
  LiveEnded: "live_ended",
  VersionLimitReached: "version_limit_reached",
} as const
export type DocErrorCode = (typeof DocErrorCode)[keyof typeof DocErrorCode]
/** Join a doc on this connection, to see it change and to change it. */
export interface DocsJoinParams {
  /** The artifact. */
  artifactId: ArtifactId
  /** The Yjs state vector of what the caller already holds, when it joins again; the state then carries only what is missing. */
  have?: string
}
/** The joined doc. Read every part of its state with docs.getPart, then apply it whole. What changes meanwhile follows as docs.changed events. */
export interface DocsJoinResult {
  /** The joined doc. */
  liveId: DocLiveId
  /** The number the caller writes as, minted for this join. The window uses it as its Yjs client id. */
  writerId: number
  /** Whether the caller may change the doc now. Cedar is asked again on every change. */
  canWrite: boolean
  /** How many changes the state holds. The next change, by anyone, has seq head + 1. */
  head: number
  /** How many parts the state has. */
  parts: number
}
/** Ask whether the caller may keep a copy of one live doc on their computer, and for writer numbers to type with while there is no connection. */
export interface DocsKeepParams {
  /** The artifact. */
  artifactId: ArtifactId
  /** How many writer numbers the caller wants. None are given to someone who may only read. */
  numbers: number
}
/** The caller may read the doc. Someone who may not is refused with artifact_not_found. */
export interface DocsKeepResult {
  /** Whether the caller may change the doc. */
  canWrite: boolean
  /** Yjs client ids that were never given out before, for this caller only. */
  writers: number[]
}
/** The key that locks what the caller's computers keep of live docs. It is the same every time for one person, and nobody else gets it. It says nothing about which artifacts exist or may be opened. */
export interface DocsGetPersonKeyResult {
  /** 32 bytes, standard base64 with padding. */
  key: string
}
/** Read one part of the state docs.join answered, as it was at head. */
export interface DocsGetPartParams {
  /** The joined doc. */
  liveId: DocLiveId
  /** Which part, from 0. */
  part: number
}
/** One part of the state. */
export interface DocsGetPartResult {
  /** The part, at most 32 KiB, standard base64 with padding. */
  data: string
}
/** Send a Yjs update, or the next piece of one. Wait for each piece's answer before the next. A refusal of any piece discards the pieces kept, so the update starts again from piece 0. The whole update is answered once saved, and sending a whole update twice is harmless. */
export interface DocsChangeParams {
  /** The joined doc. */
  liveId: DocLiveId
  /** At most 32 KiB of the update, standard base64 with padding. */
  data: string
  /** Which piece this is, from 0. 0 discards any unfinished update before it; any other number than the next is refused invalid_change. */
  piece: number
  /** True when the next one goes on with the same Yjs update. Absent when this ends it. */
  more?: boolean
}
/** The change was saved, or the piece was kept. */
export interface DocsChangeResult {
  /** The saved change's place in the doc. The sender gets no docs.changed for it and counts this as that place. Absent when a piece was kept and more follow, or when the doc already held the whole change. */
  seq?: number
}
/** person: someone of this organization. agent: an agent working for one. invited: a Nessa user from elsewhere whom the owner added. guest: someone without an account. */
export const DocPersonKind = {
  Person: "person",
  Agent: "agent",
  Invited: "invited",
  Guest: "guest",
} as const
export type DocPersonKind = (typeof DocPersonKind)[keyof typeof DocPersonKind]
/** Who is in a doc. */
export interface DocPerson {
  /** What they are. */
  kind: DocPersonKind
  /** The name to show. */
  name: string
  /** The person, or whom the agent works for, by principal id. Absent for someone from elsewhere. */
  person?: string
}
/** Say where the caller's cursor or selection is. The others see it now, and it is never stored. */
export interface DocsSetPresenceParams {
  /** The joined doc. */
  liveId: DocLiveId
  /** At most 1 KiB, standard base64 with padding. */
  data: string
}
/** Make a version of the doc as it is now, unless nothing changed since the newest one. */
export interface DocsSaveVersionParams {
  /** The joined doc. */
  liveId: DocLiveId
}
/** The doc's newest version. */
export interface DocsSaveVersionResult {
  /** Its newest version. */
  version: ArtifactVersion
}
/** Leave the doc on this connection. Changes already answered stay. */
export interface DocsLeaveParams {
  /** The joined doc. */
  liveId: DocLiveId
}
/** One change to a joined doc, or the next piece of one. The sender of a change gets its seq in the answer instead, and that answer may arrive after later changes. A seq still missing once every change sent was answered means joining again with what you have. */
export interface DocChanged {
  /** The joined doc. */
  liveId: DocLiveId
  /** The change's place in the doc, the same for every piece of it. */
  seq: number
  /** At most 32 KiB of the Yjs update, standard base64 with padding. */
  data: string
  /** True when the next one goes on with the same Yjs update. Absent when this ends it. */
  more?: boolean
  /** Who made it. */
  by: DocPerson
}
/** Someone else in the doc: that they are here, where they are, or that they left. After a join one arrives for each person already here, then one for each who comes, moves or leaves. The caller is never told of itself. */
export interface DocPresence {
  /** The joined doc. */
  liveId: DocLiveId
  /** The number they write as. */
  writerId: number
  /** Who they are. */
  by: DocPerson
  /** False when they left. It is the last one for that writerId. */
  here: boolean
  /** Their cursor or selection, standard base64 with padding. Absent while they have none, or when they left. */
  data?: string
}
/** Why a joined doc ended. access_ended: the caller may not open it any more. removed: the artifact was deleted. behind: this connection fell too far behind. reload: the gateway read the doc again from its store. After behind and reload, join again. */
export const DocEndReason = {
  AccessEnded: "access_ended",
  Removed: "removed",
  Behind: "behind",
  Reload: "reload",
} as const
export type DocEndReason = (typeof DocEndReason)[keyof typeof DocEndReason]
/** The joined doc's last event. Nothing of it follows. */
export interface DocEnded {
  /** The joined doc. */
  liveId: DocLiveId
  /** Why. */
  reason: DocEndReason
}
/** One page on Nessa pages, as Nessa pages names it. It stays through every release, take-down and change of address. */
export type CloudPageId = string
/** One whole version of a page, as Nessa pages names it. */
export type CloudReleaseId = string
/** Why a page was not published, read or changed. not_supported: this gateway knows the method and its part of the work is not built yet; nothing was read or changed, and asking again answers the same until the gateway is updated. vault_locked: unlock the vault first. cloud_not_set_up: this gateway runs without Nessa Cloud. cloud_not_connected: no Nessa Cloud account is signed in here. cloud_unreachable: Nessa Cloud could not be reached, and nothing people see was changed. account_key_missing: this computer has not been approved for the account's key, which private pages need. username_needed: the account has no username yet, so it has no addresses. folder_not_found, project_not_found and library_limit_reached: the Library here can't take the artifact a page would make. version_limit_reached: the artifact here holds as many versions as it may. unpublished_versions: the artifact here has versions that were never published, and checking out would hide them. page_not_found also answers for a page the account may not see. release_not_found and save_not_found: that release or earlier copy is gone. page_changed: what the request names changed since the caller read it, such as another builder publishing first; details is a PageChangedDetails when it was the page. access_changed: another computer made the page public or private, or a move to private from here was never confirmed, and nothing is sent until pages.setAccess says here which it should be. shared_content_stays: the page is an app with shared content, and this gateway can't move that between public and private; nothing was changed, and Page says so in accessFixed. address_taken: another page holds that address, or once did. not_publishable: this kind of artifact can't be a page. copies_off: the page's owner does not let people copy it. page_too_large: the version is bigger than one page may be. page_limit_reached: one of the account's limits does not allow it; details is a CloudLimitDetails when Nessa Cloud said which, and cloud.getUsage says how much is left. publishing_paused: Nessa paused publishing, and details is a PublishingPausedDetails that says for whom; what is published stays. page_stopped: Nessa stopped this page, and nothing can be published to it. not_live: the page is not up, so it can't be taken down. page_role_too_low: the account's role on this page does not allow it. already_published: the artifact has a page; name it with pageId. already_invited: that email is on the page's list; change that person instead. publish_unconfirmed: Nessa pages did not answer, so it is not known whether the change was made; the same request again finds out and never makes it twice. When others changed the page since, it may stay unknown: read the page. request_reused: the request id was already used for something else. unavailable: this gateway could not read or keep its own record; applied says whether anything changed. audit_unavailable: the change's record could not be written, so it was not made. */
export const PageErrorCode = {
  NotSupported: "not_supported",
  VaultLocked: "vault_locked",
  CloudNotSetUp: "cloud_not_set_up",
  CloudNotConnected: "cloud_not_connected",
  CloudUnreachable: "cloud_unreachable",
  AccountKeyMissing: "account_key_missing",
  UsernameNeeded: "username_needed",
  ArtifactNotFound: "artifact_not_found",
  FolderNotFound: "folder_not_found",
  ProjectNotFound: "project_not_found",
  LibraryLimitReached: "library_limit_reached",
  VersionLimitReached: "version_limit_reached",
  UnpublishedVersions: "unpublished_versions",
  PageNotFound: "page_not_found",
  ReleaseNotFound: "release_not_found",
  SaveNotFound: "save_not_found",
  PersonNotFound: "person_not_found",
  DraftNotFound: "draft_not_found",
  PageChanged: "page_changed",
  AccessChanged: "access_changed",
  SharedContentStays: "shared_content_stays",
  AddressTaken: "address_taken",
  NotPublishable: "not_publishable",
  CopiesOff: "copies_off",
  PageTooLarge: "page_too_large",
  PageLimitReached: "page_limit_reached",
  PublishingPaused: "publishing_paused",
  PageStopped: "page_stopped",
  NotLive: "not_live",
  PageRoleTooLow: "page_role_too_low",
  AlreadyPublished: "already_published",
  AlreadyInvited: "already_invited",
  PublishUnconfirmed: "publish_unconfirmed",
  RequestReused: "request_reused",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type PageErrorCode = (typeof PageErrorCode)[keyof typeof PageErrorCode]
/** public: anyone with the address can open it, and there is no key. link: anyone with its link can open it, and nobody finds it any other way; it is encrypted, and its key is only in the link. private: only the people on its list, encrypted end to end unless its owner lets Nessa's servers unlock it. */
export const PageAccess = { Public: "public", Link: "link", Private: "private" } as const
export type PageAccess = (typeof PageAccess)[keyof typeof PageAccess]
/** app: HTML, served as a website at its own address. doc: a Markdown document. */
export const PageKind = { App: "app", Doc: "doc" } as const
export type PageKind = (typeof PageKind)[keyof typeof PageKind]
/** What someone may do on a page, each including those after it. build: publish new releases. */
export const PageRole = {
  Owner: "owner",
  Build: "build",
  Edit: "edit",
  Comment: "comment",
  View: "view",
} as const
export type PageRole = (typeof PageRole)[keyof typeof PageRole]
/** unpublished: it holds its address and nothing went live yet. live: the address opens it. down: it was taken down, and the address says so. stopped: Nessa stopped it. */
export const PageState = {
  Unpublished: "unpublished",
  Live: "live",
  Down: "down",
  Stopped: "stopped",
} as const
export type PageState = (typeof PageState)[keyof typeof PageState]
/** One page the account owns or builds. */
export interface PageSummary {
  /** The page. */
  pageId: CloudPageId
  /** The artifact here it was published from. Absent when this gateway holds none, such as a page published from another computer. */
  artifactId?: ArtifactId
  /** What it is. */
  kind: PageKind
  /** Its title: the artifact's name here, or its address when this gateway holds none. */
  title: string
  /** Its address. For a public or private page it is the whole link to copy: a private page's has a random address and its title after #, which this gateway adds and Nessa pages is never told; the link opens the page whatever follows #. For a page that opens by its link it lets in only the people on its list; link is the one to copy. */
  url: string
  /** The whole link to copy, with the key that opens the page after #. Whoever has it can open the page. Present while access is link and this gateway could read it. */
  link?: string
  /** Whether it opens. */
  state: PageState
  /** Who can open it. */
  access: PageAccess
  /** The account's own role. */
  role: PageRole
  /** The release people see. Present while state is live. */
  release?: CloudReleaseId
  /** The version of artifactId that release holds. Absent when it was not published from here, such as by another builder. */
  artifactVersion?: ArtifactVersion
  /** When that release went live. Present with release, in milliseconds since the Unix epoch. */
  publishedAtMs?: number
  /** Counts changes to the page's release, access and options, and not to people, live settings, its draft or its keys at Nessa pages. Send it back as what was last read; to tell which of two answers is newer, compare seen. */
  revision: number
  /** This gateway's own count of what it learned about the page, whatever changed. It never goes down, also over a restart. Of two answers about one page, show the one with the higher number. */
  seen: number
}
/** What the owner allows on a page. */
export interface PageOptions {
  /** Whether people may make their own copy of it. */
  copies: boolean
  /** Whether search engines may list it. True is refused invalid_request unless the page is public, and any other access turns it off. */
  searchable: boolean
}
/** What people who are not on the list may do on a public page, or on one they opened by its link. On such a doc they can only view. */
export const PageAnyoneRole = { Edit: "edit", Comment: "comment", View: "view" } as const
export type PageAnyoneRole = (typeof PageAnyoneRole)[keyof typeof PageAnyoneRole]
/** Why a page can't be switched between public and private. */
export const PageAccessFixed = { SharedContent: "shared_content" } as const
export type PageAccessFixed = (typeof PageAccessFixed)[keyof typeof PageAccessFixed]
/** How a page is used together. */
export interface PageLive {
  /** Whether people use it together, live. Off: only the owner is live on it. */
  together: boolean
  /** What people who are not on the list may do. Absent when nothing, and always while private. A page has one address, which is also its invite link. */
  anyone?: PageAnyoneRole
  /** Counts changes to these settings alone at Nessa pages. Send it back as what was last read; to tell which of two answers is newer, compare seen. */
  revision: number
}
/** One page as its owner and builders see it. */
export interface Page {
  /** What a list shows of it. */
  summary: PageSummary
  /** What the owner allows. */
  options: PageOptions
  /** How it is used together. */
  live: PageLive
  /** Whether Nessa pages shows Made with Nessa on it, by the owner's plan. */
  badge: boolean
  /** Whether Nessa's servers can unlock it. Absent while public, when there is nothing to unlock. */
  serverUnlock?: boolean
  /** Why pages.setAccess would refuse to switch it between public and private. shared_content: it is an app with shared content, and this gateway can't move that. Absent when it can be switched. */
  accessFixed?: PageAccessFixed
  /** The draft open for testing. Absent when there is none. */
  draft?: PageDraft
}
/** One draft of a page, with test content of its own. */
export interface PageDraft {
  /** The release it shows. */
  release: CloudReleaseId
  /** Where builders and testers open it. */
  url: string
  /** The artifact here it was published from. Absent when it was not published from here. */
  artifactId?: ArtifactId
  /** The version it holds. Present with artifactId. */
  artifactVersion?: ArtifactVersion
  /** Who published it. Absent when they are not on the page's list any more, or the list could not be read. */
  by?: string
  /** When it was published, in milliseconds since the Unix epoch. */
  atMs: number
  /** Whether it holds the release that is live now. One that does not is refused by pages.restoreRelease (page_changed) until the live release is taken in. */
  hasLive: boolean
}
/** List the pages the signed-in Nessa Cloud account owns or builds. */
export interface PagesListParams {
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of the list, the newest page first. */
export interface PagesListResult {
  /** These pages. */
  items: PageSummary[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Find the page an artifact here was published as. */
export interface PagesFindByArtifactParams {
  /** The artifact. */
  artifactId: ArtifactId
}
/** The artifact's page. Absent when it was never published, or its page was deleted. */
export interface PagesFindByArtifactResult {
  /** The artifact. */
  artifactId: ArtifactId
  /** The page. */
  page?: Page
}
/** Read one page. */
export interface PagesGetParams {
  /** The page. */
  pageId: CloudPageId
}
/** The page. */
export interface PagesGetResult {
  /** The page as it is now. */
  page: Page
}
/** The page after a change. */
export interface PageChangeResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page as the change left it. */
  page: Page
}
/** A limit of the Nessa Cloud account. stored_bytes: everything it keeps, so pages, live content and synced copies together. pages: pages that are not deleted. live_bytes: the live content of one page. people_at_once: in one page. publishes_per_day and page_opens_per_day: in one UTC day. live_seconds_per_month: in one UTC month. devices: signed in at once. webhook_addresses: of one computer. */
export const CloudLimitName = {
  StoredBytes: "stored_bytes",
  Pages: "pages",
  LiveBytes: "live_bytes",
  PeopleAtOnce: "people_at_once",
  PublishesPerDay: "publishes_per_day",
  PageOpensPerDay: "page_opens_per_day",
  LiveSecondsPerMonth: "live_seconds_per_month",
  Devices: "devices",
  WebhookAddresses: "webhook_addresses",
} as const
export type CloudLimitName = (typeof CloudLimitName)[keyof typeof CloudLimitName]
/** The limit that one more would pass, as Nessa Cloud said it. Nothing already kept is removed. */
export interface CloudLimitDetails {
  /** Which limit. */
  limit: CloudLimitName
  /** How much is allowed. */
  allowed: number
  /** How much was used. */
  used: number
  /** Whether a paid tier would allow more of it for this account. */
  tierHelps: boolean
  /** Whether it is this low only because the account is new. */
  whileNew: boolean
  /** When used starts again at 0, in milliseconds since the Unix epoch. Present for limits per day or month. */
  resetsAtMs?: number
}
/** Whose publishing is paused. */
export interface PublishingPausedDetails {
  /** true: for everyone, for a while. false: for this account. */
  forEveryone: boolean
}
/** The page as it is after someone else changed it. */
export interface PageChangedDetails {
  /** This gateway's own count of what it learned about the page, whatever changed. It never goes down, also over a restart. Of two answers about one page, show the one with the higher number. */
  seen: number
  /** Counts changes to the page's release, access and options, and not to people, live settings, its draft or its keys at Nessa pages. Send it back as what was last read; to tell which of two answers is newer, compare seen. */
  revision: number
  /** The release people see now. Absent when none is live. */
  release?: CloudReleaseId
  /** That person on the page's list. Absent when they are not on it any more. */
  personId?: PagePersonId
  /** Who published that release. */
  by?: string
  /** When it went live, in milliseconds since the Unix epoch. */
  atMs?: number
}
/** What a first release needs besides the artifact. */
export interface PageFirst {
  /** The person's own part of its address; Nessa pages adds a dash and their username. Required when public. Refused invalid_request otherwise: any other page gets a random one, so its address gives no name away. */
  name?: string
  /** Who can open it. */
  access: PageAccess
  /** What the owner allows. */
  options: PageOptions
  /** Whether people use it together, live. */
  together: boolean
  /** What people who are not on the list may do. Refused invalid_request when private. */
  anyone?: PageAnyoneRole
}
/** Publish one version of an artifact as a whole release that replaces the live one at once. Exactly one of first, for an artifact with no page, and pageId with ifRevision, for a page that exists; anything else is refused invalid_request. Only the named version goes out: earlier versions and comments stay here. */
export interface PagesPublishParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The version to publish. */
  version: ArtifactVersion
  /** What changed, shown in the page's releases here. */
  note?: string
  /** For the first release. */
  first?: PageFirst
  /** The page to update. */
  pageId?: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision?: number
}
/** List a page's releases, the newest first. Nessa pages removes old ones in time. */
export interface PagesListReleasesParams {
  /** The page. */
  pageId: CloudPageId
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One release of a page. */
export interface PageRelease {
  /** The release. */
  release: CloudReleaseId
  /** The version it holds. Absent when it was not published from here. */
  artifactVersion?: ArtifactVersion
  /** What changed. Absent when nothing was said, or it was not published from here. */
  note?: string
  /** Who made it. Absent when they are not on the page's list any more, or the list could not be read. */
  by?: string
  /** When it was made, in milliseconds since the Unix epoch. */
  atMs: number
  /** When it last went live. Absent for one that never did, in milliseconds since the Unix epoch. */
  lastLiveAtMs?: number
  /** Whether it is the one people see. */
  live: boolean
}
/** One page of releases. */
export interface PagesListReleasesResult {
  /** These releases. */
  items: PageRelease[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Make an earlier release the one people see, or bring a page that was taken down back with it. What people saved in the page stays. */
export interface PagesRestoreReleaseParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision: number
  /** The release to show. */
  release: CloudReleaseId
  /** The release goes live because it is the page's draft. When someone closed or replaced that draft, the call is refused page_changed and changes nothing. */
  fromDraft?: boolean
}
/** Choose who can open a page and publish its live release again for the new access. Its list of people stays and earlier releases go. Its address changes: a public page gets the name given, and any other a new random one. Private closes it at once for everyone who is not on the list. Remove anyone who should not keep it before calling this. Until it is up again only the owner can open it. */
export interface PagesSetAccessParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision: number
  /** Who can open it. */
  access: PageAccess
  /** As PageFirst.name: required when public, and may be refused address_taken; refused invalid_request otherwise. */
  name?: string
}
/** Give a page that opens by its link a new link. The earlier one stops at once, also for people who have the page open and are not on its list. The page stays up and its key stays the same. Refused invalid_request when the page doesn't open by a link. The owner only. */
export interface PagesReplaceLinkParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision: number
}
/** Change what the owner allows on a page. */
export interface PagesSetOptionsParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision: number
  /** All of them, as they should be. */
  options: PageOptions
}
/** Change how a page is used together. It holds for everyone who has it open before this is answered. */
export interface PagesSetLiveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** PageLive.revision as the caller last read it. Another change since then refuses the call page_changed and changes nothing. */
  ifLiveRevision: number
  /** Whether people use it together, live. */
  together: boolean
  /** What people who are not on the list may do. Absent for nothing. Refused invalid_request when private. */
  anyone?: PageAnyoneRole
}
/** Let Nessa's servers unlock one private page, or stop it. The latest answer stands. Refused invalid_request while public. */
export interface PagesSetServerUnlockParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** Whether they may. */
  on: boolean
  /** True only when the person said yes to the question that names what this allows. Turning it on without it is refused not_confirmed. */
  confirmed: boolean
}
/** Take a page down. Its address stops opening it for everyone at once. The artifact here stays, and publishing again brings the page back at the same address. The owner only. */
export interface PagesUnpublishParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision: number
}
/** Delete a page for good, with everything people saved in it and all its releases. Its address is never used again. The artifact here stays. The owner only. */
export interface PagesDeleteParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision: number
}
/** The page is gone. */
export interface PagesDeleteResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
}
/** One person on one page's list, from their invite until they are removed. Inviting them again makes a new one. */
export type PagePersonId = string
/** joined: they can open it. invited: nobody has opened the page with this email yet. waiting_for_key: they have an account, and one of the owner's devices has yet to pass them the key. */
export const PagePersonState = {
  Joined: "joined",
  Invited: "invited",
  WaitingForKey: "waiting_for_key",
} as const
export type PagePersonState = (typeof PagePersonState)[keyof typeof PagePersonState]
/** Someone on a page's list. People who open a public page without an invite are not on it. */
export interface PagePerson {
  /** Their place on it. */
  personId: PagePersonId
  /** Their name, or their email while there is none. */
  name: string
  /** The address they were invited by. Only the owner and builders see it. */
  email?: string
  /** What they may do. */
  role: PageRole
  /** Whether they can open it. */
  state: PagePersonState
  /** Whether they have it open now. */
  here: boolean
  /** The number both people can compare to know the key went to the right person. Absent for a public page. */
  checkCode?: string
  /** This person's own change number: only changes to their role or state count. Of two answers about them, the higher number is newer; whether they are here comes from the list read last. */
  revision: number
}
/** List who is on a page's list, the oldest invite first. */
export interface PagesListPeopleParams {
  /** The page. */
  pageId: CloudPageId
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of people. */
export interface PagesListPeopleResult {
  /** These people. */
  items: PagePerson[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** What an invited person may do; there is one owner, and it is never given away here. */
export const PageInviteRole = {
  Build: "build",
  Edit: "edit",
  Comment: "comment",
  View: "view",
} as const
export type PageInviteRole = (typeof PageInviteRole)[keyof typeof PageInviteRole]
/** Invite someone by email. A Nessa user can open a private page once a device of the owner's has passed the key; anyone else is sent an invite to sign up first. The invitation never names a private page. The owner only. */
export interface PagesInviteParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** Their email address. */
  email: string
  /** What they may do. */
  role: PageInviteRole
}
/** Change what someone may do on a page. The owner only, and never the owner's own role. */
export interface PagesSetRoleParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** Whose role. */
  personId: PagePersonId
  /** PagePerson.revision as the caller last read it. Another change since then refuses the call page_changed and changes nothing. */
  ifPersonRevision: number
  /** What they may do. */
  role: PageInviteRole
}
/** Remove someone from a page's list. It is answered once it is closed for them. The owner only. */
export interface PagesRemovePersonParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** Who to remove. */
  personId: PagePersonId
  /** PagePerson.revision as the caller last read it. Another change since then refuses the call page_changed and changes nothing. */
  ifPersonRevision: number
}
/** The person after the change. */
export interface PagePersonResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The person. */
  person: PagePerson
}
/** They are no longer on the page. */
export interface PagesRemovePersonResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Who was removed. */
  personId: PagePersonId
}
/** Make an artifact here from a page whose owner allows copies. It is a separate app with no saved content, and publishing it makes a new page. */
export interface PagesCopyParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page's link. Whatever follows # is dropped before the link is sent, recorded or logged. */
  url: string
  /** Where to put it. */
  place: ArtifactPlace
}
/** Get a page's live release as an artifact here, to build on and publish back to the same page. An artifact already checked out here gets the release as a new version, unless it has versions that were never published (unpublished_versions). */
export interface PagesCreateArtifactParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** Whether the person was shown this page as public or private. Versions they publish leave this computer unlocked only while they saw it public and it is. Its owner's own choice (pages.setAccess) is not changed. */
  access: PageAccess
  /** Lay the live release over this version, the newest one here, though it was never published. The newer versions stay as earlier versions. A newer version than this one is refused (page_changed). Absent, versions that were never published are refused (unpublished_versions). */
  over?: ArtifactVersion
}
/** The artifact made or updated from a page. */
export interface PageArtifactResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Its version that holds the page's release. */
  version: ArtifactVersion
  /** The release it came from. */
  release: CloudReleaseId
}
/** Read how the artifact here stands to what is live on its page: before publishing, and to show that someone else published in between. */
export interface PagesGetStandingParams {
  /** The page. */
  pageId: CloudPageId
}
/** The release that is live on a page, or that was last live when the page is taken down, and who made it. */
export interface PageLiveRelease {
  /** The release. */
  release: CloudReleaseId
  /** That person on the page's list. Absent when they are not on it any more. */
  personId?: PagePersonId
  /** Their name. Absent when it is not known. */
  by?: string
  /** When it went live, in milliseconds since the Unix epoch. Absent when the page is taken down. */
  atMs?: number
}
/** How the artifact here stands to its page. */
export interface PagesGetStandingResult {
  /** The page. */
  pageId: CloudPageId
  /** This gateway's own count of what it learned about the page, whatever changed. It never goes down, also over a restart. Of two answers about one page, show the one with the higher number. */
  seen: number
  /** The artifact here this page is built from. Absent when this gateway holds none. */
  artifactId?: ArtifactId
  /** Its newest version here. Present with artifactId. */
  newest?: ArtifactVersion
  /** Whether the artifact here has the live release in it. Publishing is refused (page_changed) while it does not. True when nothing was ever live. */
  hasLive: boolean
  /** Whether the newest version here has been live on the page. */
  published: boolean
  /** The version the live release was laid over, while the result is still the newest version: what that version changed is not in it yet. Absent once a newer version is saved. */
  merging?: ArtifactVersion
  /** What is live and who made it. Absent when nothing was ever live. */
  live?: PageLiveRelease
  /** The connected account on the page's list. Absent when the list could not be read. */
  you?: PagePersonId
}
/** Publish a version for builders and testers only, replacing the draft before it. The live page and what people saved in it are untouched. */
export interface PagesPublishDraftParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The artifact. */
  artifactId: ArtifactId
  /** The version to try. */
  version: ArtifactVersion
  /** The draft it replaces, as the caller last read it; absent when none was open. Another draft opened since is refused page_changed. */
  ifDraft?: CloudReleaseId
}
/** Close the draft and delete its test content. */
export interface PagesCloseDraftParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The draft to close. Another one opened since is left alone (draft_not_found). */
  release: CloudReleaseId
}
/** One earlier copy of what people saved in a page. */
export type PageSaveId = string
/** List the earlier copies of what people saved in a page, the newest first. Releases are separate: they hold the app, not its content. */
export interface PagesListSavesParams {
  /** The page. */
  pageId: CloudPageId
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One earlier copy of a page's saved content. */
export interface PageSave {
  /** The copy. */
  saveId: PageSaveId
  /** When it was made, in milliseconds since the Unix epoch. */
  atMs: number
  /** Who put another copy back, which made this one. Absent for one Nessa pages made by itself. */
  by?: string
}
/** One page of earlier copies. */
export interface PagesListSavesResult {
  /** These copies. */
  items: PageSave[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Put an earlier copy of a page's saved content back, for everyone. The content as it is now is saved as a new copy first. The release people see stays. The owner only. */
export interface PagesRestoreSaveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The copy to put back. */
  saveId: PageSaveId
  /** PageLive.revision as the caller last read it. Another change since then refuses the call page_changed and changes nothing. */
  ifLiveRevision: number
}
/** The copy is back. */
export interface PagesRestoreSaveResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The copy made of the content it replaced, to put back in turn. Absent when the page held nothing. */
  replaced?: PageSave
  /** The page as the change left it, its live settings with their new change number. */
  page: Page
}
/** Count a page's visits by day. It says nothing about who visited. */
export interface PagesListVisitsParams {
  /** The page. */
  pageId: CloudPageId
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One day's visits. */
export interface PageVisitDay {
  /** The day, in UTC. */
  day: string
  /** How many times the page was opened. */
  visits: number
}
/** One page of days, the newest first. A day nobody visited is absent. */
export interface PagesListVisitsResult {
  /** These days. */
  items: PageVisitDay[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Why copies in Nessa Cloud were not read or changed. vault_locked: unlock the vault first. cloud_not_set_up: this gateway runs without Nessa Cloud. cloud_not_connected: no Nessa Cloud account is signed in here. cloud_unreachable: Nessa Cloud did not answer. A change may have been made; the same request again finds out and never makes it twice. account_key_missing: this computer has not been approved for the account's key. computer_not_found: the account has no such computer. copy_not_found: there is no copy of that artifact or version. not_copyable: only artifacts the account's own person owns are copied. request_reused: the request id was already used for something else. copy_unreadable: the copy does not open with this account's key or was changed. unavailable: this gateway could not read or keep its own record; applied says whether anything changed. */
export const CopiesErrorCode = {
  VaultLocked: "vault_locked",
  CloudNotSetUp: "cloud_not_set_up",
  CloudNotConnected: "cloud_not_connected",
  CloudUnreachable: "cloud_unreachable",
  AccountKeyMissing: "account_key_missing",
  ArtifactNotFound: "artifact_not_found",
  ComputerNotFound: "computer_not_found",
  CopyNotFound: "copy_not_found",
  NotCopyable: "not_copyable",
  RequestReused: "request_reused",
  CopyUnreadable: "copy_unreadable",
  Unavailable: "unavailable",
} as const
export type CopiesErrorCode = (typeof CopiesErrorCode)[keyof typeof CopiesErrorCode]
/** off: nothing is copied. starting: turned on, and nothing sent yet. copying: some artifacts are still to send. up_to_date: every one is copied but those counted in failed. waiting: Nessa Cloud can't be reached, the vault is locked, this computer has no account key yet, or storage failed; it goes on by itself once that ends. full: the plan's space is used up. stopping: turned off, and the copies are being deleted. */
export const CopiesState = {
  Off: "off",
  Starting: "starting",
  Copying: "copying",
  UpToDate: "up_to_date",
  Waiting: "waiting",
  Full: "full",
  Stopping: "stopping",
} as const
export type CopiesState = (typeof CopiesState)[keyof typeof CopiesState]
/** This computer's copies in Nessa Cloud. */
export interface CopiesStatus {
  /** Where copying stands. */
  state: CopiesState
  /** How many artifacts are still to send. */
  waiting: number
  /** How many artifacts have an up-to-date copy. */
  copied: number
  /** How many artifacts the person keeps only on this computer. */
  onlyHere: number
  /** How many artifacts can't be copied, such as one that is too large. */
  failed: number
  /** When a copy was last sent. Absent before the first, in milliseconds since the Unix epoch. */
  lastCopiedAtMs?: number
}
/** Turn copies on or off for this computer. Off deletes this computer's copies from Nessa Cloud. */
export interface CopiesSetParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Whether to keep copies. */
  on: boolean
}
/** Keep one artifact only on this computer, or copy it again. Keeping it here deletes its copy. */
export interface CopiesSetArtifactParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Whether to keep a copy of it. */
  copy: boolean
}
/** Copying after the change. */
export interface CopiesChangeResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Where copying stands. */
  status: CopiesStatus
}
/** One of the account's computers, servers or phones, as Nessa Cloud names it. */
export type CloudDeviceId = string
/** One computer whose copies this account can read. */
export interface CopyComputer {
  /** The computer. */
  computerId: CloudDeviceId
  /** Its name. */
  name: string
  /** How many artifacts it has copied. */
  copies: number
  /** When it last sent a copy. Absent before the first, or when Nessa Cloud does not say, in milliseconds since the Unix epoch. */
  lastCopiedAtMs?: number
}
/** List the account's other computers that keep copies. */
export interface CopiesListComputersParams {
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of computers. */
export interface CopiesListComputersResult {
  /** These computers. */
  items: CopyComputer[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** One copied artifact. */
export interface CopyRow {
  /** The artifact. */
  artifactId: ArtifactId
  /** Its file name. */
  name: string
  /** Its media type. */
  mediaType: string
  /** Its kind. */
  kind: ArtifactKind
  /** Its length in bytes. */
  size: number
  /** The version copied, the newest one sent. */
  version: ArtifactVersion
  /** When that version was recorded, in milliseconds since the Unix epoch. */
  recordedAtMs: number
  /** When it was copied, in milliseconds since the Unix epoch. */
  copiedAtMs: number
}
/** List what one computer has copied, in a fixed order. It answers from Nessa Cloud, whether or not that computer is on. */
export interface CopiesListParams {
  /** The computer. */
  computerId: CloudDeviceId
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of copies. */
export interface CopiesListResult {
  /** These copies. */
  items: CopyRow[]
  /** How many copies in this part of the list could not be opened on this computer. They are left out of copies. */
  unreadable: number
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** off: copies are off on this computer. only_here: the person keeps this artifact here. waiting: its newest version is still to send. copied: its newest version is in Nessa Cloud. failed: it can't be copied, such as one that is too large. not_copyable: somebody else turned copies on here, so only theirs are copied. */
export const ArtifactCopyState = {
  Off: "off",
  OnlyHere: "only_here",
  Waiting: "waiting",
  Copied: "copied",
  Failed: "failed",
  NotCopyable: "not_copyable",
} as const
export type ArtifactCopyState = (typeof ArtifactCopyState)[keyof typeof ArtifactCopyState]
/** Whether one artifact has a copy. */
export interface ArtifactCopy {
  /** The artifact. */
  artifactId: ArtifactId
  /** Where its copy stands. */
  state: ArtifactCopyState
}
/** Ask which of these artifacts have a copy, for the rows a list shows. */
export interface CopiesFindParams {
  /** The artifacts. */
  artifactIds: ArtifactId[]
}
/** The artifacts asked about, in the order asked. An id that is missing is not one of the caller's own artifacts. */
export interface CopiesFindResult {
  /** Their copies. */
  copies: ArtifactCopy[]
}
/** One range of a copy, opened and checked by the gateway. */
export interface CopiesReadResult {
  /** The bytes from offset, at most 32 KiB, standard base64 with padding. Fewer than that means the copy's end. */
  data: string
}
/** Read one range of a copy. The gateway opens each part with the account key and checks it, and answers copy_unreadable for one that was changed; the caller reads range by range up to the size. */
export interface CopiesReadParams {
  /** The computer. */
  computerId: CloudDeviceId
  /** The artifact. */
  artifactId: ArtifactId
  /** The version copied. */
  version: ArtifactVersion
  /** First byte wanted. */
  offset: number
}
/** Why the account key was not read, passed on or changed. No code or detail holds a key or a recovery code. not_supported: this gateway knows the method and its part of the work is not built yet; nothing was read or changed, and asking again answers the same until the gateway is updated. vault_locked: unlock the vault first. cloud_not_set_up: this gateway runs without Nessa Cloud. cloud_not_connected: no Nessa Cloud account is signed in here. cloud_unreachable: Nessa Cloud did not answer. A change may have been made; the same request again finds out and never makes it twice. account_key_exists: the account already has a key; ask another device to approve this one, or use the recovery code. account_key_missing: this device does not hold the key. account_key_replaced: somebody made a new key without the recovery code, and the person has to decide first. approval_not_found: the request ended, expired or was answered. approval_number_wrong: the number is not the request's own, and nothing was approved. recovery_code_missing: the vault has no recovery code yet; make and save one there first, then make the key. recovery_code_needed: only the recovery code can do this; ask for it and send it along. recovery_code_wrong: it does not open the key. device_not_found: the account has no such device. last_device: removing it would leave no device with the key. not_confirmed: letting Nessa's servers unlock things needs confirmed. request_reused: the request id was already used for something else. unavailable: this device could not read or keep the key; applied says whether anything changed. audit_unavailable: the change's record could not be written, so it was not made. */
export const AccountKeyErrorCode = {
  NotSupported: "not_supported",
  VaultLocked: "vault_locked",
  CloudNotSetUp: "cloud_not_set_up",
  CloudNotConnected: "cloud_not_connected",
  CloudUnreachable: "cloud_unreachable",
  AccountKeyExists: "account_key_exists",
  AccountKeyMissing: "account_key_missing",
  AccountKeyReplaced: "account_key_replaced",
  ApprovalNotFound: "approval_not_found",
  ApprovalNumberWrong: "approval_number_wrong",
  RecoveryCodeMissing: "recovery_code_missing",
  RecoveryCodeNeeded: "recovery_code_needed",
  RecoveryCodeWrong: "recovery_code_wrong",
  DeviceNotFound: "device_not_found",
  LastDevice: "last_device",
  NotConfirmed: "not_confirmed",
  RequestReused: "request_reused",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type AccountKeyErrorCode =
  (typeof AccountKeyErrorCode)[keyof typeof AccountKeyErrorCode]
/** none: the account has no key yet. missing: it has one, and this device does not hold it. waiting: this device asked for approval. ready: this device holds the key. changing: the keys of the account's things are being locked again. replaced: somebody made a new account key without the recovery code. This device keeps the one it has and uses neither until the person says it was them (accountKey.acceptReplaced) or takes the key back with the code (accountKey.recover). */
export const AccountKeyState = {
  None: "none",
  Missing: "missing",
  Waiting: "waiting",
  Ready: "ready",
  Changing: "changing",
  Replaced: "replaced",
} as const
export type AccountKeyState = (typeof AccountKeyState)[keyof typeof AccountKeyState]
/** One device's request for the account key. */
export type AccountApprovalId = string
/** This device's own request for the key. */
export interface AccountKeyRequest {
  /** The request. */
  approvalId: AccountApprovalId
  /** The number both devices show. Absent until another device answered; then the person is asked here whether they match, and says so with accountKey.confirmRequest. */
  number?: string
  /** Whether the person said here that the numbers match. */
  confirmed: boolean
  /** When the request ends, in milliseconds since the Unix epoch. */
  expiresAtMs: number
}
/** The account key, seen from this device. It never holds the key. */
export interface AccountKeyStatus {
  /** Where this device stands. */
  state: AccountKeyState
  /** Whether the account lets Nessa's servers unlock its things. False while state is none or replaced. */
  serverAccess: boolean
  /** Present while state is waiting. */
  request?: AccountKeyRequest
  /** Present while state is replaced: which key somebody made. */
  version?: number
  /** Present and true while the vault has a new recovery code that the account key does not know yet. accountKey.replaceCode puts it in place. */
  newCodeWaiting?: boolean
}
/** One change to the account key that names nothing else. */
export interface AccountKeyRequestParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
}
/** The account key after the change. */
export interface AccountKeyChangeResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Where this device stands. */
  status: AccountKeyStatus
}
/** Get the account key on this device with the vault's recovery code, one code per person. The code alone opens it, so a computer whose vault was only just set up can call this. */
export interface AccountKeyRecoverParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The code. Case, spaces and dashes do not matter. */
  recoveryCode: string
}
/** computer: a computer or server that runs Nessa. phone: a phone. browser: a browser that signed in on Nessa's website. */
export const AccountDeviceKind = {
  Computer: "computer",
  Phone: "phone",
  Browser: "browser",
} as const
export type AccountDeviceKind = (typeof AccountDeviceKind)[keyof typeof AccountDeviceKind]
/** A device asking for the account key. */
export interface AccountApproval {
  /** The request. */
  approvalId: AccountApprovalId
  /** The device's name, as it gave it. */
  deviceName: string
  /** What it is. */
  kind: AccountDeviceKind
  /** The number that device shows too. The person checks that they match. */
  number: string
  /** When it asked, in milliseconds since the Unix epoch. */
  askedAtMs: number
  /** When the request ends, in milliseconds since the Unix epoch. */
  expiresAtMs: number
}
/** List the devices asking for the account key. */
export interface AccountKeyListApprovalsParams {
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of requests, the oldest first. A request is listed once its number can be shown. */
export interface AccountKeyListApprovalsResult {
  /** These requests. */
  items: AccountApproval[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
  /** Present and true while a device asks and its number can't be shown yet. Ask again soon: the request is listed once the number is known. */
  numberPending?: boolean
}
/** Pass the account key to a device. It names the number this window showed, so a request that changed meanwhile is not approved. */
export interface AccountKeyApproveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The request. */
  approvalId: AccountApprovalId
  /** The number the person saw match. */
  number: string
}
/** Say on the device asking for the key that its number matches the approving device's. The key is taken only after both devices said so, so a dishonest server can't pass one of its own. */
export interface AccountKeyConfirmRequestParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** This device's request. */
  approvalId: AccountApprovalId
  /** The number the person saw match. */
  number: string
}
/** Refuse a device's request for the account key. */
export interface AccountKeyDenyParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The request. */
  approvalId: AccountApprovalId
}
/** One device that is signed in to the account, or that may hold its key. */
export interface AccountDevice {
  /** The device. */
  deviceId: CloudDeviceId
  /** Its name. */
  name: string
  /** What it is. */
  kind: AccountDeviceKind
  /** Whether it is this one. */
  thisDevice: boolean
  /** Whether it holds the account key, or may get it soon from a yes that is still under way. Removing it takes accountKey.removeDevice. Absent while this device does not hold the key: then it cannot tell. */
  opens?: boolean
  /** Whether it is signed in now. A device that opens and is not signed in gets nothing new until it signs in again. */
  signedIn: boolean
}
/** List the account's devices: the ones that may hold its key first, then the others that are signed in. */
export interface AccountKeyListDevicesParams {
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of devices: the ones that may hold the account key, the oldest first, and then the others, the newest sign-in first. */
export interface AccountKeyListDevicesResult {
  /** These devices. */
  items: AccountDevice[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Sign another device out for good. It keeps an account key it already holds: accountKey.removeDevice takes that away. A device that is not signed in is answered like one that was. */
export interface AccountKeySignOutDeviceParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The device. This one is refused with invalid_request: cloud.disconnect signs it out. */
  deviceId: CloudDeviceId
}
/** Stop a device from getting the account key again. What it already read can't be taken back. */
export interface AccountKeyRemoveDeviceParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The device. */
  deviceId: CloudDeviceId
  /** The vault's recovery code. Without it the answer is recovery_code_needed. Case, spaces and dashes do not matter. */
  code?: string
}
/** Put the vault's new recovery code in place of the account key's old one. With the old code, every other device goes on by itself. Without it, for someone who lost it, each other device says that the key was replaced and asks. */
export interface AccountKeyReplaceCodeParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The old recovery code, unless it is lost. Case, spaces and dashes do not matter. */
  code?: string
}
/** Say on this device that the person made the new account key themselves. It counts only for the version named. A device the new key leaves out lets go of the one it has. */
export interface AccountKeyAcceptReplacedParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The version that AccountKeyStatus showed. */
  version: number
}
/** Let Nessa's servers unlock the account's things, or stop it. Stopping makes new keys and deletes the servers' copies. */
export interface AccountKeySetServerAccessParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Whether they may. */
  on: boolean
  /** True only when the person said yes to the question that names what this allows. Turning it on without it is refused not_confirmed. */
  confirmed: boolean
}
/** One time Nessa's servers unlocked something, or tried to. */
export interface AccountKeyUnlock {
  /** When, in milliseconds since the Unix epoch. */
  atMs: number
  /** What it was, by its name when this device can read it. */
  what: string
  /** The task it was for. */
  task: string
  /** False when it was refused. */
  allowed: boolean
}
/** List when Nessa's servers unlocked the account's things. */
export interface AccountKeyListUnlocksParams {
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of unlocks, the newest first. */
export interface AccountKeyListUnlocksResult {
  /** These unlocks. */
  items: AccountKeyUnlock[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Why the account's usage could not be read. vault_locked: unlock the vault first. cloud_not_set_up: this gateway runs without Nessa Cloud. cloud_not_connected: no Nessa Cloud account is signed in here, or Nessa Cloud no longer takes its sign-in; sign in again. cloud_unreachable: Nessa Cloud did not answer, its answer could not be read, or the account changed while it was asked. Show no numbers rather than old ones as new. */
export const CloudUsageErrorCode = {
  VaultLocked: "vault_locked",
  CloudNotSetUp: "cloud_not_set_up",
  CloudNotConnected: "cloud_not_connected",
  CloudUnreachable: "cloud_unreachable",
} as const
export type CloudUsageErrorCode =
  (typeof CloudUsageErrorCode)[keyof typeof CloudUsageErrorCode]
/** How much of one limit is used. */
export interface CloudUsageAmount {
  /** How much is used. */
  used: number
  /** The most the account may use now. Absent when there is no limit. Used can be above it after a limit was lowered; nothing is deleted. */
  limit?: number
}
/** What the account uses and may use, as Nessa Cloud says it now. The app keeps no limit of its own. */
export interface CloudUsage {
  /** The Nessa Cloud account these numbers belong to, as cloud.getStatus names it. */
  account: string
  /** The name in the account's public addresses. Absent when it has none, or when it could not be read; needsUsername says which. */
  username?: string
  /** true only when the account surely has no username, which a public page needs. */
  needsUsername: boolean
  /** The account's plan. */
  tier: NessaCloudTier
  /** paused: Nessa stopped new publishes for this account. */
  publishing: "allowed" | "paused"
  /** Published apps and docs. */
  pages: CloudUsageAmount
  /** Seconds people used the account's apps together this month. */
  liveSeconds: CloudUsageAmount
  /** Bytes kept, in pages and copies together. */
  storedBytes: CloudUsageAmount
  /** Releases and drafts published today, in UTC. */
  publishesToday: CloudUsageAmount
  /** The most people may save in one page, in bytes. */
  liveBytes: number
  /** The largest one page may be, in bytes. */
  pageBytes: number
  /** When Nessa Cloud was asked, in milliseconds since the Unix epoch. */
  readAtMs: number
}
/** A kind of tab an installed app may ask for. page: a web page. session: a session in the app's own project. artifact: one artifact of such a session. view: the app's own page once more, showing one thing of its own. browser: an empty browser tab. terminal: a new terminal of the person's. artifacts: the list of artifacts in the app's own project. sessions: the list of its sessions. newSession: an unsent message to a new one. The last two need the right to change sessions. */
export const TabKind = {
  Page: "page",
  Session: "session",
  Artifact: "artifact",
  View: "view",
  Browser: "browser",
  Terminal: "terminal",
  Artifacts: "artifacts",
  Sessions: "sessions",
  NewSession: "newSession",
} as const
export type TabKind = (typeof TabKind)[keyof typeof TabKind]
/** Ask to open one tab beside the app, from an installed app's own connection only. The gateway decides and opens nothing itself; the window opens the tab on a yes. Admitted when the person left window.change on, and what it names by app_call.shape. Exactly the field its kind needs is given, or the ask is invalid_request. A person's connection is refused not_allowed. */
export interface WindowOpenTabParams {
  /** What to open. */
  kind: TabKind
  /** For a page: an http or https address with no user name or password in it. */
  url?: string
  /** For a chat: the chat, in the app's own project. For an artifact: the chat that holds it, in the app's own project. */
  sessionId?: string
  /** For an artifact: which one. The gateway decides by the chat alone; the window reads the artifact through that chat, so an artifact of another chat is not found. */
  artifactId?: ArtifactId
  /** For a view: what that page shows, in the app's own words. The page is told it in nessa/app-context. The app has one tab for each. */
  at?: string
  /** For a view: what the tab is called. Asked for again with another title, the open tab takes the new one. */
  title?: string
}
/** The app may open the tab it asked for. */
export interface WindowOpenTabResult {
  /** Every kind of tab the app may open now, each decided by the same policy as the one asked for. */
  opens: TabKind[]
}
/** Why a provider check was refused. audit_unavailable: the check could not be recorded, so its result is not told. */
export const ProviderProbeErrorCode = { AuditUnavailable: "audit_unavailable" } as const
export type ProviderProbeErrorCode =
  (typeof ProviderProbeErrorCode)[keyof typeof ProviderProbeErrorCode]
/** Why an installed app's tab was refused. plugin_tabs_off: the app may not open tabs; the person turns that on in Settings. plugin_tab_not_its_own: the chat is not in the app's own project or does not exist, which are not told apart so an app cannot look for others. not_allowed: policy refuses this kind of tab to the app. busy: it could not be decided now. */
export const TabErrorCode = {
  InvalidRequest: "invalid_request",
  PluginTabsOff: "plugin_tabs_off",
  PluginTabNotItsOwn: "plugin_tab_not_its_own",
  NotAllowed: "not_allowed",
  Busy: "busy",
} as const
export type TabErrorCode = (typeof TabErrorCode)[keyof typeof TabErrorCode]
/** Whether a simulator is on, as Apple's Simulator says. */
export const SimulatorPower = {
  Off: "off",
  Starting: "starting",
  On: "on",
  Stopping: "stopping",
} as const
export type SimulatorPower = (typeof SimulatorPower)[keyof typeof SimulatorPower]
/** What this computer lacks for simulators. mac: simulators run only on a Mac. silicon: Xcode is not there, and the one Apple offers needs a Mac with Apple silicon. macos: Xcode is not there, and the one Apple offers needs a newer macOS. xcode: Xcode is not installed. xcode_opened: Xcode must be opened once, where the person agrees to Apple's terms. system: there is no iOS to run. phone: there is no simulator. node: Node.js, which runs serve-sim, is not installed; the person installs it. helper: serve-sim, which reads the screen and does input, is not installed. */
export const SimulatorsMissing = {
  Mac: "mac",
  Silicon: "silicon",
  Macos: "macos",
  Xcode: "xcode",
  XcodeOpened: "xcode_opened",
  System: "system",
  Phone: "phone",
  Node: "node",
  Helper: "helper",
} as const
export type SimulatorsMissing = (typeof SimulatorsMissing)[keyof typeof SimulatorsMissing]
/** What Nessa can install itself. system: iOS, which Apple's Xcode downloads; it is several gigabytes. phone: one simulator, of the newest iPhone. helper: serve-sim. */
export const SimulatorsPart = {
  System: "system",
  Phone: "phone",
  Helper: "helper",
} as const
export type SimulatorsPart = (typeof SimulatorsPart)[keyof typeof SimulatorsPart]
/** An install that runs, or the last one when it failed or when how it ended could not be recorded. */
export interface SimulatorsInstall {
  /** What is installed. */
  part: SimulatorsPart
  /** How far it is. Absent until that is known. */
  percent?: number
  /** Why it failed. Absent while it runs. At most 600 characters. */
  failed?: string
}
/** Begin installing what is missing (simulators.install). */
export interface SimulatorsInstallParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** What to install: the first thing missing. When it is not missing nothing is done. */
  part: SimulatorsPart
}
/** End the install that runs (simulators.cancelInstall). It answers once the install has ended and that is recorded. One that was done before it could be ended stays installed, which the list shows. */
export interface SimulatorsCancelInstallParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** Attached to a refusal coded simulators_not_ready. */
export interface SimulatorsNotReadyDetails {
  /** The first thing missing. */
  missing: SimulatorsMissing
}
/** Attached to a refusal coded simulator_failed. */
export interface SimulatorFailedDetails {
  /** Why, in the words of Apple's Simulator or of the helper. At most 600 characters. */
  reason: string
}
/** Why a simulator method did not do what was asked. simulators_not_ready: this computer lacks something; details say what. simulator_not_found: no such simulator. simulator_off: start it first. simulator_stopped: it was stopped while this was waiting or running. simulator_element_gone: the element is no longer on the screen, so nothing was touched; read the screen again. simulator_failed: Apple's Simulator or the helper failed; details say why. */
export const SimulatorErrorCode = {
  SimulatorsNotReady: "simulators_not_ready",
  SimulatorNotFound: "simulator_not_found",
  SimulatorOff: "simulator_off",
  SimulatorStopped: "simulator_stopped",
  SimulatorElementGone: "simulator_element_gone",
  SimulatorFailed: "simulator_failed",
} as const
export type SimulatorErrorCode =
  (typeof SimulatorErrorCode)[keyof typeof SimulatorErrorCode]
/** One iPhone or iPad that Apple's Simulator has on this computer. */
export interface Simulator {
  /** Its id, as Apple's Simulator gives it. */
  simulatorId: string
  /** Its name, such as iPhone 17. */
  name: string
  /** The system it runs, such as iOS 26.2. */
  system: string
  /** Whether it is on. */
  power: SimulatorPower
}
/** The iOS simulators on this computer (simulators.list): those that are on first, then the newest system. */
export interface Simulators {
  /** The simulators. At most 200. */
  items: Simulator[]
  /** False when some did not fit. */
  complete: boolean
  /** The first thing this computer lacks. Absent when simulators can be used. */
  missing?: SimulatorsMissing
  /** What Nessa is installing, or why it could not. Absent otherwise. */
  install?: SimulatorsInstall
  /** Free space on this computer. There while iOS is missing. */
  freeMegabytes?: number
}
/** One simulator (simulators.getScreen, simulators.watch). */
export interface SimulatorParams {
  /** The simulator, from simulators.list. */
  simulatorId: string
}
/** Turn one simulator on or off (simulators.start, simulators.stop). */
export interface SimulatorPowerParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
}
/** A place on a simulator's screen, in ten-thousandths of its width and height the way it is turned now. The middle is 5000, 5000. */
export interface SimulatorSpot {
  /** From the left edge, 0, to the right edge, 10000. */
  x: number
  /** From the top edge, 0, to the bottom edge, 10000. */
  y: number
}
/** One thing on a simulator's screen. */
export interface SimulatorElement {
  /** Its name for simulators.tap. It holds until the screen is read again. */
  elementId: string
  /** What it is, such as button. */
  role: string
  /** Its words. Absent when it has none. */
  label?: string
  /** What it holds, such as the text in a field. Absent when it holds nothing. */
  value?: string
  /** Whether it can be used. */
  enabled: boolean
  /** Its left edge, in ten-thousandths of the screen's width. */
  x: number
  /** Its top edge, in ten-thousandths of the screen's height. */
  y: number
  /** Its width, in ten-thousandths of the screen's. */
  width: number
  /** Its height, in ten-thousandths of the screen's. */
  height: number
}
/** What is on a simulator's screen (simulators.getScreen). */
export interface SimulatorScreen {
  /** Its elements, in the order a screen reader goes through them. */
  items: SimulatorElement[]
  /** False when some did not fit. */
  complete: boolean
}
/** A picture of a simulator's screen (simulators.getPicture). */
export interface SimulatorPicture {
  /** How it is encoded. */
  mediaType: "image/jpeg"
  /** The picture, in base64. */
  data: string
}
/** A live feed that is ready to be opened (simulators.watch). */
export interface LiveFeed {
  /** Opens the feed once, within 15 seconds, as the first message on /live. It is a secret. */
  ticket: string
}
/** Why the gateway ended a live feed, as the reason of its closing message on /live. ended: what it shows ended. not_allowed: its opener may no longer make the call that gave the ticket. not_found: the ticket is unknown, used or late. too_slow: the reader took no packet for 30 seconds. closing: the gateway closes. */
export const LiveFeedEnd = {
  Ended: "ended",
  NotAllowed: "not_allowed",
  NotFound: "not_found",
  TooSlow: "too_slow",
  Closing: "closing",
} as const
export type LiveFeedEnd = (typeof LiveFeedEnd)[keyof typeof LiveFeedEnd]
/** Touch a simulator's screen (simulators.tap). Exactly one of elementId and spot is given; anything else is refused invalid_request. An element is looked up again right before the touch. */
export interface SimulatorTapParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
  /** An element from the last simulators.getScreen. */
  elementId?: string
  /** A place on the screen. */
  spot?: SimulatorSpot
}
/** Move a finger over a simulator's screen (simulators.drag). */
export interface SimulatorDragParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
  /** Where the finger goes down. */
  from: SimulatorSpot
  /** Where it is lifted. */
  to: SimulatorSpot
  /** How long it takes. Left out, 300. */
  milliseconds?: number
}
/** Put text into the field in use on a simulator (simulators.type). It is pasted, which replaces what the simulator's clipboard held, unless byKeys is true. */
export interface SimulatorTypeParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
  /** The text. It is kept in no log and no record. */
  text: string
  /** Press the keys instead, as a person at a keyboard does, for at most 200 letters. What a US keyboard has no key for is pasted. A pasted text can get a space before it from iOS. */
  byKeys?: boolean
}
/** A button of the phone, or a key of its keyboard. side locks and wakes it. delete takes away what is before the cursor. */
export const SimulatorButton = {
  Home: "home",
  Side: "side",
  Delete: "delete",
  Return: "return",
} as const
export type SimulatorButton = (typeof SimulatorButton)[keyof typeof SimulatorButton]
/** Press a button of a simulator (simulators.press). */
export interface SimulatorPressParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
  /** The button. */
  button: SimulatorButton
}
/** A provider that rents machines. boat is the account signed in for cloud boxes and has no GPUs. */
export const ComputeCloud = { Boat: "boat", Modal: "modal", Lambda: "lambda" } as const
export type ComputeCloud = (typeof ComputeCloud)[keyof typeof ComputeCloud]
/** Attached to a refusal coded compute_account_refused, compute_rejected, compute_unavailable, compute_uncertain or compute_left_running. */
export interface ComputeReasonDetails {
  /** Why, in the provider's own words where it gave any; for compute_left_running, why the start failed and why its machines may still run. At most 600 characters. */
  reason: string
}
/** Why a compute method did not do what was asked. compute_not_configured: this gateway rents no machines. compute_not_connected: no account of that provider is saved. compute_already_connected: disconnect the saved account first. compute_in_use: the account still has machines of Nessa's, or something is starting there, so it cannot be disconnected yet. compute_key_refused, compute_account_refused, compute_quota, compute_no_room, compute_rejected: the provider said no, and nothing was changed. compute_shape_not_offered: the provider has no such machine. compute_out_of_bounds: a size, time or script outside the limits. compute_group_differs, compute_job_differs: the name is in use for something else. compute_not_found: no such group, machine or job. compute_unavailable: nothing was changed; ask again. compute_uncertain: it may have happened; asking the same again is safe for every method but computeGroups.runScript. compute_left_running: the start failed and machines of it may still run; stop the group. compute_unrecorded: the record could not be kept. Nothing new was started; what was asked to end may have ended. compute_storage_unavailable: the vault could not save or delete the account; computeAccounts.list says whether it is saved. vault_locked: unlock Nessa first. */
export const ComputeErrorCode = {
  ComputeNotConfigured: "compute_not_configured",
  ComputeNotConnected: "compute_not_connected",
  ComputeAlreadyConnected: "compute_already_connected",
  ComputeInUse: "compute_in_use",
  ComputeKeyRefused: "compute_key_refused",
  ComputeAccountRefused: "compute_account_refused",
  ComputeQuota: "compute_quota",
  ComputeNoRoom: "compute_no_room",
  ComputeShapeNotOffered: "compute_shape_not_offered",
  ComputeOutOfBounds: "compute_out_of_bounds",
  ComputeGroupDiffers: "compute_group_differs",
  ComputeJobDiffers: "compute_job_differs",
  ComputeRejected: "compute_rejected",
  ComputeNotFound: "compute_not_found",
  ComputeUnavailable: "compute_unavailable",
  ComputeUncertain: "compute_uncertain",
  ComputeLeftRunning: "compute_left_running",
  ComputeUnrecorded: "compute_unrecorded",
  ComputeStorageUnavailable: "compute_storage_unavailable",
  VaultLocked: "vault_locked",
} as const
export type ComputeErrorCode = (typeof ComputeErrorCode)[keyof typeof ComputeErrorCode]
/** Whether a provider's account is connected. The keys are never returned. */
export interface ComputeAccount {
  /** The provider. */
  cloud: ComputeCloud
  /** Whether an account is saved in the gateway's vault. For boat, whether the person is signed in to Boat. */
  connected: boolean
  /** Why Nessa could not end machines whose time is up when it last tried, a minute ago or less. They may still run and cost money. Left out when it could, and when the provider does it itself. */
  sweepProblem?: string
  /** Whether the provider ends a machine when its time is up. When false, only a running, unlocked gateway does, and a machine costs money until then. */
  endsMachinesItself: boolean
}
/** Every provider and whether it is connected (computeAccounts.list, computeAccounts.connect, computeAccounts.disconnect). */
export interface ComputeAccounts {
  /** One entry for each provider. */
  items: ComputeAccount[]
  /** Every provider is included. */
  complete: true
}
/** Check a provider's key and save it in the gateway's vault (computeAccounts.connect). */
export interface ComputeConnectParams {
  /** The provider. */
  cloud: ComputeCloud
  /** Modal's token ID. Left out for Lambda, whose key has no ID. */
  keyId?: string
  /** Modal's token secret, or Lambda's API key. */
  key: string
}
/** Forget a provider's account (computeAccounts.disconnect). Refused with compute_in_use while it has machines of Nessa's. */
export interface ComputeDisconnectParams {
  /** The provider. */
  cloud: ComputeCloud
  /** Forget the account even though the provider refuses its key or the account itself, so that Nessa cannot tell whether machines still run there and cost money. Left out, that is refused with the provider's reason. */
  leaveMachines?: boolean
}
/** Names one provider. */
export interface ComputeCloudParams {
  /** The provider. */
  cloud: ComputeCloud
}
/** A shape of machine a provider rents. */
export interface ComputeOffer {
  /** The name computeGroups.start takes. */
  shape: string
  /** The GPU. Left out for a machine without one. */
  gpu?: string
  /** How many GPUs one machine has. */
  gpus: number
  /** Price of one machine in US cents an hour. Left out when the provider does not say. */
  centsPerHour?: number
  /** Regions with room now. Left out when the provider does not say. */
  regions?: string[]
}
/** What a provider rents now (computeOffers.list). */
export interface ComputeOffers {
  /** The shapes. */
  items: ComputeOffer[]
  /** False when some were left out because the answer would not fit one frame. */
  complete: boolean
}
/** What a provider publicly asks for one machine of a shape. An estimate: it leaves out taxes, plans and, at modal, the CPU and memory beside a GPU. */
export interface ComputePrice {
  /** The provider. */
  cloud: ComputeCloud
  /** The name computeGroups.start takes. */
  shape: string
  /** The GPU. Left out for a machine without one. */
  gpu?: string
  /** How many GPUs one machine has. */
  gpus: number
  /** Its virtual CPUs, when the provider says. */
  cpus?: number
  /** Its memory in GiB, when the provider says. */
  memoryGib?: number
  /** Millionths of a US dollar an hour for the whole machine. */
  microsPerHour: number
}
/** The public prices Nessa last downloaded, for an estimate before an account is connected (computePrices.list). */
export interface ComputePrices {
  /** The day someone last compared the list with the providers' pages, as YYYY-MM-DD. Left out when there is no list yet. */
  checkedOn?: string
  /** One for each shape. Empty when there is no list yet. */
  items: ComputePrice[]
  /** False when some were left out because the answer would not fit one frame. */
  complete: boolean
}
/** broken: the machine failed, or Nessa's labels on it cannot be read. It still costs money until it is stopped. */
export const ComputeMachineState = {
  Starting: "starting",
  Ready: "ready",
  Stopping: "stopping",
  Broken: "broken",
} as const
export type ComputeMachineState =
  (typeof ComputeMachineState)[keyof typeof ComputeMachineState]
/** One rented machine. */
export interface ComputeMachine {
  /** Its place in the group, from 0. 65535 when its labels cannot be read. */
  machine: number
  /** The provider's own ID. */
  id: string
  /** Its shape. */
  shape: string
  /** Its region, when known. */
  region?: string
  /** Its state now. */
  state: ComputeMachineState
  /** When its time is up, in Unix seconds. 0 when its labels cannot be read. */
  endsAtSeconds: number
}
/** A group of equal machines, read from the provider. */
export interface ComputeGroup {
  /** Its name. */
  group: string
  /** Whether every machine is ready. */
  ready: boolean
  /** Its machines, in order. */
  machines: ComputeMachine[]
  /** False when some were left out because the answer would not fit one frame. */
  complete: boolean
}
/** A group without its machines. */
export interface ComputeGroupSummary {
  /** Its name. */
  group: string
  /** How many machines it has. */
  machines: number
  /** Whether every machine is ready. */
  ready: boolean
  /** When the first of them runs out of time, in Unix seconds. */
  endsAtSeconds: number
}
/** The groups that run at a provider (computeGroups.list). */
export interface ComputeGroups {
  /** By name. */
  items: ComputeGroupSummary[]
  /** False when some were left out because the answer would not fit one frame. */
  complete: boolean
}
/** Names one group. */
export interface ComputeGroupParams {
  /** The provider. */
  cloud: ComputeCloud
  /** The group: up to 40 lower-case letters, digits and dashes. */
  group: string
}
/** Start a group of equal machines, whole or not at all (computeGroups.start). Asking the same again answers the same group. It costs the account's money until the group is stopped or its time is up. */
export interface ComputeStartParams {
  /** The provider. */
  cloud: ComputeCloud
  /** The group: up to 40 lower-case letters, digits and dashes. */
  group: string
  /** How many machines. */
  size: number
  /** A shape from computeOffers.list. */
  shape: string
  /** A region. Left out, one with room is taken. */
  region?: string
  /** What the machine starts with: a container image at Modal, an image family at Lambda. Left out, the provider's usual one. */
  image?: string
  /** How long the machines may run. Modal allows a day, Boat and Lambda 30 days. */
  seconds: number
}
/** A stopped group (computeGroups.stop). */
export interface ComputeStopResult {
  /** How many machines were stopped. 0 when the group did not run. */
  stopped: number
}
/** The addresses a group's machines reach each other by (computeGroups.listAddresses). */
export interface ComputeAddresses {
  /** In the order of the machines. */
  items: ComputeAddress[]
  /** False when some were left out because the answer would not fit one frame. */
  complete: boolean
}
/** One machine's private address. */
export interface ComputeAddress {
  /** The machine's place in its group, from 0. */
  machine: number
  /** An IP address. Left out when the machine has none. */
  address?: string
}
/** Run a short script on one machine and wait for its end (computeGroups.runScript). Longer work is a job. */
export interface ComputeRunParams {
  /** The provider. */
  cloud: ComputeCloud
  /** The group: up to 40 lower-case letters, digits and dashes. */
  group: string
  /** The machine's place in its group, from 0. */
  machine: number
  /** A POSIX shell script. */
  script: string
  /** Bytes for the script's standard input, base64: at most 24 KiB of them. */
  input?: string
  /** How long the script may take. */
  seconds: number
}
/** How a script ended. */
export interface ComputeRunResult {
  /** Its exit code. */
  code: number
  /** The start of what it wrote to standard output, base64. */
  stdout: string
  /** The start of what it wrote to standard error, base64. */
  stderr: string
  /** Whether some of either is left out. */
  cut: boolean
}
/** Start a long script on one machine and return at once (computeJobs.start). Asking the same again answers the same run. */
export interface ComputeStartJobParams {
  /** The provider. */
  cloud: ComputeCloud
  /** The group: up to 40 lower-case letters, digits and dashes. */
  group: string
  /** The machine's place in its group, from 0. */
  machine: number
  /** The job's name on that machine: up to 40 lower-case letters, digits and dashes. */
  job: string
  /** A POSIX shell script. */
  script: string
}
/** Read a job's state and a part of its output (computeJobs.get). */
export interface ComputeReadJobParams {
  /** The provider. */
  cloud: ComputeCloud
  /** The group: up to 40 lower-case letters, digits and dashes. */
  group: string
  /** The machine's place in its group, from 0. */
  machine: number
  /** The job's name on that machine: up to 40 lower-case letters, digits and dashes. */
  job: string
  /** The first byte of output to answer. */
  from: number
}
/** Names one job. */
export interface ComputeJobParams {
  /** The provider. */
  cloud: ComputeCloud
  /** The group: up to 40 lower-case letters, digits and dashes. */
  group: string
  /** The machine's place in its group, from 0. */
  machine: number
  /** The job's name on that machine: up to 40 lower-case letters, digits and dashes. */
  job: string
}
/** lost: it ended without saying how, for example because the machine restarted. */
export const ComputeJobState = {
  Running: "running",
  Ended: "ended",
  Stopped: "stopped",
  Lost: "lost",
} as const
export type ComputeJobState = (typeof ComputeJobState)[keyof typeof ComputeJobState]
/** A job's state and a part of its output. */
export interface ComputeJobRead {
  /** Its state now. */
  state: ComputeJobState
  /** Its exit code, once ended. */
  code?: number
  /** Output from the byte asked for, base64. Ask again from the next byte for more. */
  output: string
  /** How much output there is so far. */
  outputBytes: number
}
/** What a step does. start: where a run begins, once in each workflow. script: computes a value. agent: gives work to an agent, in a session of its own or in one that is there. if: chooses the yes or the no by a script that gives true or false. ask: asks the person yes or no, and waits. stop: a deliberate end. */
export const WorkflowStepKind = {
  Start: "start",
  Script: "script",
  Agent: "agent",
  If: "if",
  Ask: "ask",
  Stop: "stop",
} as const
export type WorkflowStepKind = (typeof WorkflowStepKind)[keyof typeof WorkflowStepKind]
/** Which way a link is taken, after an if or an ask. */
export const WorkflowWay = { Yes: "yes", No: "no" } as const
export type WorkflowWay = (typeof WorkflowWay)[keyof typeof WorkflowWay]
/** One step of a workflow. */
export interface WorkflowStep {
  /** The step, unique in its workflow. */
  stepId: string
  /** What a person reads on the map. */
  name: string
  /** What it does. */
  kind: WorkflowStepKind
  /** Plain words: what an agent is asked, what an if stands for, or the question of an ask. Left out for the other kinds. */
  text?: string
  /** The JavaScript function of a script or an if. It is given { start, steps, now } and gives a JSON value; for an if, true or false. Left out for the other kinds. */
  code?: string
  /** For an agent only: the session that is asked, as its next turn. Left out, the agent works in a session of its own. */
  sessionId?: string
  /** Where a person put it on the map. Left out where the map finds a place itself. */
  place?: WorkflowPlace
}
/** A step's middle on the map, in points from the start. */
export interface WorkflowPlace {
  /** To the right. */
  x: number
  /** Down. */
  y: number
}
/** One step comes after another. */
export interface WorkflowLink {
  /** The step before. */
  from: string
  /** The step after. */
  to: string
  /** Which way, when the step before is an if or an ask. Left out otherwise. */
  when?: WorkflowWay
}
/** When a workflow starts by itself: once, with atMs, or again and again, with cron and timeZone. */
export interface WorkflowStarts {
  /** Once, at this Unix time in milliseconds. A time that has passed starts nothing. */
  atMs?: number
  /** A cron expression of five fields: minute, hour, day of the month, month, day of the week. At least five minutes between two starts. */
  cron?: string
  /** The time zone the cron expression is read in, such as Europe/Paris. */
  timeZone?: string
}
/** Why a workflow no longer starts by itself, until it is saved again. not_allowed: who saved it last may no longer start it. unfinished: it misses something. failing: three runs in a row that it started failed. daily_limit: 500 starts of this person's in 24 hours. */
export const WorkflowScheduleOff = {
  NotAllowed: "not_allowed",
  Unfinished: "unfinished",
  Failing: "failing",
  DailyLimit: "daily_limit",
} as const
export type WorkflowScheduleOff =
  (typeof WorkflowScheduleOff)[keyof typeof WorkflowScheduleOff]
/** A workflow as it is saved: its steps and what comes after what. At most 48 KiB as JSON. */
export interface WorkflowForm {
  /** What a person calls it. */
  name: string
  /** Its steps, in the order they are listed. */
  steps: WorkflowStep[]
  /** What comes after what. No link leads back to an earlier step. */
  links: WorkflowLink[]
  /** When it starts by itself. Left out, it runs only when it is started. */
  starts?: WorkflowStarts
}
/** What a step still misses before the workflow can run. nothing_after_start: no step comes after the start. nothing_leads_here: no way from the start leads to it. no_script: its script is empty. no_words: what it asks is empty. yes_leads_nowhere, no_leads_nowhere: nothing comes after that way. */
export const WorkflowMissing = {
  NothingAfterStart: "nothing_after_start",
  NothingLeadsHere: "nothing_leads_here",
  NoScript: "no_script",
  NoWords: "no_words",
  YesLeadsNowhere: "yes_leads_nowhere",
  NoLeadsNowhere: "no_leads_nowhere",
} as const
export type WorkflowMissing = (typeof WorkflowMissing)[keyof typeof WorkflowMissing]
/** One thing a workflow misses. */
export interface WorkflowGap {
  /** The step, unique in its workflow. */
  stepId: string
  /** What is missing. */
  missing: WorkflowMissing
}
/** One saved workflow, without its steps. */
export interface WorkflowSummary {
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
  /** What a person calls it. */
  name: string
  /** How often it was saved. */
  revision: number
  /** When it was last saved, in Unix milliseconds. */
  changedAtMs: number
  /** When it starts by itself. Absent when it runs only when it is started. */
  starts?: WorkflowStarts
  /** When it starts by itself next, in Unix milliseconds. Absent when nothing is ahead. */
  nextAtMs?: number
  /** Why it no longer starts by itself. Absent while it does. */
  off?: WorkflowScheduleOff
}
/** The person's workflows (workflows.list). */
export interface WorkflowsListResult {
  /** The last changed first. */
  items: WorkflowSummary[]
  /** False when some were left out because the answer would not fit one frame. */
  complete: boolean
}
/** Read one workflow (workflows.get). */
export interface WorkflowsGetParams {
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
  /** Read it as this run has it, which later saves don't change. Left out, as it is saved now. */
  runId?: string
}
/** One workflow. */
export interface WorkflowsGetResult {
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
  /** The revision read. */
  revision: number
  /** Its steps and links. */
  form: WorkflowForm
  /** What it misses. It runs only when this is empty. */
  gaps: WorkflowGap[]
  /** When it starts by itself next, in Unix milliseconds. Absent when nothing is ahead. */
  nextAtMs?: number
  /** Why it no longer starts by itself. Absent while it does. */
  off?: WorkflowScheduleOff
}
/** Create a workflow, or replace the one that is there (workflows.save). A run that began keeps the workflow it began with. */
export interface WorkflowsSaveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
  /** Its steps and links. */
  form: WorkflowForm
  /** The revision it replaces, or 0 for a new one. Refused revision_moved when another is there. */
  ifRevision: number
}
/** What was saved. */
export interface WorkflowsSaveResult {
  /** The revision now. */
  revision: number
  /** What it misses. It is saved all the same, and runs only when this is empty. */
  gaps: WorkflowGap[]
}
/** Delete a workflow and its runs for good (workflows.delete). */
export interface WorkflowsDeleteParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
}
/** Where a run is. stopping: it was asked to stop and has not ended. */
export const WorkflowRunStanding = {
  Running: "running",
  Stopping: "stopping",
  Done: "done",
  Failed: "failed",
  Stopped: "stopped",
} as const
export type WorkflowRunStanding =
  (typeof WorkflowRunStanding)[keyof typeof WorkflowRunStanding]
/** One run of a workflow, without its steps. */
export interface WorkflowRunSummary {
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
  /** Where it is. */
  standing: WorkflowRunStanding
  /** How often it was tried. */
  tries: number
  /** When it began, in Unix milliseconds. */
  startedAtMs: number
  /** The time it was due, in Unix milliseconds. Absent when somebody started it. */
  dueAtMs?: number
  /** When it ended, in Unix milliseconds. Absent while it goes on. */
  endedAtMs?: number
}
/** Read a workflow's last runs (workflowRuns.list). */
export interface WorkflowRunsListParams {
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
}
/** The last runs of a workflow. */
export interface WorkflowRunsListResult {
  /** The newest first. */
  items: WorkflowRunSummary[]
  /** False when there are earlier runs. */
  complete: boolean
}
/** Where a step is. next: it has not begun. now: it is being done. asking: it waits for the person's yes or no. done: it gave its value. passed_by: the run went another way. failed: it ended the run. cut_off: it was being done when the run ended. */
export const WorkflowStepStanding = {
  Next: "next",
  Now: "now",
  Asking: "asking",
  Done: "done",
  PassedBy: "passed_by",
  Failed: "failed",
  CutOff: "cut_off",
} as const
export type WorkflowStepStanding =
  (typeof WorkflowStepStanding)[keyof typeof WorkflowStepStanding]
/** Why a step failed. script_threw: its script threw. script_too_slow, script_too_big: past the time or the memory a script has. not_json: it gave something that is not JSON. not_yes_or_no: the script of an if gave neither true nor false. gave_too_much: it gave more than 16 KiB. scripts_unavailable: scripts can't run here. agent_unavailable: no agent took the work. agent_failed: the agent ended without a reply. broken: Nessa's own fault. */
export const WorkflowStepFailure = {
  ScriptThrew: "script_threw",
  ScriptTooSlow: "script_too_slow",
  ScriptTooBig: "script_too_big",
  NotJson: "not_json",
  NotYesOrNo: "not_yes_or_no",
  GaveTooMuch: "gave_too_much",
  ScriptsUnavailable: "scripts_unavailable",
  AgentUnavailable: "agent_unavailable",
  AgentFailed: "agent_failed",
  Broken: "broken",
} as const
export type WorkflowStepFailure =
  (typeof WorkflowStepFailure)[keyof typeof WorkflowStepFailure]
/** Where one step of a run is. */
export interface WorkflowRunStep {
  /** The step, unique in its workflow. */
  stepId: string
  /** Where it is. */
  standing: WorkflowStepStanding
  /** The way an if or an ask took. */
  way?: WorkflowWay
  /** The start of what it gave, as JSON text of at most 240 characters. workflowRuns.getStep answers all of it. */
  gave?: string
  /** The session its agent works in. */
  sessionId?: string
  /** Why it failed. */
  failure?: WorkflowStepFailure
  /** What the script or the agent said about the failure. */
  reason?: string
}
/** Follow the person's workflows: what workflows.list answers, told whole at once and each time it differs. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface WorkflowsFollowListParams {
  followId: FollowId
}
/** Follow a workflow's last runs: what workflowRuns.list answers, told whole at once and each time it differs. Ends when the workflow is deleted. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface WorkflowRunsFollowListParams {
  followId: FollowId
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
}
/** Follow one run: what workflowRuns.get answers, told whole at once and each time it differs. Goes on after the run has ended, because trying again changes it. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface WorkflowRunsFollowViewParams {
  followId: FollowId
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
}
/** Name one run. */
export interface WorkflowRunParams {
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
}
/** Name one run and the request to change it (workflowRuns.stop, workflowRuns.retry). */
export interface WorkflowRunChangeParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
}
/** One run and where each of its steps is (workflowRuns.get). */
export interface WorkflowRun {
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
  /** The revision of the workflow it runs. */
  revision: number
  /** Where it is. */
  standing: WorkflowRunStanding
  /** How often it was tried. */
  tries: number
  /** When it began, in Unix milliseconds. */
  startedAtMs: number
  /** The time it was due, in Unix milliseconds. Absent when somebody started it. */
  dueAtMs?: number
  /** When it ended, in Unix milliseconds. Absent while it goes on. */
  endedAtMs?: number
  /** Its steps, in the workflow's order. */
  steps: WorkflowRunStep[]
}
/** Run one script on given values as a step would, and keep nothing (workflows.runScript). */
export interface WorkflowsRunScriptParams {
  /** The script: one JavaScript function of { start, steps, now }. */
  code: string
  /** What the run would have started with, as JSON text. Null when left out. */
  startJson?: string
  /** What the steps before it would have given, as JSON text: an object by step id. Empty when left out. */
  stepsJson?: string
  /** Whether it is the script of an if, which must give true or false. */
  decides?: boolean
}
/** What a tried script gave, or why it failed. One of json and failure is there. */
export interface WorkflowsRunScriptResult {
  /** What it gave, as JSON text. */
  json?: string
  /** Why it failed. */
  failure?: WorkflowStepFailure
  /** What the script said about the failure. */
  reason?: string
}
/** Read what one step of a run gave (workflowRuns.getStep). */
export interface WorkflowRunsGetStepParams {
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
  /** The step, unique in its workflow. */
  stepId: string
}
/** What one step gave. */
export interface WorkflowRunsGetStepResult {
  /** All of it, as JSON text. Absent when it gave nothing yet. */
  json?: string
}
/** Start a run (workflowRuns.start). The same runId again, with the same params, answers the run that began. */
export interface WorkflowRunsStartParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
  /** The revision to run. Refused revision_moved when it was saved since. */
  ifRevision: number
  /** What the run starts with, as JSON text. Left out, null. */
  inputJson?: string
}
/** Answer a waiting question of a run (workflowRuns.answer). */
export interface WorkflowRunsAnswerParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
  /** The step, unique in its workflow. */
  stepId: string
  /** The answer. */
  yes: boolean
}
/** Why a workflow can't be saved. The limits: 64 steps, 192 links, 80 characters in a name, 48 KiB in all. not_a_time: when it starts is no time, no cron expression or no time zone, or never comes. too_often: less than five minutes between two starts. */
export const WorkflowProblem = {
  TooLarge: "too_large",
  NameLength: "name_length",
  TooManySteps: "too_many_steps",
  TooManyLinks: "too_many_links",
  StepId: "step_id",
  StepParts: "step_parts",
  StepNameLength: "step_name_length",
  WordsTooLong: "words_too_long",
  ScriptTooLong: "script_too_long",
  RepeatedStep: "repeated_step",
  NotOneStart: "not_one_start",
  LinkToNowhere: "link_to_nowhere",
  RepeatedLink: "repeated_link",
  WrongWay: "wrong_way",
  LeadsToStart: "leads_to_start",
  GoesOnAfterStop: "goes_on_after_stop",
  Circle: "circle",
  NotATime: "not_a_time",
  TooOften: "too_often",
} as const
export type WorkflowProblem = (typeof WorkflowProblem)[keyof typeof WorkflowProblem]
/** Attached to a refusal coded workflow_invalid. */
export interface WorkflowInvalidDetails {
  /** What is wrong. */
  problem: WorkflowProblem
  /** The step it is about. */
  stepId?: string
}
/** Why the gateway refused a workflow method. workflow_not_found, workflow_run_not_found: no such one of this person's. workflow_invalid: its steps and links can't be drawn; details say why. workflow_unfinished: it misses something, so it doesn't run; workflows.get says what. workflow_running: a run of it has not ended, so it can't be deleted. workflow_limit_reached: 200 workflows. workflow_run_limit_reached: 20 runs that have not ended. workflow_run_ended: the run had already ended. workflow_run_not_failed: only a failed run is tried again. workflow_not_asked: that step asks nothing now. workflow_answered: it was already answered the other way. workflow_session_refused: a step asks in a chat that is gone, or that the caller may not write in. */
export const WorkflowErrorCode = {
  WorkflowNotFound: "workflow_not_found",
  WorkflowRunNotFound: "workflow_run_not_found",
  WorkflowInvalid: "workflow_invalid",
  WorkflowUnfinished: "workflow_unfinished",
  WorkflowRunning: "workflow_running",
  WorkflowLimitReached: "workflow_limit_reached",
  WorkflowRunLimitReached: "workflow_run_limit_reached",
  WorkflowRunEnded: "workflow_run_ended",
  WorkflowRunNotFailed: "workflow_run_not_failed",
  WorkflowNotAsked: "workflow_not_asked",
  WorkflowAnswered: "workflow_answered",
  WorkflowSessionRefused: "workflow_session_refused",
} as const
export type WorkflowErrorCode = (typeof WorkflowErrorCode)[keyof typeof WorkflowErrorCode]
export const vmLifetimeSeconds = { minimum: 1, maximum: 4294967295 } as const
export const maxIssueCountsProjects = 1024 as const
export const nessaRelay = "relay.nessalabs.ai:443" as const
export const maxConnectionFollows = 64 as const
export const liveFeedWire = { feedsOfOne: 8, closeCode: 4000, took: "took" } as const
export const maxViewCursorIncarnationLength = 128 as const
export const maxLibraryPage = 200 as const
export const maxLibraryQueryCharacters = 128 as const
export const simulatorLimits = { dragMs: 5000, textBytes: 16384, keys: 200 } as const
export const transcriptStates = [
  "not_loaded",
  "partial",
  "complete_empty",
  "complete",
  "stale",
  "unknown",
] as const
/** Passive source and delivery deadlines. The minimum request deadline is their sum and the travel time of every method; clients raise shorter configured timeouts to this floor. */
export const passiveReadTiming = {
  readTimeoutMs: 10000,
  deliveryTimeoutMs: 30000,
  minRequestTimeoutMs: 45000,
} as const
/** How long an MCP App's calls can take the gateway: a destructive tool's review waits up to reviewDeadlineMs for the person, then the call itself up to callTimeoutMs; a resource read up to readTimeoutMs; clientAllowanceMs covers audit writes, the response and scheduling. callDeadlineMs is reviewDeadlineMs + callTimeoutMs + clientAllowanceMs. callDeadlineMs is the time limit of the methods, and a client waits the travel time longer, for mcpApps.callTool and mcpApps.sendMessage, each of which can wait on a review, and for mcpApps.getResource and mcpApps.setModelContext too, whose own steps fit within it; giving up sooner would drop an answer the gateway may still send. These bound a request to an open conversation. A closed one is opened first, the agent's launch and startup, and only then does the request's own budget, a review's among them, begin. No published deadline covers that opening, so a client that gives up then may still drop an answer the gateway sends later. */
export const mcpAppCallTiming = {
  reviewDeadlineMs: 300000,
  callTimeoutMs: 60000,
  readTimeoutMs: 10000,
  clientAllowanceMs: 10000,
  callDeadlineMs: 370000,
} as const
/** How mcpServers.check is bounded: one inspection runs at most deadlineMs, reads at most maxToolPages pages of tools and maxUiReads UI resources, and at most maxConcurrent run at once. The method's time limit is requestDeadlineMs, the deadline plus clientAllowanceMs for stopping the server, the audit records and the response; a client waits the travel time longer. */
export const mcpServerInspect = {
  deadlineMs: 30000,
  maxToolPages: 8,
  maxUiReads: 32,
  maxConcurrent: 2,
  clientAllowanceMs: 10000,
  requestDeadlineMs: 40000,
} as const
/** The SDK's rules for a stored MCP server, as x-mcpServerRules publishes them: at most maxServers servers, the managed one included; a name of 1 to nameMaxBytes bytes; at most maxArgs arguments of at most argMaxBytes bytes each; a variable name of 1 to environmentNameMaxBytes bytes. The gateway refuses past them (mcp_server_invalid); a client may refuse early by reading these. */
export const mcpServerRules = {
  maxServers: 16,
  nameMaxBytes: 64,
  maxArgs: 64,
  argMaxBytes: 8192,
  environmentNameMaxBytes: 256,
} as const
/** A channel's bounds, as x-channelRules publishes them: at most maxChannels per person; a name of 1 to maxNameChars characters once trimmed; notes of at most maxNotesBytes bytes; at most maxResources files and folders of at most maxResourceBytes bytes of paths in all; each path at most maxPathBytes bytes. The gateway refuses past them (invalid_request, project_limit_reached); a client may refuse early by reading these. */
export const channelRules = {
  maxChannels: 1000,
  maxNameChars: 80,
  maxNotesBytes: 8192,
  maxResources: 32,
  maxResourceBytes: 16384,
  maxPathBytes: 4096,
  maxTwins: 32,
  maxTwinGatewayBytes: 200,
  maxCopyBytes: 67108864,
  copyChunkBytes: 32768,
} as const
/** Bounds the product schema puts on attachments and conversations, generated from it so no copy of a number can drift. */
export const bounds = {
  maxOrdinaryResponseBytes: 65536,
  maxPrincipalIdBytes: 256,
  maxAppTransferBytes: 3145728,
  maxAppTransferPartBytes: 32768,
  maxPlanSteps: 256,
  maxArtifactVersions: 200,
  maxRequestFrameBytes: 65536,
  maxReadyMethods: 1024,
  maxAuthCredentialCharacters: 16384,
  maxProductClientIdCharacters: 256,
  maxProductSurfaceInstanceCharacters: 256,
  maxPhysicalRecordPayloadBytes: 65546,
  maxRecordPageRecords: 16,
  maxRecordPagePayloadBytes: 65546,
  maxRecordResponseBytes: 131072,
  maxRuntimeRequestIdBytes: 256,
  maxCloudRequestIdBytes: 256,
  maxExecutablePathBytes: 4096,
  minNativeHooksRequestIdCharacters: 1,
  maxNativeHooksRequestIdBytes: 256,
  minLaunchSourceRequestIdCharacters: 1,
  maxLaunchSourceRequestIdBytes: 256,
  maxSavedTerminalPrograms: 64,
  maxListedCredentials: 1000,
  maxListedDirectoryGrants: 1000,
  maxConfiguredAgents: 64,
  maxRuntimeNotes: 4,
  maxRuntimeNoteNames: 8,
  maxRuntimeNoteNameBytes: 64,
  maxToolPolicyPatterns: 16,
  maxToolPatternBytes: 48,
  maxShareGrants: 64,
  maxOfferTitleBytes: 200,
  maxOfferRelayBytes: 255,
  maxOrgNameCharacters: 120,
  maxSharePage: 8,
  maxImageBytes: 5242880,
  imageMimeTypes: ["image/png", "image/jpeg", "image/gif", "image/webp"],
  maxMessageTextBytes: 8192,
  maxMessageImages: 10,
  maxMessageImageBytes: 10485760,
  maxUploadBytes: 67108864,
  maxUploadedFileNameBytes: 255,
  uploadedFileNamePattern: "^[^/\\\\\\u0000-\\u001f\\u007f-\\u009f]+$",
  maxMessageFiles: 10,
  maxFilePathBytes: 4096,
  filePathPattern:
    "^(?:/(?!\\.{1,2}(?:/|$))[^/\\u0000-\\u001f\\u007f\\u0080-\\u009f]+)+$",
  maxBackgroundTaskIdBytes: 128,
  backgroundTaskIdPattern: "^[A-Za-z0-9_-]+$",
  conversationIdPattern: "^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$",
  maxConversationTitleBytes: 256,
  maxConversationRenameCharacters: 48,
  maxConversationPreviewBytes: 512,
  maxSyncIdBytes: 128,
  decimalU64Pattern: "^(0|[1-9][0-9]{0,19})$",
  maxDecimalU64Characters: 20,
  positiveEpochPattern: "^[1-9][0-9]{0,19}$",
  maxPositiveEpochCharacters: 20,
  recordPayloadPattern:
    "^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$",
  minRecordPayloadEncodedCharacters: 4,
  maxRecordPayloadEncodedCharacters: 87396,
  maxListedConversations: 500,
  maxCataloguePageEntries: 256,
  maxToolStructuredContentBytes: 16384,
  maxToolSteps: 32,
  maxMcpNameBytes: 128,
  maxUiResourceUriBytes: 2048,
  mcpAppInstanceIdPattern:
    "^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$",
  maxMcpArgumentsBytes: 32768,
  maxOpenReviews: 128,
  maxListedReviews: 144,
  maxReviewEntryToolNameBytes: 64,
  maxQuestionEntryMessageBytes: 48,
  maxOpenQuestions: 8,
  maxIssueTitleBytes: 256,
  maxIssueTextBytes: 16384,
  maxArtifactNameBytes: 255,
  maxArtifactQuoteBytes: 2048,
  artifactCommentTextPattern: "^[^\\u0000]*[^\\s\\u0000][^\\u0000]*$",
  maxArtifactCommentTextBytes: 4096,
  maxArtifactAnchorContextCharacters: 32,
  maxReviewInputBytes: 33554432,
  maxReviewOptions: 64,
  maxReviewOptionLabelBytes: 2048,
  maxReviewToolNameBytes: 256,
  maxReviewBytes: 268435456,
  maxReviewRangeBytes: 32768,
  maxMcpResultBytes: 57344,
  maxMcpMessageBytes: 8192,
  minMcpMessageCharacters: 1,
  maxExecutionIdBytes: 256,
  maxMcpContextBytes: 8192,
  maxMcpResourceUriBytes: 2048,
  maxVoiceReadPathCharacters: 1024,
  maxVoiceReadQueryCharacters: 200,
  maxVoiceReadOffset: 9007199254740991,
  mcpAppMimeType: "text/html;profile=mcp-app",
  maxMcpResourceBytes: 4194304,
  mcpResourceDigestPattern: "^[0-9a-f]{64}$",
  mcpResourceTicketPattern: "^[A-Za-z0-9_-]{43}$",
  mcpResourceTicketMs: 60000,
  maxMcpCspDomains: 64,
  maxMcpCspDomainBytes: 512,
  maxMcpDomainBytes: 512,
  maxMcpRemoteMessageCharacters: 512,
} as const
/** Kind/metadata relationships derived from SessionEvent's JSON Schema conditionals. */
export const conversationEventMetadataRules = [
  {
    kind: "turn.accepted",
    required: ["turnId", "status"],
    forbidden: ["toolId", "name", "outcome"],
    values: {
      status: ["accepted"],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
  {
    kind: "turn.started",
    required: ["turnId", "status"],
    forbidden: ["toolId", "name", "outcome"],
    values: {
      status: ["running"],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
  {
    kind: "turn.ended",
    required: ["turnId", "status", "outcome"],
    forbidden: ["toolId", "name"],
    values: {
      status: ["settled"],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
  {
    kind: "tool.updated",
    required: ["turnId", "toolId"],
    forbidden: ["outcome"],
    values: {
      status: ["pending", "running", "completed", "failed"],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
  {
    kind: "state.changed",
    required: ["status"],
    forbidden: ["turnId", "toolId", "name", "outcome"],
    values: {
      status: ["opened"],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
  {
    kind: "state.changed",
    required: ["turnId", "status", "outcome"],
    forbidden: ["toolId", "name"],
    values: {
      status: ["settlement_updated"],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
  {
    kind: "state.changed",
    required: ["turnId", "status"],
    forbidden: ["toolId", "name", "outcome"],
    values: {
      status: [
        "queued",
        "injected",
        "settled",
        "cancelled",
        "not_resumed",
        "waiting_permission",
        "permission_cancelled",
        "permission_declined",
        "permission_deadline_answered",
        "waiting_question",
        "question_closed",
        "stop_requested",
      ],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
] as const
export const ProductMethod = {
  ConnectionAuthenticate: "connection.authenticate",
  ConnectionGet: "connection.get",
  ConnectionRefresh: "connection.refresh",
  GatewayGetHealth: "gateway.getHealth",
  GatewayGetReach: "gateway.getReach",
  IssueProvidersCloseIssue: "issueProviders.closeIssue",
  IssueProvidersCheck: "issueProviders.check",
  GatewayGetActivity: "gateway.getActivity",
  GatewayDrain: "gateway.drain",
  GatewayReopen: "gateway.reopen",
  CredentialsIssue: "credentials.issue",
  CredentialsIssueForWindow: "credentials.issueForWindow",
  CredentialsList: "credentials.list",
  CredentialsRevoke: "credentials.revoke",
  GroupsList: "groups.list",
  GroupsListMembers: "groups.listMembers",
  GroupsCreate: "groups.create",
  PeopleRename: "people.rename",
  OrganizationGetMembershipSource: "organization.getMembershipSource",
  InvitesCreate: "invites.create",
  InvitesList: "invites.list",
  InvitesRevoke: "invites.revoke",
  PeopleRemove: "people.remove",
  PeopleRestore: "people.restore",
  PeopleSetRole: "people.setRole",
  GroupsRename: "groups.rename",
  GroupsMove: "groups.move",
  GroupsDelete: "groups.delete",
  GroupsAddMember: "groups.addMember",
  GroupsRemoveMember: "groups.removeMember",
  CredentialsCreateLoginCode: "credentials.createLoginCode",
  SessionsCreate: "sessions.create",
  SessionsGet: "sessions.get",
  SessionsGetRecordsHead: "sessions.getRecordsHead",
  SessionsListRecords: "sessions.listRecords",
  SessionsList: "sessions.list",
  SessionsListAll: "sessions.listAll",
  SessionsSend: "sessions.send",
  SessionsSteer: "sessions.steer",
  TurnsRemove: "turns.remove",
  TurnsStop: "turns.stop",
  SessionsGetReceipt: "sessions.getReceipt",
  SessionsAddNote: "sessions.addNote",
  SessionsGetNote: "sessions.getNote",
  ReviewsAnswer: "reviews.answer",
  ReviewsRead: "reviews.read",
  QuestionsRead: "questions.read",
  QuestionsAnswer: "questions.answer",
  ReviewsCancel: "reviews.cancel",
  SessionsClose: "sessions.close",
  SessionsArchive: "sessions.archive",
  SessionsUnarchive: "sessions.unarchive",
  SessionsSetCompanion: "sessions.setCompanion",
  SessionsRemoveCompanion: "sessions.removeCompanion",
  SessionsRename: "sessions.rename",
  SessionsListDecisions: "sessions.listDecisions",
  DecisionsSetAutoPick: "decisions.setAutoPick",
  DecisionsExplain: "decisions.explain",
  DecisionsListSettled: "decisions.listSettled",
  DecisionsGetOverview: "decisions.getOverview",
  DecisionsGetHelper: "decisions.getHelper",
  DecisionsSetHelper: "decisions.setHelper",
  DecisionsGetHelperQueue: "decisions.getHelperQueue",
  DecisionsShowAnyway: "decisions.showAnyway",
  DecisionsDeleteHelperNote: "decisions.deleteHelperNote",
  ProjectsListRules: "projects.listRules",
  ProjectsChangeRule: "projects.changeRule",
  SessionsDelete: "sessions.delete",
  SessionsReorderTurns: "sessions.reorderTurns",
  ArtifactsRead: "artifacts.read",
  ArtifactsGet: "artifacts.get",
  ArtifactsListVersions: "artifacts.listVersions",
  ArtifactsList: "artifacts.list",
  ArtifactsMarkOpened: "artifacts.markOpened",
  ArtifactsAddVersion: "artifacts.addVersion",
  ArtifactsCreate: "artifacts.create",
  WindowOpenTab: "window.openTab",
  RecordsList: "records.list",
  RecordsFollow: "records.follow",
  RecordsGet: "records.get",
  RecordsSet: "records.set",
  RecordsDelete: "records.delete",
  WindowShow: "window.show",
  ArtifactsListComments: "artifacts.listComments",
  ArtifactsListReplies: "artifacts.listReplies",
  ArtifactsAddComment: "artifacts.addComment",
  ArtifactsAddReply: "artifacts.addReply",
  ArtifactsResolveComment: "artifacts.resolveComment",
  AttachmentsBeginUpload: "attachments.beginUpload",
  AttachmentsWriteUpload: "attachments.writeUpload",
  AgentAccountsList: "agentAccounts.list",
  AgentAccountsAdd: "agentAccounts.add",
  AgentAccountsRename: "agentAccounts.rename",
  AgentAccountsSetDefault: "agentAccounts.setDefault",
  AgentAccountsSetKey: "agentAccounts.setKey",
  AgentAccountsDelete: "agentAccounts.delete",
  AgentAccountsGetSignInCommand: "agentAccounts.getSignInCommand",
  AwayKeysList: "awayKeys.list",
  AwayKeysSet: "awayKeys.set",
  AwayKeysDelete: "awayKeys.delete",
  AwayKeysLend: "awayKeys.lend",
  SessionCopiesGet: "sessionCopies.get",
  SessionCopiesAdd: "sessionCopies.add",
  SessionCopiesOpen: "sessionCopies.open",
  SessionCopiesClose: "sessionCopies.close",
  SessionCopiesPack: "sessionCopies.pack",
  SessionCopiesDelete: "sessionCopies.delete",
  FolderCallsTake: "folderCalls.take",
  FolderCallsAnswer: "folderCalls.answer",
  SessionPlacesList: "sessionPlaces.list",
  SessionPlacesMove: "sessionPlaces.move",
  HandoversList: "handovers.list",
  HandoversListAsks: "handovers.listAsks",
  HandoversStart: "handovers.start",
  HandoversAccept: "handovers.accept",
  HandoversDecline: "handovers.decline",
  HandoversEnd: "handovers.end",
  AgentsList: "agents.list",
  AgentsListDetails: "agents.listDetails",
  AgentsApplyLaunchSources: "agents.applyLaunchSources",
  AgentsSetLaunchSource: "agents.setLaunchSource",
  AgentsSetNativeHooks: "agents.setNativeHooks",
  AgentsFollow: "agents.follow",
  FollowsStop: "follows.stop",
  AgentsListRuntimes: "agents.listRuntimes",
  AgentsCheckRuntimes: "agents.checkRuntimes",
  AgentsSetExecutablePath: "agents.setExecutablePath",
  AgentsSetEnabled: "agents.setEnabled",
  SessionsSetApprovalMode: "sessions.setApprovalMode",
  GatewaySetAutoContinue: "gateway.setAutoContinue",
  SessionsGetCatalogHead: "sessions.getCatalogHead",
  SessionsListCatalog: "sessions.listCatalog",
  SessionsGetCatalogEntry: "sessions.getCatalogEntry",
  McpAppsCallTool: "mcpApps.callTool",
  McpAppsGetResource: "mcpApps.getResource",
  McpAppsRelease: "mcpApps.release",
  McpAppsSendMessage: "mcpApps.sendMessage",
  McpAppsSetModelContext: "mcpApps.setModelContext",
  McpServersList: "mcpServers.list",
  McpServersSave: "mcpServers.save",
  McpServersDelete: "mcpServers.delete",
  McpServersCheck: "mcpServers.check",
  McpServersAuthorize: "mcpServers.authorize",
  McpServersRevoke: "mcpServers.revoke",
  PluginsListTrusted: "plugins.listTrusted",
  PluginsRevokeTrust: "plugins.revokeTrust",
  PluginsCreateStarter: "plugins.createStarter",
  PluginsReview: "plugins.review",
  PluginsInstall: "plugins.install",
  PluginsUpdate: "plugins.update",
  PluginsList: "plugins.list",
  PluginsGetPackage: "plugins.getPackage",
  PluginsListCatalog: "plugins.listCatalog",
  PluginsGetCatalogPackage: "plugins.getCatalogPackage",
  PluginsUninstall: "plugins.uninstall",
  PluginsSetVersionApproved: "plugins.setVersionApproved",
  PluginsSetSourceBlocked: "plugins.setSourceBlocked",
  PluginsSetPinned: "plugins.setPinned",
  PluginsGetPermissions: "plugins.getPermissions",
  PluginsSetPermission: "plugins.setPermission",
  PluginsIssueCredential: "plugins.issueCredential",
  PluginsRevokeCredentials: "plugins.revokeCredentials",
  PluginsStopSessions: "plugins.stopSessions",
  PluginsBeginTransfer: "plugins.beginTransfer",
  PluginsWriteTransfer: "plugins.writeTransfer",
  PluginsReadTransfer: "plugins.readTransfer",
  PhonesGetEndpoint: "phones.getEndpoint",
  PhonesAuthorize: "phones.authorize",
  PhonesGetAuthorization: "phones.getAuthorization",
  PairingsCreate: "pairings.create",
  PairingsList: "pairings.list",
  PairingsGet: "pairings.get",
  PairingsApprove: "pairings.approve",
  PairingsDeny: "pairings.deny",
  PairingsCancel: "pairings.cancel",
  PairingsSetLinking: "pairings.setLinking",
  PairingsSetTunnel: "pairings.setTunnel",
  PairingsGetTunnel: "pairings.getTunnel",
  GithubSetLiveEvents: "github.setLiveEvents",
  GithubGetStatus: "github.getStatus",
  GithubConnect: "github.connect",
  MachinesGetOverview: "machines.getOverview",
  GithubCancelConnect: "github.cancelConnect",
  GithubDisconnect: "github.disconnect",
  GithubListRepositories: "github.listRepositories",
  GithubGetFeed: "github.getFeed",
  GithubListIssues: "github.listIssues",
  GithubGetDescription: "github.getDescription",
  GithubListComments: "github.listComments",
  GithubAddComment: "github.addComment",
  GithubAddReaction: "github.addReaction",
  GithubRemoveReaction: "github.removeReaction",
  PeerGatewaysAdd: "peerGateways.add",
  PeerGatewaysList: "peerGateways.list",
  PeerGatewaysRemove: "peerGateways.remove",
  PeerGatewaysSetRelay: "peerGateways.setRelay",
  PeerGatewaysSetCopied: "peerGateways.setCopied",
  RemoteGatewaysList: "remoteGateways.list",
  RemoteGatewaysAdd: "remoteGateways.add",
  RemoteGatewaysRemove: "remoteGateways.remove",
  RemoteGatewaysGetCredential: "remoteGateways.getCredential",
  GrantsFollow: "grants.follow",
  SessionsFollowView: "sessions.followView",
  TurnsFollowView: "turns.followView",
  SessionsFollowList: "sessions.followList",
  GrantsSet: "grants.set",
  GrantsRevoke: "grants.revoke",
  GrantsList: "grants.list",
  LinkedFoldersAdd: "linkedFolders.add",
  LinkedFoldersRemove: "linkedFolders.remove",
  LinkedFoldersList: "linkedFolders.list",
  FolderAsksAnswer: "folderAsks.answer",
  FolderGrantsSet: "folderGrants.set",
  FolderGrantsRevoke: "folderGrants.revoke",
  FolderGrantsList: "folderGrants.list",
  PermissionRulesList: "permissionRules.list",
  PermissionRulesRevoke: "permissionRules.revoke",
  WindowPublish: "window.publish",
  WindowAnswer: "window.answer",
  WindowGet: "window.get",
  WindowArrange: "window.arrange",
  WindowClosePane: "window.closePane",
  ProjectsCreate: "projects.create",
  OwnersSet: "owners.set",
  OwnersList: "owners.list",
  OwnersListPeople: "owners.listPeople",
  ProjectsList: "projects.list",
  ProjectsSetCoordinator: "projects.setCoordinator",
  ProjectsSetDefaults: "projects.setDefaults",
  ProjectsSetHome: "projects.setHome",
  ProjectsPackFolder: "projects.packFolder",
  ProjectsReadFolderPack: "projects.readFolderPack",
  ProjectsGetIcon: "projects.getIcon",
  ProjectsWriteFolderPack: "projects.writeFolderPack",
  ReplyStylesGet: "replyStyles.get",
  ReplyStylesSet: "replyStyles.set",
  StepAgentsGet: "stepAgents.get",
  StepAgentsSet: "stepAgents.set",
  SessionsFollow: "sessions.follow",
  SessionsGetEarlier: "sessions.getEarlier",
  SessionsGetIdentity: "sessions.getIdentity",
  SessionsGetTranscript: "sessions.getTranscript",
  SessionsSearchTranscript: "sessions.searchTranscript",
  AttachmentsRead: "attachments.read",
  SessionsGetActiveTurn: "sessions.getActiveTurn",
  SessionsSetModel: "sessions.setModel",
  SessionsSetAgent: "sessions.setAgent",
  SessionsStartFresh: "sessions.startFresh",
  SessionsFork: "sessions.fork",
  SecretsList: "secrets.list",
  SecretsSet: "secrets.set",
  SecretsLend: "secrets.lend",
  SecretsDelete: "secrets.delete",
  VaultGetStatus: "vault.getStatus",
  VaultCreate: "vault.create",
  VaultUnlock: "vault.unlock",
  VaultSetPassphrase: "vault.setPassphrase",
  VaultCreateRecoveryCode: "vault.createRecoveryCode",
  VaultConfirmRecoveryCode: "vault.confirmRecoveryCode",
  VaultUnlockWithRecoveryCode: "vault.unlockWithRecoveryCode",
  VaultLock: "vault.lock",
  BoatGetStatus: "boat.getStatus",
  BoatConnect: "boat.connect",
  BoatSignIn: "boat.signIn",
  BoatCancelSignIn: "boat.cancelSignIn",
  BoatDisconnect: "boat.disconnect",
  Agent37GetStatus: "agent37.getStatus",
  Agent37Connect: "agent37.connect",
  Agent37Disconnect: "agent37.disconnect",
  BoxesGetProvider: "boxes.getProvider",
  BoxesSetProvider: "boxes.setProvider",
  PreviewsOpen: "previews.open",
  MachineFoldersListPlaces: "machineFolders.listPlaces",
  MachineFoldersList: "machineFolders.list",
  MachineFoldersSearch: "machineFolders.search",
  MachineFoldersCreate: "machineFolders.create",
  AwsSetupListProfiles: "awsSetup.listProfiles",
  AwsSetupBegin: "awsSetup.begin",
  AwsSetupGet: "awsSetup.get",
  AwsSetupPlan: "awsSetup.plan",
  AwsSetupGoBack: "awsSetup.goBack",
  AwsSetupApprove: "awsSetup.approve",
  AwsSetupDelete: "awsSetup.delete",
  AwsSetupRetry: "awsSetup.retry",
  AwsSetupClose: "awsSetup.close",
  AwsSetupGetGateway: "awsSetup.getGateway",
  AwsSetupGetTemplate: "awsSetup.getTemplate",
  AwsSignInBegin: "awsSignIn.begin",
  AwsSignInRenew: "awsSignIn.renew",
  AwsSignInGet: "awsSignIn.get",
  AwsSignInAnswer: "awsSignIn.answer",
  AwsSignInCancel: "awsSignIn.cancel",
  BoxesList: "boxes.list",
  BoxesCreate: "boxes.create",
  BoxesEnsure: "boxes.ensure",
  BoxesWake: "boxes.wake",
  BoxesSleep: "boxes.sleep",
  BoxesRename: "boxes.rename",
  BoxesDelete: "boxes.delete",
  BoxesRemove: "boxes.remove",
  SessionsGetWebhookCursor: "sessions.getWebhookCursor",
  SessionsResetWebhookCursor: "sessions.resetWebhookCursor",
  SessionsResetSandbox: "sessions.resetSandbox",
  VoiceGetStatus: "voice.getStatus",
  VoiceSetKey: "voice.setKey",
  VoiceDeleteKey: "voice.deleteKey",
  VoiceStartCall: "voice.startCall",
  VoiceCallTool: "voice.callTool",
  VoiceRenewCall: "voice.renewCall",
  VoiceEndCall: "voice.endCall",
  TerminalsOpen: "terminals.open",
  TerminalsList: "terminals.list",
  TerminalsAttach: "terminals.attach",
  TerminalsFocus: "terminals.focus",
  TerminalsFit: "terminals.fit",
  TerminalsDetach: "terminals.detach",
  TerminalsWrite: "terminals.write",
  TerminalsGetHistory: "terminals.getHistory",
  TerminalsGetText: "terminals.getText",
  TerminalsClose: "terminals.close",
  TerminalsRename: "terminals.rename",
  TerminalsGetResumeSettings: "terminals.getResumeSettings",
  TerminalsSetResumeSettings: "terminals.setResumeSettings",
  TerminalsDeleteSaved: "terminals.deleteSaved",
  IssuesCreate: "issues.create",
  IssuesList: "issues.list",
  IssuesGet: "issues.get",
  IssuesOpenSlot: "issues.openSlot",
  IssuesCallSlot: "issues.callSlot",
  IssuesCloseSlot: "issues.closeSlot",
  IssuesGetText: "issues.getText",
  IssuesUpdate: "issues.update",
  IssuesSetStatus: "issues.setStatus",
  IssuesSetLead: "issues.setLead",
  IssuesSetHelper: "issues.setHelper",
  IssuesAddComment: "issues.addComment",
  IssuesSetExternalLink: "issues.setExternalLink",
  ChangesList: "changes.list",
  ChangesReadFile: "changes.readFile",
  ChangesGetGuide: "changes.getGuide",
  ChangesSetGuide: "changes.setGuide",
  IssuesGetSource: "issues.getSource",
  IssuesSetSource: "issues.setSource",
  IssuesSyncSource: "issues.syncSource",
  IssuesGetGithub: "issues.getGithub",
  IssuesFollow: "issues.follow",
  IssuesListChildren: "issues.listChildren",
  SharesSet: "shares.set",
  SharesRevoke: "shares.revoke",
  SharesList: "shares.list",
  SharesListReceived: "shares.listReceived",
  SharesListSessions: "shares.listSessions",
  SharesGetCandidates: "shares.getCandidates",
  OrganizationListKeys: "organization.listKeys",
  OrganizationAttestGateway: "organization.attestGateway",
  OrganizationAttestGuest: "organization.attestGuest",
  ShareOffersCreate: "shareOffers.create",
  ShareOffersRevoke: "shareOffers.revoke",
  ShareOffersList: "shareOffers.list",
  OrganizationLink: "organization.link",
  OrganizationProveGateway: "organization.proveGateway",
  OrganizationUnlink: "organization.unlink",
  EnterpriseGet: "enterprise.get",
  EnterpriseLeave: "enterprise.leave",
  EnterpriseGetInvite: "enterprise.getInvite",
  EnterpriseJoin: "enterprise.join",
  EnterpriseRenewLink: "enterprise.renewLink",
  EnterpriseListInvites: "enterprise.listInvites",
  EnterpriseListAdmins: "enterprise.listAdmins",
  EnterprisePrepareChange: "enterprise.prepareChange",
  EnterpriseCreateInvite: "enterprise.createInvite",
  EnterpriseRevokeInvite: "enterprise.revokeInvite",
  EnterpriseRemoveOrganization: "enterprise.removeOrganization",
  EnterpriseSetPolicy: "enterprise.setPolicy",
  EnterpriseSetIdentity: "enterprise.setIdentity",
  EnterpriseSetAdmins: "enterprise.setAdmins",
  EnterpriseRenamePerson: "enterprise.renamePerson",
  EnterpriseSuspendPerson: "enterprise.suspendPerson",
  EnterpriseRemovePerson: "enterprise.removePerson",
  EnterpriseRestorePerson: "enterprise.restorePerson",
  EnterpriseListPeople: "enterprise.listPeople",
  OrganizationGetPolicy: "organization.getPolicy",
  OrganizationSetPolicy: "organization.setPolicy",
  EnterpriseSearchPeople: "enterprise.searchPeople",
  EnterpriseListTeams: "enterprise.listTeams",
  OrganizationGetLink: "organization.getLink",
  GuestsRefresh: "guests.refresh",
  GuestsGetKey: "guests.getKey",
  GuestsDial: "guests.dial",
  GuestsHangUp: "guests.hangUp",
  VisitorsAttest: "visitors.attest",
  VisitorsListOffers: "visitors.listOffers",
  BudgetsList: "budgets.list",
  BudgetsSet: "budgets.set",
  BudgetsDelete: "budgets.delete",
  UsageListModelRequests: "usage.listModelRequests",
  UsageGetSummary: "usage.getSummary",
  ModelKeysList: "modelKeys.list",
  ModelKeysSet: "modelKeys.set",
  ModelKeysDelete: "modelKeys.delete",
  AgentProfilesList: "agentProfiles.list",
  AgentProfilesSave: "agentProfiles.save",
  AgentProfilesDelete: "agentProfiles.delete",
  AgentProfilesAddConnector: "agentProfiles.addConnector",
  AgentProfilesRemoveConnector: "agentProfiles.removeConnector",
  ConnectorsList: "connectors.list",
  ConnectorsCreate: "connectors.create",
  ConnectorsDelete: "connectors.delete",
  SessionsSetProfile: "sessions.setProfile",
  ConnectorsAuthorize: "connectors.authorize",
  ConnectorsRevoke: "connectors.revoke",
  GithubAppGet: "githubApp.get",
  GithubAppRegister: "githubApp.register",
  CloudGetStatus: "cloud.getStatus",
  CloudSignIn: "cloud.signIn",
  CloudCancelSignIn: "cloud.cancelSignIn",
  CloudDisconnect: "cloud.disconnect",
  WebhooksList: "webhooks.list",
  WebhooksCreate: "webhooks.create",
  WebhooksSetSigningSecret: "webhooks.setSigningSecret",
  WebhooksRevoke: "webhooks.revoke",
  WebhooksListDeadLetters: "webhooks.listDeadLetters",
  WebhooksRemoveDeadLetter: "webhooks.removeDeadLetter",
  ArtifactsCreateBlank: "artifacts.createBlank",
  ArtifactsRename: "artifacts.rename",
  ArtifactsMove: "artifacts.move",
  ArtifactsDelete: "artifacts.delete",
  ArtifactsListSessions: "artifacts.listSessions",
  ArtifactsLinkSession: "artifacts.linkSession",
  ArtifactsUnlinkSession: "artifacts.unlinkSession",
  ArtifactsFollow: "artifacts.follow",
  FoldersList: "folders.list",
  FoldersCreate: "folders.create",
  FoldersRename: "folders.rename",
  FoldersMove: "folders.move",
  FoldersDelete: "folders.delete",
  DocsJoin: "docs.join",
  DocsKeep: "docs.keep",
  DocsGetPersonKey: "docs.getPersonKey",
  DocsGetPart: "docs.getPart",
  DocsChange: "docs.change",
  DocsSetPresence: "docs.setPresence",
  DocsSaveVersion: "docs.saveVersion",
  DocsLeave: "docs.leave",
  PagesList: "pages.list",
  PagesFindByArtifact: "pages.findByArtifact",
  PagesGet: "pages.get",
  PagesListReleases: "pages.listReleases",
  PagesListSaves: "pages.listSaves",
  PagesListVisits: "pages.listVisits",
  PagesPublish: "pages.publish",
  PagesRestoreRelease: "pages.restoreRelease",
  PagesRestoreSave: "pages.restoreSave",
  PagesSetAccess: "pages.setAccess",
  PagesReplaceLink: "pages.replaceLink",
  PagesSetOptions: "pages.setOptions",
  PagesSetLive: "pages.setLive",
  PagesSetServerUnlock: "pages.setServerUnlock",
  PagesUnpublish: "pages.unpublish",
  PagesDelete: "pages.delete",
  PagesInvite: "pages.invite",
  PagesSetRole: "pages.setRole",
  PagesRemovePerson: "pages.removePerson",
  PagesPublishDraft: "pages.publishDraft",
  PagesCloseDraft: "pages.closeDraft",
  PagesListPeople: "pages.listPeople",
  PagesCopy: "pages.copy",
  PagesCreateArtifact: "pages.createArtifact",
  PagesGetStanding: "pages.getStanding",
  CopiesGetStatus: "copies.getStatus",
  CopiesSet: "copies.set",
  CopiesSetArtifact: "copies.setArtifact",
  CopiesListComputers: "copies.listComputers",
  CopiesList: "copies.list",
  CopiesFind: "copies.find",
  CopiesRead: "copies.read",
  AccountKeyGetStatus: "accountKey.getStatus",
  AccountKeyCreate: "accountKey.create",
  AccountKeyRequestApproval: "accountKey.requestApproval",
  AccountKeyConfirmRequest: "accountKey.confirmRequest",
  AccountKeyCancelRequest: "accountKey.cancelRequest",
  AccountKeyListApprovals: "accountKey.listApprovals",
  AccountKeyApprove: "accountKey.approve",
  AccountKeyDeny: "accountKey.deny",
  AccountKeyRecover: "accountKey.recover",
  AccountKeyListDevices: "accountKey.listDevices",
  AccountKeyRemoveDevice: "accountKey.removeDevice",
  AccountKeySignOutDevice: "accountKey.signOutDevice",
  AccountKeyReplaceCode: "accountKey.replaceCode",
  AccountKeyAcceptReplaced: "accountKey.acceptReplaced",
  AccountKeySetServerAccess: "accountKey.setServerAccess",
  AccountKeyListUnlocks: "accountKey.listUnlocks",
  CloudGetUsage: "cloud.getUsage",
  ComputeAccountsList: "computeAccounts.list",
  ComputeAccountsConnect: "computeAccounts.connect",
  ComputeAccountsDisconnect: "computeAccounts.disconnect",
  ComputePricesList: "computePrices.list",
  ComputeOffersList: "computeOffers.list",
  ComputeGroupsList: "computeGroups.list",
  ComputeGroupsGet: "computeGroups.get",
  ComputeGroupsStart: "computeGroups.start",
  ComputeGroupsStop: "computeGroups.stop",
  ComputeGroupsListAddresses: "computeGroups.listAddresses",
  ComputeGroupsRunScript: "computeGroups.runScript",
  ComputeJobsStart: "computeJobs.start",
  ComputeJobsGet: "computeJobs.get",
  ComputeJobsStop: "computeJobs.stop",
  SimulatorsList: "simulators.list",
  SimulatorsGetScreen: "simulators.getScreen",
  SimulatorsGetPicture: "simulators.getPicture",
  SimulatorsWatch: "simulators.watch",
  SimulatorsStart: "simulators.start",
  SimulatorsStop: "simulators.stop",
  SimulatorsTap: "simulators.tap",
  SimulatorsDrag: "simulators.drag",
  SimulatorsType: "simulators.type",
  SimulatorsPress: "simulators.press",
  SimulatorsInstall: "simulators.install",
  SimulatorsCancelInstall: "simulators.cancelInstall",
  WorkflowsList: "workflows.list",
  WorkflowsFollowList: "workflows.followList",
  WorkflowsGet: "workflows.get",
  WorkflowsSave: "workflows.save",
  WorkflowsDelete: "workflows.delete",
  WorkflowsRunScript: "workflows.runScript",
  WorkflowRunsList: "workflowRuns.list",
  WorkflowRunsFollowList: "workflowRuns.followList",
  WorkflowRunsGet: "workflowRuns.get",
  WorkflowRunsFollowView: "workflowRuns.followView",
  WorkflowRunsGetStep: "workflowRuns.getStep",
  WorkflowRunsStart: "workflowRuns.start",
  WorkflowRunsAnswer: "workflowRuns.answer",
  WorkflowRunsStop: "workflowRuns.stop",
  WorkflowRunsRetry: "workflowRuns.retry",
} as const
export const ProductEvent = {
  ConnectionChallenged: "connection.challenged",
  ConnectionEnded: "connection.ended",
  FollowsChanged: "follows.changed",
  FollowsEnded: "follows.ended",
  ReviewsWaitingChanged: "reviews.waitingChanged",
  PairingsWaitingChanged: "pairings.waitingChanged",
  WindowAsked: "window.asked",
  TerminalsOutputAdded: "terminals.outputAdded",
  WindowAgentTabsChanged: "window.agentTabsChanged",
  TerminalsListChanged: "terminals.listChanged",
  ProjectsRuleChanged: "projects.ruleChanged",
  DocsChanged: "docs.changed",
  DocsPresenceChanged: "docs.presenceChanged",
  DocsFollowEnded: "docs.followEnded",
  RemoteGatewaysListChanged: "remoteGateways.listChanged",
} as const
/** Every right each right gives, itself among them. */
export const appRightsIncluded: Readonly<Record<PluginRight, readonly PluginRight[]>> = {
  "sessions.read": ["sessions.read"],
  "sessions.change": ["sessions.read", "sessions.change"],
  "sessions.read.everywhere": ["sessions.read", "sessions.read.everywhere"],
  "sessions.change.everywhere": [
    "sessions.read",
    "sessions.change",
    "sessions.read.everywhere",
    "sessions.change.everywhere",
  ],
  "issues.read": ["issues.read"],
  "issues.change": ["issues.read", "issues.change"],
  "issues.read.everywhere": ["issues.read", "issues.read.everywhere"],
  "issues.change.everywhere": [
    "issues.read",
    "issues.change",
    "issues.read.everywhere",
    "issues.change.everywhere",
  ],
  "artifacts.read": ["artifacts.read"],
  "artifacts.change": ["artifacts.read", "artifacts.change"],
  "artifacts.read.everywhere": ["artifacts.read", "artifacts.read.everywhere"],
  "artifacts.change.everywhere": [
    "artifacts.read",
    "artifacts.change",
    "artifacts.read.everywhere",
    "artifacts.change.everywhere",
  ],
  "records.read": ["records.read"],
  "records.change": ["records.read", "records.change"],
  "window.change": ["window.change"],
  "window.read.everywhere": ["window.read.everywhere"],
  "window.change.everywhere": [
    "window.change",
    "window.read.everywhere",
    "window.change.everywhere",
  ],
  "machines.read.everywhere": ["machines.read.everywhere"],
  "machines.change.everywhere": [
    "machines.read.everywhere",
    "machines.change.everywhere",
  ],
  "terminals.read.everywhere": ["terminals.read.everywhere"],
  "terminals.change.everywhere": [
    "terminals.read.everywhere",
    "terminals.change.everywhere",
  ],
  "sharing.read": ["sharing.read"],
  "sharing.change": ["sharing.read", "sharing.change"],
  "sharing.read.everywhere": ["sharing.read", "sharing.read.everywhere"],
  "sharing.change.everywhere": [
    "sharing.read",
    "sharing.change",
    "sharing.read.everywhere",
    "sharing.change.everywhere",
  ],
  "voice.read.everywhere": ["voice.read.everywhere"],
  "voice.change.everywhere": ["voice.read.everywhere", "voice.change.everywhere"],
  "usage.read.everywhere": ["usage.read.everywhere"],
  "usage.change.everywhere": ["usage.read.everywhere", "usage.change.everywhere"],
  "agents.read": ["agents.read"],
  "agents.change.everywhere": ["agents.read", "agents.change.everywhere"],
  "projects.read": ["projects.read"],
  "projects.change": ["projects.read", "projects.change"],
  "projects.read.everywhere": ["projects.read", "projects.read.everywhere"],
  "projects.change.everywhere": [
    "projects.read",
    "projects.change",
    "projects.read.everywhere",
    "projects.change.everywhere",
  ],
  "compute.read.everywhere": ["compute.read.everywhere"],
  "compute.change.everywhere": ["compute.read.everywhere", "compute.change.everywhere"],
  "simulators.read.everywhere": ["simulators.read.everywhere"],
  "simulators.change.everywhere": [
    "simulators.read.everywhere",
    "simulators.change.everywhere",
  ],
  "workflows.read.everywhere": ["workflows.read.everywhere"],
  "workflows.change.everywhere": [
    "workflows.read.everywhere",
    "workflows.change.everywhere",
  ],
  everything: [
    "sessions.read",
    "sessions.change",
    "sessions.read.everywhere",
    "sessions.change.everywhere",
    "issues.read",
    "issues.change",
    "issues.read.everywhere",
    "issues.change.everywhere",
    "artifacts.read",
    "artifacts.change",
    "artifacts.read.everywhere",
    "artifacts.change.everywhere",
    "records.read",
    "records.change",
    "window.change",
    "window.read.everywhere",
    "window.change.everywhere",
    "machines.read.everywhere",
    "machines.change.everywhere",
    "terminals.read.everywhere",
    "terminals.change.everywhere",
    "sharing.read",
    "sharing.change",
    "sharing.read.everywhere",
    "sharing.change.everywhere",
    "voice.read.everywhere",
    "voice.change.everywhere",
    "usage.read.everywhere",
    "usage.change.everywhere",
    "agents.read",
    "agents.change.everywhere",
    "projects.read",
    "projects.change",
    "projects.read.everywhere",
    "projects.change.everywhere",
    "compute.read.everywhere",
    "compute.change.everywhere",
    "simulators.read.everywhere",
    "simulators.change.everywhere",
    "workflows.read.everywhere",
    "workflows.change.everywhere",
    "everything",
  ],
}
/** The rights that are off until the person turns them on. */
export const appRightsStartOff: readonly PluginRight[] = [
  "sessions.read.everywhere",
  "sessions.change.everywhere",
  "issues.read.everywhere",
  "issues.change.everywhere",
  "artifacts.read.everywhere",
  "artifacts.change.everywhere",
  "window.read.everywhere",
  "window.change.everywhere",
  "machines.read.everywhere",
  "machines.change.everywhere",
  "terminals.read.everywhere",
  "terminals.change.everywhere",
  "sharing.read.everywhere",
  "sharing.change.everywhere",
  "voice.read.everywhere",
  "voice.change.everywhere",
  "usage.read.everywhere",
  "usage.change.everywhere",
  "agents.change.everywhere",
  "projects.read.everywhere",
  "projects.change.everywhere",
  "compute.read.everywhere",
  "compute.change.everywhere",
  "simulators.read.everywhere",
  "simulators.change.everywhere",
  "workflows.read.everywhere",
  "workflows.change.everywhere",
  "everything",
]
/** What a person's own work asks for, one permission for each thing and what is done to it. */
export const workPermissions = [
  "agents.change",
  "artifacts.change",
  "docs.change",
  "issues.change",
  "issues.read",
  "organization.change",
  "organization.read",
  "organization.visit",
  "plugins.change",
  "projects.change",
  "projects.read",
  "records.change",
  "sessions.change",
  "sessions.read",
  "sharing.change",
  "sharing.read",
  "voice.change",
  "window.change",
  "window.read",
  "workflows.change",
  "workflows.read",
] as const
/** What reading the gateway and what it keeps asks for. */
export const readPermissions = [
  "agents.read",
  "artifacts.read",
  "docs.read",
  "machines.read",
  "plugins.read",
  "records.read",
  "sessions.history",
  "voice.read",
] as const
/** What administering the gateway asks for. */
export const managePermissions = [
  "account.manage",
  "accountKey.change",
  "accountKey.read",
  "agents.manage",
  "cloud.manage",
  "compute.manage",
  "copies.change",
  "copies.read",
  "issues.manage",
  "machines.manage",
  "organization.manage",
  "pages.publish",
  "pages.read",
  "pages.share",
  "plugins.manage",
  "sessions.manage",
  "sharing.manage",
  "simulators.manage",
  "terminals.manage",
  "usage.manage",
  "voice.manage",
  "window.manage",
] as const
/** What seeing whether the gateway and its agents are well asks for. */
export const gatewayReaderPermissions = ["machines.read", "agents.read"] as const
/** What an owner's phone is given, in the order the gateway issues it. */
export const ownerPhonePermissions = [
  "sessions.history",
  "agents.read",
  "artifacts.change",
  "artifacts.read",
  "issues.change",
  "issues.read",
  "machines.read",
  "projects.read",
  "sessions.change",
  "sessions.read",
] as const
/** What a paired device or gateway that reads is given, in the order the gateway issues it. */
export const pairedReaderPermissions = ["sessions.history", "artifacts.read"] as const
export const ProductHandshakeMethod = "connection.authenticate" as const
export const productReadyMethods = [
  "connection.get",
  "connection.refresh",
  "gateway.getHealth",
  "gateway.getReach",
  "issueProviders.closeIssue",
  "issueProviders.check",
  "gateway.getActivity",
  "gateway.drain",
  "gateway.reopen",
  "credentials.issue",
  "credentials.issueForWindow",
  "credentials.list",
  "credentials.revoke",
  "groups.list",
  "groups.listMembers",
  "groups.create",
  "people.rename",
  "organization.getMembershipSource",
  "invites.create",
  "invites.list",
  "invites.revoke",
  "people.remove",
  "people.restore",
  "people.setRole",
  "groups.rename",
  "groups.move",
  "groups.delete",
  "groups.addMember",
  "groups.removeMember",
  "credentials.createLoginCode",
  "sessions.create",
  "sessions.get",
  "sessions.getRecordsHead",
  "sessions.listRecords",
  "sessions.list",
  "sessions.listAll",
  "sessions.send",
  "sessions.steer",
  "turns.remove",
  "turns.stop",
  "sessions.getReceipt",
  "sessions.addNote",
  "sessions.getNote",
  "reviews.answer",
  "reviews.read",
  "questions.read",
  "questions.answer",
  "reviews.cancel",
  "sessions.close",
  "sessions.archive",
  "sessions.unarchive",
  "sessions.setCompanion",
  "sessions.removeCompanion",
  "sessions.rename",
  "sessions.listDecisions",
  "decisions.setAutoPick",
  "decisions.explain",
  "decisions.listSettled",
  "decisions.getOverview",
  "decisions.getHelper",
  "decisions.setHelper",
  "decisions.getHelperQueue",
  "decisions.showAnyway",
  "decisions.deleteHelperNote",
  "projects.listRules",
  "projects.changeRule",
  "sessions.delete",
  "sessions.reorderTurns",
  "artifacts.read",
  "artifacts.get",
  "artifacts.listVersions",
  "artifacts.list",
  "artifacts.markOpened",
  "artifacts.addVersion",
  "artifacts.create",
  "window.openTab",
  "records.list",
  "records.follow",
  "records.get",
  "records.set",
  "records.delete",
  "window.show",
  "artifacts.listComments",
  "artifacts.listReplies",
  "artifacts.addComment",
  "artifacts.addReply",
  "artifacts.resolveComment",
  "attachments.beginUpload",
  "attachments.writeUpload",
  "agentAccounts.list",
  "agentAccounts.add",
  "agentAccounts.rename",
  "agentAccounts.setDefault",
  "agentAccounts.setKey",
  "agentAccounts.delete",
  "agentAccounts.getSignInCommand",
  "awayKeys.list",
  "awayKeys.set",
  "awayKeys.delete",
  "awayKeys.lend",
  "sessionCopies.get",
  "sessionCopies.add",
  "sessionCopies.open",
  "sessionCopies.close",
  "sessionCopies.pack",
  "sessionCopies.delete",
  "folderCalls.take",
  "folderCalls.answer",
  "sessionPlaces.list",
  "sessionPlaces.move",
  "handovers.list",
  "handovers.listAsks",
  "handovers.start",
  "handovers.accept",
  "handovers.decline",
  "handovers.end",
  "agents.list",
  "agents.listDetails",
  "agents.applyLaunchSources",
  "agents.setLaunchSource",
  "agents.setNativeHooks",
  "agents.follow",
  "follows.stop",
  "agents.listRuntimes",
  "agents.checkRuntimes",
  "agents.setExecutablePath",
  "agents.setEnabled",
  "sessions.setApprovalMode",
  "gateway.setAutoContinue",
  "sessions.getCatalogHead",
  "sessions.listCatalog",
  "sessions.getCatalogEntry",
  "mcpApps.callTool",
  "mcpApps.getResource",
  "mcpApps.release",
  "mcpApps.sendMessage",
  "mcpApps.setModelContext",
  "mcpServers.list",
  "mcpServers.save",
  "mcpServers.delete",
  "mcpServers.check",
  "mcpServers.authorize",
  "mcpServers.revoke",
  "plugins.listTrusted",
  "plugins.revokeTrust",
  "plugins.createStarter",
  "plugins.review",
  "plugins.install",
  "plugins.update",
  "plugins.list",
  "plugins.getPackage",
  "plugins.listCatalog",
  "plugins.getCatalogPackage",
  "plugins.uninstall",
  "plugins.setVersionApproved",
  "plugins.setSourceBlocked",
  "plugins.setPinned",
  "plugins.getPermissions",
  "plugins.setPermission",
  "plugins.issueCredential",
  "plugins.revokeCredentials",
  "plugins.stopSessions",
  "plugins.beginTransfer",
  "plugins.writeTransfer",
  "plugins.readTransfer",
  "phones.getEndpoint",
  "phones.authorize",
  "phones.getAuthorization",
  "pairings.create",
  "pairings.list",
  "pairings.get",
  "pairings.approve",
  "pairings.deny",
  "pairings.cancel",
  "pairings.setLinking",
  "pairings.setTunnel",
  "pairings.getTunnel",
  "github.setLiveEvents",
  "github.getStatus",
  "github.connect",
  "machines.getOverview",
  "github.cancelConnect",
  "github.disconnect",
  "github.listRepositories",
  "github.getFeed",
  "github.listIssues",
  "github.getDescription",
  "github.listComments",
  "github.addComment",
  "github.addReaction",
  "github.removeReaction",
  "peerGateways.add",
  "peerGateways.list",
  "peerGateways.remove",
  "peerGateways.setRelay",
  "peerGateways.setCopied",
  "remoteGateways.list",
  "remoteGateways.add",
  "remoteGateways.remove",
  "remoteGateways.getCredential",
  "grants.follow",
  "sessions.followView",
  "turns.followView",
  "sessions.followList",
  "grants.set",
  "grants.revoke",
  "grants.list",
  "linkedFolders.add",
  "linkedFolders.remove",
  "linkedFolders.list",
  "folderAsks.answer",
  "folderGrants.set",
  "folderGrants.revoke",
  "folderGrants.list",
  "permissionRules.list",
  "permissionRules.revoke",
  "window.publish",
  "window.answer",
  "window.get",
  "window.arrange",
  "window.closePane",
  "projects.create",
  "owners.set",
  "owners.list",
  "owners.listPeople",
  "projects.list",
  "projects.setCoordinator",
  "projects.setDefaults",
  "projects.setHome",
  "projects.packFolder",
  "projects.readFolderPack",
  "projects.getIcon",
  "projects.writeFolderPack",
  "replyStyles.get",
  "replyStyles.set",
  "stepAgents.get",
  "stepAgents.set",
  "sessions.follow",
  "sessions.getEarlier",
  "sessions.getIdentity",
  "sessions.getTranscript",
  "sessions.searchTranscript",
  "attachments.read",
  "sessions.getActiveTurn",
  "sessions.setModel",
  "sessions.setAgent",
  "sessions.startFresh",
  "sessions.fork",
  "secrets.list",
  "secrets.set",
  "secrets.lend",
  "secrets.delete",
  "vault.getStatus",
  "vault.create",
  "vault.unlock",
  "vault.setPassphrase",
  "vault.createRecoveryCode",
  "vault.confirmRecoveryCode",
  "vault.unlockWithRecoveryCode",
  "vault.lock",
  "boat.getStatus",
  "boat.connect",
  "boat.signIn",
  "boat.cancelSignIn",
  "boat.disconnect",
  "agent37.getStatus",
  "agent37.connect",
  "agent37.disconnect",
  "boxes.getProvider",
  "boxes.setProvider",
  "previews.open",
  "machineFolders.listPlaces",
  "machineFolders.list",
  "machineFolders.search",
  "machineFolders.create",
  "awsSetup.listProfiles",
  "awsSetup.begin",
  "awsSetup.get",
  "awsSetup.plan",
  "awsSetup.goBack",
  "awsSetup.approve",
  "awsSetup.delete",
  "awsSetup.retry",
  "awsSetup.close",
  "awsSetup.getGateway",
  "awsSetup.getTemplate",
  "awsSignIn.begin",
  "awsSignIn.renew",
  "awsSignIn.get",
  "awsSignIn.answer",
  "awsSignIn.cancel",
  "boxes.list",
  "boxes.create",
  "boxes.ensure",
  "boxes.wake",
  "boxes.sleep",
  "boxes.rename",
  "boxes.delete",
  "boxes.remove",
  "sessions.getWebhookCursor",
  "sessions.resetWebhookCursor",
  "sessions.resetSandbox",
  "voice.getStatus",
  "voice.setKey",
  "voice.deleteKey",
  "voice.startCall",
  "voice.callTool",
  "voice.renewCall",
  "voice.endCall",
  "terminals.open",
  "terminals.list",
  "terminals.attach",
  "terminals.focus",
  "terminals.fit",
  "terminals.detach",
  "terminals.write",
  "terminals.getHistory",
  "terminals.getText",
  "terminals.close",
  "terminals.rename",
  "terminals.getResumeSettings",
  "terminals.setResumeSettings",
  "terminals.deleteSaved",
  "issues.create",
  "issues.list",
  "issues.get",
  "issues.openSlot",
  "issues.callSlot",
  "issues.closeSlot",
  "issues.getText",
  "issues.update",
  "issues.setStatus",
  "issues.setLead",
  "issues.setHelper",
  "issues.addComment",
  "issues.setExternalLink",
  "changes.list",
  "changes.readFile",
  "changes.getGuide",
  "changes.setGuide",
  "issues.getSource",
  "issues.setSource",
  "issues.syncSource",
  "issues.getGithub",
  "issues.follow",
  "issues.listChildren",
  "shares.set",
  "shares.revoke",
  "shares.list",
  "shares.listReceived",
  "shares.listSessions",
  "shares.getCandidates",
  "organization.listKeys",
  "organization.attestGateway",
  "organization.attestGuest",
  "shareOffers.create",
  "shareOffers.revoke",
  "shareOffers.list",
  "organization.link",
  "organization.proveGateway",
  "organization.unlink",
  "enterprise.get",
  "enterprise.leave",
  "enterprise.getInvite",
  "enterprise.join",
  "enterprise.renewLink",
  "enterprise.listInvites",
  "enterprise.listAdmins",
  "enterprise.prepareChange",
  "enterprise.createInvite",
  "enterprise.revokeInvite",
  "enterprise.removeOrganization",
  "enterprise.setPolicy",
  "enterprise.setIdentity",
  "enterprise.setAdmins",
  "enterprise.renamePerson",
  "enterprise.suspendPerson",
  "enterprise.removePerson",
  "enterprise.restorePerson",
  "enterprise.listPeople",
  "organization.getPolicy",
  "organization.setPolicy",
  "enterprise.searchPeople",
  "enterprise.listTeams",
  "organization.getLink",
  "guests.refresh",
  "guests.getKey",
  "guests.dial",
  "guests.hangUp",
  "visitors.attest",
  "visitors.listOffers",
  "budgets.list",
  "budgets.set",
  "budgets.delete",
  "usage.listModelRequests",
  "usage.getSummary",
  "modelKeys.list",
  "modelKeys.set",
  "modelKeys.delete",
  "agentProfiles.list",
  "agentProfiles.save",
  "agentProfiles.delete",
  "agentProfiles.addConnector",
  "agentProfiles.removeConnector",
  "connectors.list",
  "connectors.create",
  "connectors.delete",
  "sessions.setProfile",
  "connectors.authorize",
  "connectors.revoke",
  "githubApp.get",
  "githubApp.register",
  "cloud.getStatus",
  "cloud.signIn",
  "cloud.cancelSignIn",
  "cloud.disconnect",
  "webhooks.list",
  "webhooks.create",
  "webhooks.setSigningSecret",
  "webhooks.revoke",
  "webhooks.listDeadLetters",
  "webhooks.removeDeadLetter",
  "artifacts.createBlank",
  "artifacts.rename",
  "artifacts.move",
  "artifacts.delete",
  "artifacts.listSessions",
  "artifacts.linkSession",
  "artifacts.unlinkSession",
  "artifacts.follow",
  "folders.list",
  "folders.create",
  "folders.rename",
  "folders.move",
  "folders.delete",
  "docs.join",
  "docs.keep",
  "docs.getPersonKey",
  "docs.getPart",
  "docs.change",
  "docs.setPresence",
  "docs.saveVersion",
  "docs.leave",
  "pages.list",
  "pages.findByArtifact",
  "pages.get",
  "pages.listReleases",
  "pages.listSaves",
  "pages.listVisits",
  "pages.publish",
  "pages.restoreRelease",
  "pages.restoreSave",
  "pages.setAccess",
  "pages.replaceLink",
  "pages.setOptions",
  "pages.setLive",
  "pages.setServerUnlock",
  "pages.unpublish",
  "pages.delete",
  "pages.invite",
  "pages.setRole",
  "pages.removePerson",
  "pages.publishDraft",
  "pages.closeDraft",
  "pages.listPeople",
  "pages.copy",
  "pages.createArtifact",
  "pages.getStanding",
  "copies.getStatus",
  "copies.set",
  "copies.setArtifact",
  "copies.listComputers",
  "copies.list",
  "copies.find",
  "copies.read",
  "accountKey.getStatus",
  "accountKey.create",
  "accountKey.requestApproval",
  "accountKey.confirmRequest",
  "accountKey.cancelRequest",
  "accountKey.listApprovals",
  "accountKey.approve",
  "accountKey.deny",
  "accountKey.recover",
  "accountKey.listDevices",
  "accountKey.removeDevice",
  "accountKey.signOutDevice",
  "accountKey.replaceCode",
  "accountKey.acceptReplaced",
  "accountKey.setServerAccess",
  "accountKey.listUnlocks",
  "cloud.getUsage",
  "computeAccounts.list",
  "computeAccounts.connect",
  "computeAccounts.disconnect",
  "computePrices.list",
  "computeOffers.list",
  "computeGroups.list",
  "computeGroups.get",
  "computeGroups.start",
  "computeGroups.stop",
  "computeGroups.listAddresses",
  "computeGroups.runScript",
  "computeJobs.start",
  "computeJobs.get",
  "computeJobs.stop",
  "simulators.list",
  "simulators.getScreen",
  "simulators.getPicture",
  "simulators.watch",
  "simulators.start",
  "simulators.stop",
  "simulators.tap",
  "simulators.drag",
  "simulators.type",
  "simulators.press",
  "simulators.install",
  "simulators.cancelInstall",
  "workflows.list",
  "workflows.followList",
  "workflows.get",
  "workflows.save",
  "workflows.delete",
  "workflows.runScript",
  "workflowRuns.list",
  "workflowRuns.followList",
  "workflowRuns.get",
  "workflowRuns.followView",
  "workflowRuns.getStep",
  "workflowRuns.start",
  "workflowRuns.answer",
  "workflowRuns.stop",
  "workflowRuns.retry",
] as const
/** The grant each product method asks Cedar for, generated from protocol/product/manifest.json. null means another owner admits the method: the handshake or connection.get. What a person works with has a permission for each thing, such as sessions.change or issues.read; reading what is stored of a chat asks for sessions.history; administration has its own permission for each thing too, such as plugins.manage or machines.manage. */
export const productMethodGrants = {
  "connection.authenticate": null,
  "connection.get": null,
  "connection.refresh": null,
  "gateway.getHealth": "machines.read",
  "gateway.getReach": "machines.read",
  "issueProviders.closeIssue": "issues.change",
  "issueProviders.check": "issues.manage",
  "gateway.getActivity": "machines.manage",
  "gateway.drain": "machines.manage",
  "gateway.reopen": "machines.manage",
  "credentials.issue": "organization.manage",
  "credentials.issueForWindow": "organization.manage",
  "credentials.list": "organization.manage",
  "credentials.revoke": "organization.manage",
  "groups.list": "organization.manage",
  "groups.listMembers": "organization.manage",
  "groups.create": "organization.manage",
  "people.rename": "organization.manage",
  "organization.getMembershipSource": "organization.manage",
  "invites.create": "organization.manage",
  "invites.list": "organization.manage",
  "invites.revoke": "organization.manage",
  "people.remove": "organization.manage",
  "people.restore": "organization.manage",
  "people.setRole": "organization.manage",
  "groups.rename": "organization.manage",
  "groups.move": "organization.manage",
  "groups.delete": "organization.manage",
  "groups.addMember": "organization.manage",
  "groups.removeMember": "organization.manage",
  "credentials.createLoginCode": "organization.manage",
  "sessions.create": "sessions.change",
  "sessions.get": "sessions.read",
  "sessions.getRecordsHead": "sessions.history",
  "sessions.listRecords": "sessions.history",
  "sessions.list": "sessions.read",
  "sessions.listAll": "sessions.read",
  "sessions.send": "sessions.change",
  "sessions.steer": "sessions.change",
  "turns.remove": "sessions.change",
  "turns.stop": "sessions.change",
  "sessions.getReceipt": "sessions.read",
  "sessions.addNote": "sessions.change",
  "sessions.getNote": "sessions.read",
  "reviews.answer": "sessions.change",
  "reviews.read": "sessions.read",
  "questions.read": "sessions.read",
  "questions.answer": "sessions.change",
  "reviews.cancel": "sessions.change",
  "sessions.close": "sessions.change",
  "sessions.archive": "sessions.change",
  "sessions.unarchive": "sessions.change",
  "sessions.setCompanion": "sessions.change",
  "sessions.removeCompanion": "sessions.change",
  "sessions.rename": "sessions.change",
  "sessions.listDecisions": "sessions.read",
  "decisions.setAutoPick": "sessions.change",
  "decisions.explain": "sessions.change",
  "decisions.listSettled": "sessions.read",
  "decisions.getOverview": "sessions.read",
  "decisions.getHelper": "sessions.read",
  "decisions.setHelper": "sessions.change",
  "decisions.getHelperQueue": "sessions.read",
  "decisions.showAnyway": "sessions.change",
  "decisions.deleteHelperNote": "sessions.change",
  "projects.listRules": "projects.read",
  "projects.changeRule": "projects.change",
  "sessions.delete": "sessions.change",
  "sessions.reorderTurns": "sessions.change",
  "artifacts.read": "artifacts.read",
  "artifacts.get": "artifacts.read",
  "artifacts.listVersions": "artifacts.read",
  "artifacts.list": "artifacts.read",
  "artifacts.markOpened": "artifacts.read",
  "artifacts.addVersion": "artifacts.change",
  "artifacts.create": "artifacts.change",
  "window.openTab": "window.change",
  "records.list": "records.read",
  "records.follow": "records.read",
  "records.get": "records.read",
  "records.set": "records.change",
  "records.delete": "records.change",
  "window.show": "window.change",
  "artifacts.listComments": "artifacts.read",
  "artifacts.listReplies": "artifacts.read",
  "artifacts.addComment": "artifacts.change",
  "artifacts.addReply": "artifacts.change",
  "artifacts.resolveComment": "artifacts.change",
  "attachments.beginUpload": "artifacts.change",
  "attachments.writeUpload": "artifacts.change",
  "agentAccounts.list": "agents.read",
  "agentAccounts.add": "agents.change",
  "agentAccounts.rename": "agents.change",
  "agentAccounts.setDefault": "agents.change",
  "agentAccounts.setKey": "agents.change",
  "agentAccounts.delete": "agents.change",
  "agentAccounts.getSignInCommand": "agents.change",
  "awayKeys.list": "machines.manage",
  "awayKeys.set": "machines.manage",
  "awayKeys.delete": "machines.manage",
  "awayKeys.lend": "machines.manage",
  "sessionCopies.get": "machines.manage",
  "sessionCopies.add": "machines.manage",
  "sessionCopies.open": "machines.manage",
  "sessionCopies.close": "machines.manage",
  "sessionCopies.pack": "machines.manage",
  "sessionCopies.delete": "machines.manage",
  "folderCalls.take": "machines.manage",
  "folderCalls.answer": "machines.manage",
  "sessionPlaces.list": "machines.manage",
  "sessionPlaces.move": "machines.manage",
  "handovers.list": "machines.manage",
  "handovers.listAsks": "machines.manage",
  "handovers.start": "machines.manage",
  "handovers.accept": "machines.manage",
  "handovers.decline": "machines.manage",
  "handovers.end": "machines.manage",
  "agents.list": "agents.read",
  "agents.listDetails": "agents.read",
  "agents.applyLaunchSources": "agents.manage",
  "agents.setLaunchSource": "agents.manage",
  "agents.setNativeHooks": "agents.manage",
  "agents.follow": "agents.read",
  "follows.stop": null,
  "agents.listRuntimes": "agents.read",
  "agents.checkRuntimes": "agents.manage",
  "agents.setExecutablePath": "agents.manage",
  "agents.setEnabled": "agents.manage",
  "sessions.setApprovalMode": "sessions.change",
  "gateway.setAutoContinue": "machines.manage",
  "sessions.getCatalogHead": "sessions.history",
  "sessions.listCatalog": "sessions.history",
  "sessions.getCatalogEntry": "sessions.history",
  "mcpApps.callTool": "plugins.change",
  "mcpApps.getResource": "plugins.change",
  "mcpApps.release": "plugins.change",
  "mcpApps.sendMessage": "plugins.change",
  "mcpApps.setModelContext": "plugins.change",
  "mcpServers.list": "plugins.manage",
  "mcpServers.save": "plugins.manage",
  "mcpServers.delete": "plugins.manage",
  "mcpServers.check": "plugins.manage",
  "mcpServers.authorize": "plugins.manage",
  "mcpServers.revoke": "plugins.manage",
  "plugins.listTrusted": "plugins.manage",
  "plugins.revokeTrust": "plugins.manage",
  "plugins.createStarter": "plugins.manage",
  "plugins.review": "plugins.manage",
  "plugins.install": "plugins.manage",
  "plugins.update": "plugins.manage",
  "plugins.list": "plugins.manage",
  "plugins.getPackage": "plugins.manage",
  "plugins.listCatalog": "plugins.manage",
  "plugins.getCatalogPackage": "plugins.manage",
  "plugins.uninstall": "plugins.manage",
  "plugins.setVersionApproved": "plugins.manage",
  "plugins.setSourceBlocked": "plugins.manage",
  "plugins.setPinned": "plugins.manage",
  "plugins.getPermissions": "plugins.manage",
  "plugins.setPermission": "plugins.manage",
  "plugins.issueCredential": "plugins.manage",
  "plugins.revokeCredentials": "plugins.manage",
  "plugins.stopSessions": "plugins.manage",
  "plugins.beginTransfer": "plugins.manage",
  "plugins.writeTransfer": "plugins.manage",
  "plugins.readTransfer": "plugins.read",
  "phones.getEndpoint": "machines.read",
  "phones.authorize": "machines.manage",
  "phones.getAuthorization": "machines.manage",
  "pairings.create": "machines.manage",
  "pairings.list": "machines.manage",
  "pairings.get": "machines.manage",
  "pairings.approve": "machines.manage",
  "pairings.deny": "machines.manage",
  "pairings.cancel": "machines.manage",
  "pairings.setLinking": "machines.manage",
  "pairings.setTunnel": "machines.manage",
  "pairings.getTunnel": "machines.manage",
  "github.setLiveEvents": "issues.manage",
  "github.getStatus": "issues.manage",
  "github.connect": "issues.manage",
  "machines.getOverview": "machines.read",
  "github.cancelConnect": "issues.manage",
  "github.disconnect": "issues.manage",
  "github.listRepositories": "issues.manage",
  "github.getFeed": "issues.manage",
  "github.listIssues": "issues.manage",
  "github.getDescription": "issues.manage",
  "github.listComments": "issues.manage",
  "github.addComment": "issues.manage",
  "github.addReaction": "issues.manage",
  "github.removeReaction": "issues.manage",
  "peerGateways.add": "machines.manage",
  "peerGateways.list": "machines.manage",
  "peerGateways.remove": "machines.manage",
  "peerGateways.setRelay": "machines.manage",
  "peerGateways.setCopied": "machines.manage",
  "remoteGateways.list": "machines.read",
  "remoteGateways.add": "machines.manage",
  "remoteGateways.remove": "machines.manage",
  "remoteGateways.getCredential": "machines.manage",
  "grants.follow": "sharing.read",
  "sessions.followView": "sessions.read",
  "turns.followView": "sessions.read",
  "sessions.followList": "sessions.read",
  "grants.set": "sharing.manage",
  "grants.revoke": "sharing.manage",
  "grants.list": "sharing.manage",
  "linkedFolders.add": "sharing.manage",
  "linkedFolders.remove": "sharing.manage",
  "linkedFolders.list": "sharing.manage",
  "folderAsks.answer": "sharing.manage",
  "folderGrants.set": "sharing.manage",
  "folderGrants.revoke": "sharing.manage",
  "folderGrants.list": "sharing.manage",
  "permissionRules.list": "sessions.read",
  "permissionRules.revoke": "sessions.change",
  "window.publish": "window.change",
  "window.answer": "window.change",
  "window.get": "window.read",
  "window.arrange": "window.change",
  "window.closePane": "window.change",
  "projects.create": "projects.change",
  "owners.set": "organization.change",
  "owners.list": "organization.read",
  "owners.listPeople": "organization.read",
  "projects.list": "projects.read",
  "projects.setCoordinator": "projects.change",
  "projects.setDefaults": "projects.change",
  "projects.setHome": "projects.change",
  "projects.packFolder": "projects.change",
  "projects.readFolderPack": "projects.read",
  "projects.getIcon": "projects.read",
  "projects.writeFolderPack": "projects.change",
  "replyStyles.get": "projects.read",
  "replyStyles.set": "projects.change",
  "stepAgents.get": "projects.read",
  "stepAgents.set": "projects.change",
  "sessions.follow": "sessions.read",
  "sessions.getEarlier": "sessions.read",
  "sessions.getIdentity": "sessions.history",
  "sessions.getTranscript": "sessions.history",
  "sessions.searchTranscript": "sessions.history",
  "attachments.read": "sessions.history",
  "sessions.getActiveTurn": "sessions.read",
  "sessions.setModel": "sessions.change",
  "sessions.setAgent": "sessions.change",
  "sessions.startFresh": "sessions.change",
  "sessions.fork": "sessions.change",
  "secrets.list": "account.manage",
  "secrets.set": "account.manage",
  "secrets.lend": "account.manage",
  "secrets.delete": "account.manage",
  "vault.getStatus": "account.manage",
  "vault.create": "account.manage",
  "vault.unlock": "account.manage",
  "vault.setPassphrase": "account.manage",
  "vault.createRecoveryCode": "account.manage",
  "vault.confirmRecoveryCode": "account.manage",
  "vault.unlockWithRecoveryCode": "account.manage",
  "vault.lock": "account.manage",
  "boat.getStatus": "machines.manage",
  "boat.connect": "machines.manage",
  "boat.signIn": "machines.manage",
  "boat.cancelSignIn": "machines.manage",
  "boat.disconnect": "machines.manage",
  "agent37.getStatus": "machines.manage",
  "agent37.connect": "machines.manage",
  "agent37.disconnect": "machines.manage",
  "boxes.getProvider": "machines.manage",
  "boxes.setProvider": "machines.manage",
  "previews.open": "window.manage",
  "machineFolders.listPlaces": "machines.manage",
  "machineFolders.list": "machines.manage",
  "machineFolders.search": "machines.manage",
  "machineFolders.create": "machines.manage",
  "awsSetup.listProfiles": "machines.manage",
  "awsSetup.begin": "machines.manage",
  "awsSetup.get": "machines.manage",
  "awsSetup.plan": "machines.manage",
  "awsSetup.goBack": "machines.manage",
  "awsSetup.approve": "machines.manage",
  "awsSetup.delete": "machines.manage",
  "awsSetup.retry": "machines.manage",
  "awsSetup.close": "machines.manage",
  "awsSetup.getGateway": "machines.manage",
  "awsSetup.getTemplate": "machines.manage",
  "awsSignIn.begin": "machines.manage",
  "awsSignIn.renew": "machines.manage",
  "awsSignIn.get": "machines.manage",
  "awsSignIn.answer": "machines.manage",
  "awsSignIn.cancel": "machines.manage",
  "boxes.list": "machines.manage",
  "boxes.create": "machines.manage",
  "boxes.ensure": "machines.manage",
  "boxes.wake": "machines.manage",
  "boxes.sleep": "machines.manage",
  "boxes.rename": "machines.manage",
  "boxes.delete": "machines.manage",
  "boxes.remove": "machines.manage",
  "sessions.getWebhookCursor": "sessions.manage",
  "sessions.resetWebhookCursor": "sessions.manage",
  "sessions.resetSandbox": "sessions.change",
  "voice.getStatus": "voice.manage",
  "voice.setKey": "voice.manage",
  "voice.deleteKey": "voice.manage",
  "voice.startCall": "voice.change",
  "voice.callTool": "voice.read",
  "voice.renewCall": "voice.change",
  "voice.endCall": "voice.change",
  "terminals.open": "terminals.manage",
  "terminals.list": "terminals.manage",
  "terminals.attach": "terminals.manage",
  "terminals.focus": "terminals.manage",
  "terminals.fit": "terminals.manage",
  "terminals.detach": "terminals.manage",
  "terminals.write": "terminals.manage",
  "terminals.getHistory": "terminals.manage",
  "terminals.getText": "terminals.manage",
  "terminals.close": "terminals.manage",
  "terminals.rename": "terminals.manage",
  "terminals.getResumeSettings": "terminals.manage",
  "terminals.setResumeSettings": "terminals.manage",
  "terminals.deleteSaved": "terminals.manage",
  "issues.create": "issues.change",
  "issues.list": "issues.read",
  "issues.get": "issues.read",
  "issues.openSlot": "issues.change",
  "issues.callSlot": "issues.change",
  "issues.closeSlot": "issues.change",
  "issues.getText": "issues.read",
  "issues.update": "issues.change",
  "issues.setStatus": "issues.change",
  "issues.setLead": "issues.change",
  "issues.setHelper": "issues.change",
  "issues.addComment": "issues.change",
  "issues.setExternalLink": "issues.change",
  "changes.list": "projects.read",
  "changes.readFile": "projects.read",
  "changes.getGuide": "projects.read",
  "changes.setGuide": "projects.change",
  "issues.getSource": "issues.read",
  "issues.setSource": "issues.change",
  "issues.syncSource": "issues.change",
  "issues.getGithub": "issues.read",
  "issues.follow": "issues.read",
  "issues.listChildren": "issues.read",
  "shares.set": "sharing.change",
  "shares.revoke": "sharing.change",
  "shares.list": "sharing.read",
  "shares.listReceived": "sharing.read",
  "shares.listSessions": "sharing.read",
  "shares.getCandidates": "sharing.read",
  "organization.listKeys": "organization.read",
  "organization.attestGateway": "organization.change",
  "organization.attestGuest": "organization.change",
  "shareOffers.create": "sharing.change",
  "shareOffers.revoke": "sharing.change",
  "shareOffers.list": "sharing.read",
  "organization.link": "organization.manage",
  "organization.proveGateway": "organization.manage",
  "organization.unlink": "organization.manage",
  "enterprise.get": "organization.read",
  "enterprise.leave": "organization.manage",
  "enterprise.getInvite": "organization.manage",
  "enterprise.join": "organization.manage",
  "enterprise.renewLink": "organization.manage",
  "enterprise.listInvites": "organization.read",
  "enterprise.listAdmins": "organization.read",
  "enterprise.prepareChange": "organization.read",
  "enterprise.createInvite": "organization.change",
  "enterprise.revokeInvite": "organization.change",
  "enterprise.removeOrganization": "organization.change",
  "enterprise.setPolicy": "organization.change",
  "enterprise.setIdentity": "organization.change",
  "enterprise.setAdmins": "organization.change",
  "enterprise.renamePerson": "organization.change",
  "enterprise.suspendPerson": "organization.change",
  "enterprise.removePerson": "organization.change",
  "enterprise.restorePerson": "organization.change",
  "enterprise.listPeople": "organization.read",
  "organization.getPolicy": "organization.read",
  "organization.setPolicy": "organization.manage",
  "enterprise.searchPeople": "organization.read",
  "enterprise.listTeams": "organization.read",
  "organization.getLink": "organization.read",
  "guests.refresh": "sharing.change",
  "guests.getKey": "sharing.manage",
  "guests.dial": "sharing.manage",
  "guests.hangUp": "sharing.manage",
  "visitors.attest": "organization.visit",
  "visitors.listOffers": "organization.visit",
  "budgets.list": "usage.manage",
  "budgets.set": "usage.manage",
  "budgets.delete": "usage.manage",
  "usage.listModelRequests": "usage.manage",
  "usage.getSummary": "usage.manage",
  "modelKeys.list": "account.manage",
  "modelKeys.set": "account.manage",
  "modelKeys.delete": "account.manage",
  "agentProfiles.list": "organization.read",
  "agentProfiles.save": "organization.change",
  "agentProfiles.delete": "organization.change",
  "agentProfiles.addConnector": "organization.change",
  "agentProfiles.removeConnector": "organization.change",
  "connectors.list": "organization.read",
  "connectors.create": "organization.change",
  "connectors.delete": "organization.change",
  "sessions.setProfile": "sessions.change",
  "connectors.authorize": "organization.change",
  "connectors.revoke": "organization.change",
  "githubApp.get": "organization.read",
  "githubApp.register": "organization.change",
  "cloud.getStatus": "cloud.manage",
  "cloud.signIn": "cloud.manage",
  "cloud.cancelSignIn": "cloud.manage",
  "cloud.disconnect": "cloud.manage",
  "webhooks.list": "cloud.manage",
  "webhooks.create": "cloud.manage",
  "webhooks.setSigningSecret": "cloud.manage",
  "webhooks.revoke": "cloud.manage",
  "webhooks.listDeadLetters": "cloud.manage",
  "webhooks.removeDeadLetter": "cloud.manage",
  "artifacts.createBlank": "artifacts.change",
  "artifacts.rename": "artifacts.change",
  "artifacts.move": "artifacts.change",
  "artifacts.delete": "artifacts.change",
  "artifacts.listSessions": "artifacts.read",
  "artifacts.linkSession": "artifacts.change",
  "artifacts.unlinkSession": "artifacts.change",
  "artifacts.follow": "artifacts.read",
  "folders.list": "artifacts.read",
  "folders.create": "artifacts.change",
  "folders.rename": "artifacts.change",
  "folders.move": "artifacts.change",
  "folders.delete": "artifacts.change",
  "docs.join": "docs.read",
  "docs.keep": "docs.read",
  "docs.getPersonKey": "docs.read",
  "docs.getPart": "docs.read",
  "docs.change": "docs.change",
  "docs.setPresence": "docs.read",
  "docs.saveVersion": "docs.change",
  "docs.leave": "docs.read",
  "pages.list": "pages.read",
  "pages.findByArtifact": "pages.read",
  "pages.get": "pages.read",
  "pages.listReleases": "pages.read",
  "pages.listSaves": "pages.read",
  "pages.listVisits": "pages.read",
  "pages.publish": "pages.publish",
  "pages.restoreRelease": "pages.publish",
  "pages.restoreSave": "pages.publish",
  "pages.setAccess": "pages.share",
  "pages.replaceLink": "pages.share",
  "pages.setOptions": "pages.share",
  "pages.setLive": "pages.share",
  "pages.setServerUnlock": "pages.share",
  "pages.unpublish": "pages.publish",
  "pages.delete": "pages.publish",
  "pages.invite": "pages.share",
  "pages.setRole": "pages.share",
  "pages.removePerson": "pages.share",
  "pages.publishDraft": "pages.publish",
  "pages.closeDraft": "pages.publish",
  "pages.listPeople": "pages.read",
  "pages.copy": "pages.publish",
  "pages.createArtifact": "pages.publish",
  "pages.getStanding": "pages.read",
  "copies.getStatus": "copies.read",
  "copies.set": "copies.change",
  "copies.setArtifact": "copies.change",
  "copies.listComputers": "copies.read",
  "copies.list": "copies.read",
  "copies.find": "copies.read",
  "copies.read": "copies.read",
  "accountKey.getStatus": "accountKey.read",
  "accountKey.create": "accountKey.change",
  "accountKey.requestApproval": "accountKey.change",
  "accountKey.confirmRequest": "accountKey.change",
  "accountKey.cancelRequest": "accountKey.change",
  "accountKey.listApprovals": "accountKey.read",
  "accountKey.approve": "accountKey.change",
  "accountKey.deny": "accountKey.change",
  "accountKey.recover": "accountKey.change",
  "accountKey.listDevices": "accountKey.read",
  "accountKey.removeDevice": "accountKey.change",
  "accountKey.signOutDevice": "accountKey.change",
  "accountKey.replaceCode": "accountKey.change",
  "accountKey.acceptReplaced": "accountKey.change",
  "accountKey.setServerAccess": "accountKey.change",
  "accountKey.listUnlocks": "accountKey.read",
  "cloud.getUsage": "cloud.manage",
  "computeAccounts.list": "compute.manage",
  "computeAccounts.connect": "compute.manage",
  "computeAccounts.disconnect": "compute.manage",
  "computePrices.list": "compute.manage",
  "computeOffers.list": "compute.manage",
  "computeGroups.list": "compute.manage",
  "computeGroups.get": "compute.manage",
  "computeGroups.start": "compute.manage",
  "computeGroups.stop": "compute.manage",
  "computeGroups.listAddresses": "compute.manage",
  "computeGroups.runScript": "compute.manage",
  "computeJobs.start": "compute.manage",
  "computeJobs.get": "compute.manage",
  "computeJobs.stop": "compute.manage",
  "simulators.list": "simulators.manage",
  "simulators.getScreen": "simulators.manage",
  "simulators.getPicture": "simulators.manage",
  "simulators.watch": "simulators.manage",
  "simulators.start": "simulators.manage",
  "simulators.stop": "simulators.manage",
  "simulators.tap": "simulators.manage",
  "simulators.drag": "simulators.manage",
  "simulators.type": "simulators.manage",
  "simulators.press": "simulators.manage",
  "simulators.install": "simulators.manage",
  "simulators.cancelInstall": "simulators.manage",
  "workflows.list": "workflows.read",
  "workflows.followList": "workflows.read",
  "workflows.get": "workflows.read",
  "workflows.save": "workflows.change",
  "workflows.delete": "workflows.change",
  "workflows.runScript": "workflows.change",
  "workflowRuns.list": "workflows.read",
  "workflowRuns.followList": "workflows.read",
  "workflowRuns.get": "workflows.read",
  "workflowRuns.followView": "workflows.read",
  "workflowRuns.getStep": "workflows.read",
  "workflowRuns.start": "workflows.change",
  "workflowRuns.answer": "workflows.change",
  "workflowRuns.stop": "workflows.change",
  "workflowRuns.retry": "workflows.change",
} as const
