import { gatewayHttpOrigin } from "./gateway-http.js"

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
  "busy",
] as const

export type UploadRefusalCode = (typeof uploadRefusals)[number]

export function uploadRefusal(body: unknown): UploadRefusalCode | "unexpected_response" {
  const code =
    body && typeof body === "object" && !Array.isArray(body)
      ? (body as { code?: unknown }).code
      : undefined
  return (
    uploadRefusals.find((known) => known === code) ?? ("unexpected_response" as const)
  )
}

export function attachmentUploadUrl(sessionUrl: string): string {
  return `${gatewayHttpOrigin(sessionUrl)}/attachments`
}
