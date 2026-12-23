import { nudgeNames } from "./named-file-nudge"

type WrittenMessage = {
  executionId: string
  userText: string
  app?: unknown
  agent?: unknown
  plugin?: string
  attachments: readonly unknown[]
  files: readonly unknown[]
  uploads?: readonly unknown[]
}

export function wordsAlone(message: WrittenMessage): boolean {
  return (
    message.userText.trim() !== "" &&
    message.app === undefined &&
    message.agent === undefined &&
    message.plugin === undefined &&
    message.attachments.length === 0 &&
    message.files.length === 0 &&
    (message.uploads ?? []).length === 0 &&
    nudgeNames(message.executionId, message.userText) === null
  )
}
