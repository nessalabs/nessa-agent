import { artifactBounds, type ArtifactsApi } from "@nessa/client/internal"
import { CloudRefused } from "../../../cloud/model/refusal"

type LibraryAnswer = Awaited<ReturnType<ArtifactsApi["library"]>>

export type ArtifactHere = LibraryAnswer["rows"][number]

export async function artifactHere(
  { library }: Pick<ArtifactsApi, "library">,
  artifactId: string,
): Promise<ArtifactHere | undefined> {
  let cursor: LibraryAnswer["next"]
  let isWhole = true
  do {
    const { rows, next, whole } = await library({
      sort: "newest",
      limit: artifactBounds.libraryPage,
      ...(cursor ? { cursor } : {}),
    })
    const found = rows.find((row) => row.artifactId === artifactId)
    if (found) return found
    isWhole &&= whole
    cursor = next
  } while (cursor)
  if (!isWhole) throw new CloudRefused({ kind: "unavailable" })
  return undefined
}
