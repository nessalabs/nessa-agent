/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
import type {
  ApprovalMode,
  FollowId,
  FollowPlace,
  ProductGrant,
  SessionSummary,
  WorkOwner,
} from "../shared/types.js"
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
/** Result of enterprise.getWaitingInvite: the invite this gateway was set up with, for the enterprise that runs beside it. */
export interface EnterpriseGetWaitingInviteResult {
  /** The invite token string, or null when none waits: none was set up, it expired, or the organization is in an enterprise. */
  token: string | null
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
  /** The organization, by its id and name. */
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
/** Attached to grants.set refused capabilities_refused. */
export interface SessionCapabilitiesRefusedDetails {
  /** The ids of the policies that refused; empty when no permit matched. */
  policies: string[]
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
  /** The organization that shares. */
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
