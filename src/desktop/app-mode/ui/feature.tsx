import type { ReactNode } from "react"
import { useFeature } from "../adapters/app-mode-preference"
import type { AppFeatureId } from "../model/app-mode"

/** Shows what is inside it only while the feature `id` is on. */
export function Feature({ id, children }: { id: AppFeatureId; children: ReactNode }) {
  return useFeature(id) ? children : null
}
