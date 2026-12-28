import { desktopEventBus } from "../adapters/desktop-event-bus"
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

export function openLibrary(at: LibraryOpening = {}): void {
  desktopEventBus.emit("open-library", at)
}
