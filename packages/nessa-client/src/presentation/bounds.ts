import {
  bounds,
  maxLibraryPage,
  maxLibraryQueryCharacters,
  ProductMethod,
  simulatorLimits,
} from "../generated/product.js"
import { longestWait, ordinaryWaitMs } from "../domain/method-waits.js"
import { productShape, mismatch } from "../protocol/product-shape.js"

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
    const shape = productShape("Project")?.properties?.projectId
    return shape !== undefined && mismatch(id, shape, "projectId") === undefined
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

export const mcpAppDeadlines = Object.freeze({
  callToolMs: longestWait(ProductMethod.McpAppsCallTool, {}) ?? ordinaryWaitMs,
  readResourceMs: longestWait(ProductMethod.McpAppsGetResource, {}) ?? ordinaryWaitMs,
  fetchResourceMs: bounds.mcpResourceTicketMs,
})

function published(limit: number | undefined, what: string): number {
  if (limit === undefined) throw new Error(`The schema gives ${what} no limit`)
  return limit
}

export const copiesBounds = {
  get foundAtOnce() {
    return published(
      productShape("CopiesFindParams")?.properties?.artifactIds?.maxItems,
      "copies.find",
    )
  },
}

export const pageBounds = {
  get nameCharacters() {
    return published(
      productShape("PageFirst")?.properties?.name?.maxLength,
      "a page's name",
    )
  },
}

export const viewBounds = {
  get messageCharacters() {
    return published(
      productShape("SessionViewPress")?.properties?.words?.maxLength,
      "a message in a card",
    )
  },
}

const localPage = () => productShape("LocalPagesRequestParams")?.properties ?? {}
const localPageHeader = () => productShape("LocalPageHeader")?.properties ?? {}

export const localPageBounds = {
  get methods(): readonly string[] {
    const { enum: methods } = productShape("LocalPageMethod") ?? {}
    return (methods ?? []).filter((method) => typeof method === "string")
  },
  get pathCharacters() {
    return published(localPage().path?.maxLength, "a page's path")
  },
  get headers() {
    return published(localPage().headers?.maxItems, "a page's headers")
  },
  get headerNameCharacters() {
    return published(localPageHeader().name?.maxLength, "a header's name")
  },
  get headerValueCharacters() {
    return published(localPageHeader().value?.maxLength, "a header's value")
  },
  get bodyBytes() {
    const letters = published(localPage().body?.maxLength, "a page's body")
    return Math.floor(letters / 4) * 3 - 1
  },
}

type PersonInviteFault = "email" | "displayName"
const inviteFields: readonly PersonInviteFault[] = ["email", "displayName"]

export function personInviteFault(invite: {
  readonly email: string
  readonly displayName?: string
}): PersonInviteFault | undefined {
  const fields = productShape("InvitesCreateParams")?.properties ?? {}
  return inviteFields.find((field) => {
    const value = invite[field]
    const shape = fields[field]
    return (
      value !== undefined &&
      shape !== undefined &&
      mismatch(value, shape, field) !== undefined
    )
  })
}

export function conversationTitle(text: string): string | null {
  const line = text.replace(/[\s\p{Cc}]+/gu, " ").trim()
  const cut = Array.from(line).slice(0, bounds.maxConversationRenameCharacters)
  return cut.join("").trimEnd() || null
}
