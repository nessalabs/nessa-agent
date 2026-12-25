import type {
  PluginPackageResult,
  PluginsSetPinnedParams,
  PluginsSetPinnedResult,
  PluginsWriteTransferParams,
  PluginsWriteTransferResult,
  PluginsUpdateParams,
  PluginsUpdateResult,
  ChangesListResult,
  InstalledPlugin,
  IssuesOpenSlotResult,
} from "../../generated/product.js"

export function changesPage({ next, offset }: ChangesListResult): void {
  if (next !== undefined && offset !== undefined && next <= offset)
    throw new TypeError("Invalid changes.list answer")
}

export function installedApp(app: InstalledPlugin): void {
  if ((app.sessions === undefined) !== (app.running === undefined))
    throw new Error("Invalid installed app")
}

export function mountedApp(
  { plugin: app }: PluginsSetPinnedResult,
  sent: Pick<PluginsSetPinnedParams, "pluginId" | "sidebar">,
): void {
  if (app.pluginId !== sent.pluginId || (app.mountedSidebar ?? false) !== sent.sidebar)
    throw new Error("Invalid app mount response")
  installedApp(app)
}

export function updatedApp(
  { plugin: app, review, turnedOff, added }: PluginsUpdateResult,
  sent: Pick<PluginsUpdateParams, "reviewedDigest">,
): void {
  const updated =
    app !== undefined &&
    !turnedOff &&
    !added &&
    app.pluginId === review.pluginId &&
    app.digest === review.digest
  const asked = !app && turnedOff && added && sent.reviewedDigest === undefined
  if (!updated && !asked) throw new Error("Invalid app update response")
  if (app) installedApp(app)
}

export function appPackage(
  answer: PluginPackageResult,
  sent: { readonly pluginId: string; readonly digest?: string },
): void {
  if ((answer.package === undefined) === (answer.transfer === undefined))
    throw new Error("Invalid app package response")
  if (
    answer.review.pluginId !== sent.pluginId ||
    (sent.digest !== undefined && answer.review.digest !== sent.digest)
  )
    throw new Error("Invalid app package response: another app")
}

export function appTransferWritten(
  answer: PluginsWriteTransferResult,
  sent: PluginsWriteTransferParams,
): void {
  const padding = sent.data.endsWith("==") ? 2 : sent.data.endsWith("=") ? 1 : 0
  const written = (sent.data.length / 4) * 3 - padding
  if (answer.received !== sent.offset + written || answer.complete !== sent.last)
    throw new Error("Invalid app transfer response")
}

export function issueSlot({ pageId, page, transfer }: IssuesOpenSlotResult): void {
  if ((page && transfer) || (pageId !== undefined) !== Boolean(page ?? transfer))
    throw new Error("Invalid issue slot response")
}
