import type {
  AppsPackageResult,
  AppsSetMountedParams,
  AppsSetMountedResult,
  AppsTransferWriteParams,
  AppsTransferWriteResult,
  AppsUpdateParams,
  AppsUpdateResult,
  ChangesReadResult,
  InstalledApp,
  IssueSlotResult,
} from "../../generated/product.js"

export function changesPage({ next, offset }: ChangesReadResult): void {
  if (next !== undefined && offset !== undefined && next <= offset)
    throw new TypeError("Invalid changes.read answer")
}

export function installedApp(app: InstalledApp): void {
  if ((app.conversations === undefined) !== (app.running === undefined))
    throw new Error("Invalid installed app")
}

export function mountedApp(
  { app }: AppsSetMountedResult,
  sent: Pick<AppsSetMountedParams, "appId" | "sidebar">,
): void {
  if (app.appId !== sent.appId || (app.mountedSidebar ?? false) !== sent.sidebar)
    throw new Error("Invalid app mount response")
  installedApp(app)
}

export function updatedApp(
  { app, review, turnedOff, added }: AppsUpdateResult,
  sent: Pick<AppsUpdateParams, "reviewedDigest">,
): void {
  const updated =
    app !== undefined &&
    !turnedOff &&
    !added &&
    app.appId === review.appId &&
    app.digest === review.digest
  const asked = !app && turnedOff && added && sent.reviewedDigest === undefined
  if (!updated && !asked) throw new Error("Invalid app update response")
  if (app) installedApp(app)
}

export function appPackage(
  answer: AppsPackageResult,
  sent: { readonly appId?: string; readonly digest?: string } = {},
): void {
  if ((answer.package === undefined) === (answer.transfer === undefined))
    throw new Error("Invalid app package response")
  if (
    (sent.appId !== undefined && answer.review.appId !== sent.appId) ||
    (sent.digest !== undefined && answer.review.digest !== sent.digest)
  )
    throw new Error("Invalid app package response: another app")
}

export function appTransferWritten(
  answer: AppsTransferWriteResult,
  sent: AppsTransferWriteParams,
): void {
  const padding = sent.data.endsWith("==") ? 2 : sent.data.endsWith("=") ? 1 : 0
  const written = (sent.data.length / 4) * 3 - padding
  if (answer.received !== sent.offset + written || answer.complete !== sent.last)
    throw new Error("Invalid app transfer response")
}

export function issueSlot({ pageId, page, transfer }: IssueSlotResult): void {
  if ((page && transfer) || (pageId !== undefined) !== Boolean(page ?? transfer))
    throw new Error("Invalid issue slot response")
}
