import type { KeptDraft } from "../../model/kept-draft"
import type { WorkspaceState } from "../workspace-state"

export function namedImageUrls(state: WorkspaceState): Set<string> {
  const urls = new Set<string>()
  for (const images of Object.values(state.composerImages))
    for (const image of images) urls.add(image.url)
  for (const messages of Object.values(state.outbox))
    for (const message of messages)
      for (const image of message.localImages ?? []) urls.add(image.url)
  const view = state.chatDetails.view
  if (view?.kind === "image" && view.image.kind === "url") urls.add(view.image.url)
  return urls
}

export function imageNamesMayHaveChanged(
  previous: WorkspaceState,
  current: WorkspaceState,
): boolean {
  return (
    previous.composerImages !== current.composerImages ||
    previous.outbox !== current.outbox ||
    previous.chatDetails.view !== current.chatDetails.view
  )
}

export function releasedImageUrls(
  previous: WorkspaceState,
  current: WorkspaceState,
): string[] {
  if (!imageNamesMayHaveChanged(previous, current)) return []
  const kept = namedImageUrls(current)
  return [...namedImageUrls(previous)].filter((url) => !kept.has(url))
}

export function keptImageUrls(drafts: readonly KeptDraft[]): string[] {
  return drafts.flatMap((draft) =>
    [
      ...draft.images,
      ...draft.unsent.flatMap((message) => message.localImages ?? []),
    ].map((image) => image.url),
  )
}
