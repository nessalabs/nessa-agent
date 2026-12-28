import { artifactBounds } from "@nessa/client/internal"
import { CloudRefused } from "../../../cloud/model/refusal"
import type {
  LibraryAsk,
  LibraryCursor,
  LibraryPage,
  LibraryWireRow,
} from "../../../workspace/model/artifact-library"

export type ArtifactHere = LibraryWireRow

export type LibraryRead = (ask: LibraryAsk) => Promise<LibraryPage>

export async function artifactHere(
  library: LibraryRead,
  artifactId: string,
): Promise<ArtifactHere | undefined> {
  let cursor: LibraryCursor | undefined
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
