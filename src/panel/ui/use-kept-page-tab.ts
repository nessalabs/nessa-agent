import { useCallback, useState } from "react"
import type { KeptPage } from "../../conversation"

export function useKeptPageTab(pages: readonly KeptPage[], over: string) {
  const [viewing, setViewing] = useState<{ artifactId: string; over: string }>()
  const page =
    viewing?.over === over
      ? pages.find((each) => each.artifactId === viewing.artifactId)
      : undefined
  if (viewing !== undefined && page === undefined) setViewing(undefined)
  return {
    page,
    show: (artifactId: string) => setViewing({ artifactId, over }),
    leave: useCallback(() => setViewing(undefined), []),
  }
}
