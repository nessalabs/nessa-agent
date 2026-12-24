import { gatewayHttpOrigin } from "./gateway-http.js"

/**
 * How long one upload may go unanswered before this client gives up on it. The
 * gateway allows 120 s for the transfer and then still has to normalize the
 * image, so this sits above both; it exists for the request that never answers
 * at all, which would otherwise leave its caller waiting for good.
 */
export const UPLOAD_DEADLINE_MS = 180_000

const uploadRefusals = [
  "ticket_invalid",
  "size_mismatch",
  "digest_mismatch",
  "upload_interrupted",
  "attachment_not_kept",
  "upload_unresolved",
  "upload_timeout",
  "unsupported_image",
  "image_too_large",
  "image_input_unsupported",
  "storage_unavailable",
  "audit_unavailable",
  "temporarily_unavailable",
] as const

export type UploadRefusalCode = (typeof uploadRefusals)[number]

/** A refusal code the upload route is known to give, or `unexpected_response`. */
export function uploadRefusal(body: unknown): UploadRefusalCode | "unexpected_response" {
  const code =
    body && typeof body === "object" && !Array.isArray(body)
      ? (body as { code?: unknown }).code
      : undefined
  return (
    uploadRefusals.find((known) => known === code) ?? ("unexpected_response" as const)
  )
}

/** Where uploads go for a session: `/attachments` on the gateway's own HTTP origin. */
export function attachmentUploadUrl(sessionUrl: string): string {
  return `${gatewayHttpOrigin(sessionUrl)}/attachments`
}
