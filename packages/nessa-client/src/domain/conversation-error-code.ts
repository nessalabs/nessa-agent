import { SessionErrorCode } from "../generated/product.js"

export const conversationErrorCode = (code: string): SessionErrorCode | undefined =>
  (Object.values(SessionErrorCode) as string[]).includes(code)
    ? (code as SessionErrorCode)
    : undefined
