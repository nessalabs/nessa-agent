import { conversationIdPattern } from "../protocol/conversation-validate.js"

const utf8 = new TextEncoder()

export function boundedText(value: string, name: string, maxBytes: number): string {
  if (
    typeof value !== "string" ||
    !value.trim() ||
    utf8.encode(value).byteLength > maxBytes
  )
    throw new TypeError(`${name} must contain 1-${maxBytes} UTF-8 bytes`)
  return value
}

export function validConversationId(value: string): string {
  if (typeof value !== "string" || !conversationIdPattern.test(value))
    throw new TypeError("Conversation ID must be a canonical lowercase UUID")
  return value
}
