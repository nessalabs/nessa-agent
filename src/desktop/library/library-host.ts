import { createContext } from "react"
import type { LibraryRow } from "./model/library-row"

export interface LibraryHosting {
  readonly openTab: ((row: LibraryRow) => void) | null
  readonly shown: boolean
}

export const LibraryHost = createContext<LibraryHosting>({ openTab: null, shown: true })
