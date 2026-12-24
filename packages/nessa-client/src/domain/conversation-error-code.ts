import { ConversationErrorCode } from "../generated/product.js"

export const conversationErrorCode = (code: string): ConversationErrorCode | undefined =>
  (Object.values(ConversationErrorCode) as string[]).includes(code)
    ? (code as ConversationErrorCode)
    : undefined
