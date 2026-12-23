import { createContext } from "react"
import type { LibraryOpened } from "./model/library-row"
import type { LibraryOpening } from "./open-library"

export interface LibraryHosting {
  readonly openTab: ((artifact: LibraryOpened) => void) | null
  readonly shown: boolean
  readonly opening: LibraryOpening | undefined
  readonly openingTaken: () => void
}

export const LibraryHost = createContext<LibraryHosting>({
  openTab: null,
  shown: true,
  opening: undefined,
  openingTaken: () => undefined,
})
