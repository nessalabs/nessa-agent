import type { ReactNode } from "react"
import { useFeature } from "../adapters/app-mode-preference"
import type { AppFeatureId } from "../model/app-mode"

export function Feature({ id, children }: { id: AppFeatureId; children: ReactNode }) {
  return useFeature(id) ? children : null
}
