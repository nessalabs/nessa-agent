import { useEffect, useState } from "react"
import type { KeptDoc, LiveDocs } from "../../live-docs"

const none: readonly KeptDoc[] = []

export function useKeptDocs(
  liveDocs: LiveDocs | undefined,
  away: readonly string[],
): readonly KeptDoc[] {
  const [kept, setKept] = useState(none)
  useEffect(() => {
    if (liveDocs === undefined || away.length === 0) {
      setKept(none)
      return
    }
    let live = true
    liveDocs.kept().then(
      (all) => {
        if (live) setKept(all.filter(({ gatewayId }) => away.includes(gatewayId)))
      },
      (cause: unknown) => console.error("What is kept here could not be listed", cause),
    )
    return () => {
      live = false
    }
  }, [liveDocs, away])
  return kept
}
