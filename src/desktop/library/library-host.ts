import { createContext } from "react"
import type { LibraryRow } from "./model/library-row"
import type { LibraryOpening } from "./open-library"

export interface LibraryHosting {
  readonly openTab: ((row: LibraryRow) => void) | null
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
