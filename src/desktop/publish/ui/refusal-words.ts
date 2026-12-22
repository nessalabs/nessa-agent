import type { CloudRefusal } from "../../cloud/model/refusal"

export function refusalWords(refusal: CloudRefusal): string {
  return refusal.kind
}
