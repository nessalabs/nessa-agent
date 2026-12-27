export type HeldFile = {
  digest: string
  mediaType: string
  size: number
}

export type PublishedFile = HeldFile & {
  name: string
  turnId?: string
}

export type HeldFileFailure = "not-held" | "deleted" | "damaged" | "unavailable"

export type PublishedPlacement<File extends PublishedFile = PublishedFile> = {
  byExecution: Map<string, File[]>
  before: File[]
  after: File[]
}

export function placePublished<File extends PublishedFile>(
  files: readonly File[],
  shownExecutionIds: Iterable<string>,
): PublishedPlacement<File> {
  const shown = new Set(shownExecutionIds)
  const placement: PublishedPlacement<File> = {
    byExecution: new Map(),
    before: [],
    after: [],
  }
  for (const file of files) {
    if (file.turnId === undefined) placement.after.push(file)
    else if (!shown.has(file.turnId)) placement.before.push(file)
    else
      placement.byExecution.set(file.turnId, [
        ...(placement.byExecution.get(file.turnId) ?? []),
        file,
      ])
  }
  return placement
}
