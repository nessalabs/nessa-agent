import {
  bounds,
  definitionLimits,
  maxLibraryPage,
  maxLibraryQueryCharacters,
  ProductMethod,
  simulatorLimits,
} from "../generated/product.js"
import { earlyShapes } from "../generated/early-shapes.js"
import { longestWait, ordinaryWaitMs } from "../domain/method-waits.js"
import { mismatch } from "../protocol/product-shape.js"

export const docPieceBytes = 32 * 1024
export const terminalInputLimit = 32 * 1024

export const credentialBounds = {
  principalIdBytes: bounds.maxPrincipalIdBytes,
} as const

export const issueBounds = {
  titleBytes: bounds.maxIssueTitleBytes,
  textBytes: bounds.maxIssueTextBytes,
} as const

export const browserPageBounds = {
  pages: bounds.maxBrowserPages,
  idCharacters: bounds.maxBrowserPageIdCharacters,
  titleCharacters: bounds.maxBrowserPageTitleCharacters,
  addressCharacters: bounds.maxBrowserPageAddressCharacters,
  isProject(id: string): boolean {
    return mismatch(id, earlyShapes["Project.projectId"], "projectId") === undefined
  },
} as const

export const bookmarkBounds = {
  stepsAtOnce: bounds.maxBookmarkSteps,
  foldersDeep: bounds.maxBookmarkFoldersDeep,
  nameCharacters: bounds.maxBookmarkNameCharacters,
  addressCharacters: bounds.maxBookmarkAddressCharacters,
} as const

export const artifactBounds = {
  nameBytes: bounds.maxArtifactNameBytes,
  quoteBytes: bounds.maxArtifactQuoteBytes,
  anchorContextCharacters: bounds.maxArtifactAnchorContextCharacters,
  versions: bounds.maxArtifactVersions,
  commentTextBytes: bounds.maxArtifactCommentTextBytes,
  commentTextPattern: bounds.artifactCommentTextPattern,
  libraryPage: maxLibraryPage,
  libraryQueryCharacters: maxLibraryQueryCharacters,
} as const

export const simulatorBounds = simulatorLimits

export const definitionBounds = definitionLimits

export const mcpAppDeadlines = Object.freeze({
  callToolMs: longestWait(ProductMethod.McpAppsCallTool, {}) ?? ordinaryWaitMs,
  readResourceMs: longestWait(ProductMethod.McpAppsGetResource, {}) ?? ordinaryWaitMs,
  fetchResourceMs: bounds.mcpResourceTicketMs,
})

export const copiesBounds = {
  foundAtOnce: earlyShapes["CopiesFindParams.artifactIds"].maxItems,
} as const

export const pageBounds = {
  nameCharacters: earlyShapes["PageFirst.name"].maxLength,
} as const

export const viewBounds = {
  messageCharacters: earlyShapes.SessionViewPress.properties.words.maxLength,
} as const

export const localPageBounds = {
  messageBytes: bounds.maxRequestFrameBytes,
  pathCharacters: earlyShapes["LocalPagesRequestParams.path"].maxLength,
  headers: earlyShapes["LocalPagesRequestParams.headers"].maxItems,
  headerNameCharacters: earlyShapes["LocalPageHeader.name"].maxLength,
  headerValueCharacters: earlyShapes["LocalPageHeader.value"].maxLength,
  bodyBytes:
    Math.floor(earlyShapes["LocalPagesRequestParams.body"].maxLength / 4) * 3 - 1,
} as const

type PersonInviteFault = "email" | "displayName"
const inviteFields = [
  ["email", earlyShapes["InvitesCreateParams.email"]],
  ["displayName", earlyShapes["InvitesCreateParams.displayName"]],
] as const

export function personInviteFault(invite: {
  readonly email: string
  readonly displayName?: string
}): PersonInviteFault | undefined {
  const faulty = inviteFields.find(
    ([field, shape]) =>
      invite[field] !== undefined && mismatch(invite[field], shape, field) !== undefined,
  )
  return faulty?.[0]
}

export function conversationTitle(text: string): string | null {
  const line = text.replace(/[\s\p{Cc}]+/gu, " ").trim()
  const cut = Array.from(line).slice(0, bounds.maxConversationRenameCharacters)
  return cut.join("").trimEnd() || null
}
