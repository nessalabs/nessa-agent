import type { UploadFailure } from "../../model"

export function uploadFailureText(reason: UploadFailure): string {
  switch (reason) {
    case "unreadable":
      return "it could not be read"
    case "unsupported-image":
      return "the gateway could not read this image format"
    case "too-large":
      return "it could not be brought under this model's limits"
    case "image-input-unsupported":
      return "this agent's model does not take images"
    case "conversation-deleted":
      return "this conversation was deleted"
    case "busy":
      return "the gateway was busy with other uploads"
    case "interrupted":
      return "the upload was cut off or timed out"
    case "unavailable":
      return "the gateway could not be reached"
    case "rejected":
      return "the gateway refused it"
  }
}

export function uploadFailureSummary(reason: UploadFailure): string {
  switch (reason) {
    case "unreadable":
      return "The file couldn't be read."
    case "unsupported-image":
      return "That image format isn't supported."
    case "too-large":
      return "The image is too large for this model."
    case "image-input-unsupported":
      return "This agent's model doesn't take images."
    case "conversation-deleted":
      return "This conversation was deleted."
    case "busy":
      return "The gateway is busy. Try again in a moment."
    case "interrupted":
      return "The upload was interrupted."
    case "unavailable":
      return "Couldn't reach the gateway."
    case "rejected":
      return "The gateway refused the attachment."
  }
}

export function worthRetrying(reason: UploadFailure): boolean {
  return (
    reason !== "unsupported-image" &&
    reason !== "too-large" &&
    reason !== "image-input-unsupported" &&
    reason !== "conversation-deleted"
  )
}
