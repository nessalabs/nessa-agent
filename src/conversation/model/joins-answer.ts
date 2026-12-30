export function joinsRunningAnswer(chat: {
  readonly running: boolean
  readonly waiting: number
}): boolean {
  return chat.running && chat.waiting === 0
}
