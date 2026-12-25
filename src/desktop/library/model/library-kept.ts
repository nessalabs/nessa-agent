import type { KeptDoc } from "../../live-docs"
import type { LibraryQuestion } from "./library-ask"
import type { LibraryRow } from "./library-row"

export function keptRows(
  question: LibraryQuestion,
  kept: readonly KeptDoc[],
  gatewayId: string,
): readonly LibraryRow[] {
  const { scope, folder, from, type, app } = question
  const answersHere =
    scope.kind === "all" &&
    folder === null &&
    from === "anyone" &&
    app === null &&
    (type === "any" || type === "document")
  if (!answersHere) return []
  const wanted = question.query.trim().toLocaleLowerCase()
  const placeOf = (row: LibraryRow) =>
    question.sort === "recent" ? (row.recentAt ?? 0) : row.recordedAtMs
  return kept
    .filter((doc) => doc.gatewayId === gatewayId)
    .filter(({ about }) =>
      [about.name, about.title ?? ""].some((words) =>
        words.toLocaleLowerCase().includes(wanted),
      ),
    )
    .map(({ artifactId, about }) => ({
      ...about,
      gatewayId,
      artifactId,
      kind: "document" as const,
      revision: 0,
      reach: "own" as const,
      recentAt: Math.max(about.openedAt, about.recordedAtMs),
    }))
    .sort((a, b) => placeOf(b) - placeOf(a))
}
