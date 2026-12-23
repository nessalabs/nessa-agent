import { useEffect, useState } from "react"
import type { DocName, LiveDocKey, LiveDocs } from "../application/ports"

export type NamedDoc = Omit<DocName, "openedAt">

export function useKeptName(
  docs: LiveDocs | undefined,
  { gatewayId, artifactId }: LiveDocKey,
  wanted: boolean,
): DocName | undefined {
  const [found, setFound] = useState<{ of: LiveDocs; at: string; about: DocName }>()
  const at = JSON.stringify([gatewayId, artifactId])
  useEffect(() => {
    if (docs === undefined || !wanted) return
    let live = true
    docs.kept().then(
      (all) => {
        const one = all.find(
          (doc) => doc.gatewayId === gatewayId && doc.artifactId === artifactId,
        )
        if (live && one) setFound({ of: docs, at, about: one.about })
      },
      (cause: unknown) => console.error("A kept document's name was not read", cause),
    )
    return () => {
      live = false
    }
  }, [docs, gatewayId, artifactId, at, wanted])
  return found?.of === docs && found?.at === at ? found?.about : undefined
}

export function useKeepName(
  docs: LiveDocs | undefined,
  { gatewayId, artifactId }: LiveDocKey,
  about: NamedDoc | undefined,
): void {
  useEffect(() => {
    if (docs === undefined || about === undefined) return
    docs.keepName({ gatewayId, artifactId }, about).catch((cause: unknown) => {
      console.error("A document's name was not kept", cause)
    })
  }, [docs, gatewayId, artifactId, about])
}
