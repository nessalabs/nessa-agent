import type {
  AppsTransferReadParams,
  AppsTransferReadResult,
  IssueSlotCloseParams,
  IssueSlotPage,
  IssueSlotParams,
  IssueSlotResult,
} from "../generated/product.js"
import { checkedShape } from "../protocol/product-shape.js"
import { readTransfer } from "./transfers.js"

export interface IssueSlotRead {
  readonly issueVersion: number
  readonly sourceVersion: number
  readonly opened?: IssueSlotOpened
}

export interface IssueSlotOpened {
  readonly pageId: string
  readonly page: IssueSlotPage
}

export interface IssueSlotCalls {
  openSlot(params: IssueSlotParams): Promise<IssueSlotResult>
  closeSlot(params: IssueSlotCloseParams): Promise<unknown>
  readTransfer(params: AppsTransferReadParams): Promise<AppsTransferReadResult>
}

export async function openIssueSlot(
  calls: IssueSlotCalls,
  params: IssueSlotParams,
): Promise<IssueSlotRead> {
  const { issueVersion, sourceVersion, pageId, page, transfer } =
    await calls.openSlot(params)
  if (pageId !== undefined && page)
    return { issueVersion, sourceVersion, opened: { pageId, page } }
  if (pageId === undefined || !transfer) return { issueVersion, sourceVersion }
  try {
    const bytes = await readTransfer(calls, transfer)
    const parsed: unknown = JSON.parse(
      new TextDecoder("utf-8", { fatal: true }).decode(bytes),
    )
    return {
      issueVersion,
      sourceVersion,
      opened: {
        pageId,
        page: checkedShape("issue.slot", parsed, "IssueSlotPage") as IssueSlotPage,
      },
    }
  } catch (error) {
    await calls.closeSlot({ page: pageId }).catch(() => undefined)
    throw error instanceof SyntaxError || error instanceof TypeError
      ? new Error("Invalid issue slot response")
      : error
  }
}
