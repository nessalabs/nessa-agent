import {
  IMAGE_ATTACHMENT_TYPES,
  MAX_IMAGE_ATTACHMENT_BYTES,
  MAX_MESSAGE_FILES,
  MAX_MESSAGE_IMAGE_BYTES,
  MAX_MESSAGE_IMAGES,
  MAX_UPLOAD_BYTES,
} from "@nessa/client/internal"
import type { DraftImageLimits } from "../../model/draft-images"

export const DRAFT_IMAGE_LIMITS: DraftImageLimits = {
  images: MAX_MESSAGE_IMAGES,
  bytes: MAX_IMAGE_ATTACHMENT_BYTES,
  totalBytes: MAX_MESSAGE_IMAGE_BYTES,
  types: IMAGE_ATTACHMENT_TYPES,
  files: MAX_MESSAGE_FILES,
  fileBytes: MAX_UPLOAD_BYTES,
}
