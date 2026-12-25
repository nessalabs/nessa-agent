import type { LibraryQuestion } from "./model/library-ask"
import type { FolderRef, LibraryTab, LibraryWhere } from "./model/library-place"

export interface LibraryOpening {
  readonly tab?: LibraryTab
  readonly where?: LibraryWhere
  readonly project?: string | null
  readonly folder?: FolderRef | null
  readonly question?: LibraryQuestion
  readonly page?: string
}

export const openLibraryEventName = "nessa:open-library"

export function openLibrary(at: LibraryOpening = {}) {
  window.dispatchEvent(
    new CustomEvent<LibraryOpening>(openLibraryEventName, { detail: at }),
  )
}

export function libraryToOpen(event: Event): LibraryOpening | null {
  return event.type === openLibraryEventName && event instanceof CustomEvent
    ? (event.detail as LibraryOpening)
    : null
}
