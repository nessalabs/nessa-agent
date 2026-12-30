import { messageImages, type Conversation } from "../../model"

export function readyToSendAside(item: Conversation): boolean {
  if (!item.sendsWhenReady) return false
  if (item.remote?.capabilities.imageInput === false) return true
  const images = messageImages(item.draft)
  if (!images.ok) return images.refusal.kind !== "upload-in-flight"
  if (images.images.length === 0) return true
  return item.remote !== undefined && item.readError === undefined
}
