import { channelRules, type Project, type ReplyStyles } from "../../generated/product.js"
import { canonicalBase64 } from "../passive-read-validate.js"

export function channel({ place }: Project): void {
  const { twins, homeBox } = place
  if (
    twins.some((twin, index) => index > 0 && (twins[index - 1]?.box ?? "") >= twin.box) ||
    (homeBox !== null && !twins.some((twin) => twin.box === homeBox))
  )
    throw new Error("Invalid channel")
}

export function channelPage(
  page: { channels: Project[]; complete: boolean; cursor?: string },
  after: string | undefined,
): void {
  if (
    page.complete === (page.cursor !== undefined) ||
    (page.cursor !== undefined && page.cursor === after)
  )
    throw new Error("Invalid channel list response")
  page.channels.forEach(channel)
}

export function folderPiece({ data }: { data: string }): void {
  try {
    canonicalBase64(data, channelRules.copyChunkBytes, true)
  } catch {
    throw new Error("Invalid channel read response")
  }
}

export function replyStyles(answer: ReplyStyles): void {
  const choices = [
    answer.nessa.coordinator,
    answer.nessa.session,
    answer.project?.coordinator,
    answer.project?.session,
    answer.effective.coordinator,
    answer.effective.session,
  ]
  if (
    (answer.projectId === undefined) !== (answer.project === undefined) ||
    choices.some(
      (choice) =>
        choice !== undefined &&
        (choice.mode === "custom"
          ? choice.text === undefined
          : (choice.mode !== "plain" && choice.mode !== "off") ||
            choice.text !== undefined),
    )
  )
    throw new TypeError("Invalid reply styles")
}
