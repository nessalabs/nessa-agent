import type {
  PluginsReadTransferParams,
  PluginsReadTransferResult,
  IssuesCloseSlotParams,
  IssueSlotPage,
  IssuesOpenSlotParams,
  IssuesOpenSlotResult,
} from "../generated/product.js"
import { checkedShape } from "../protocol/product-shape.js"
import { readTransfer } from "./transfers.js"

export interface IssueSlotRead {
  readonly issueRevision: number
  readonly sourceRevision: number
  readonly opened?: IssueSlotOpened
}

export interface IssueSlotOpened {
  readonly pageId: string
  readonly page: IssueSlotPage
}

export interface IssueSlotCalls {
  openSlot(params: IssuesOpenSlotParams): Promise<IssuesOpenSlotResult>
  closeSlot(params: IssuesCloseSlotParams): Promise<unknown>
  readTransfer(params: PluginsReadTransferParams): Promise<PluginsReadTransferResult>
}

export async function openIssueSlot(
  calls: IssueSlotCalls,
  params: IssuesOpenSlotParams,
): Promise<IssueSlotRead> {
  const {
    issueRevision: issueVersion,
    sourceRevision: sourceVersion,
    pageId,
    page,
    transfer,
  } = await calls.openSlot(params)
  if (pageId !== undefined && page)
    return {
      issueRevision: issueVersion,
      sourceRevision: sourceVersion,
      opened: { pageId, page },
    }
  if (pageId === undefined || !transfer)
    return { issueRevision: issueVersion, sourceRevision: sourceVersion }
  try {
    const bytes = await readTransfer(calls, transfer)
    const parsed: unknown = JSON.parse(
      new TextDecoder("utf-8", { fatal: true }).decode(bytes),
    )
    return {
      issueRevision: issueVersion,
      sourceRevision: sourceVersion,
      opened: {
        pageId,
        page: checkedShape("issues.openSlot", parsed, "IssueSlotPage") as IssueSlotPage,
      },
    }
  } catch (error) {
    await calls.closeSlot({ page: pageId }).catch(() => undefined)
    throw error instanceof SyntaxError || error instanceof TypeError
      ? new Error("Invalid issue slot response")
      : error
  }
}
