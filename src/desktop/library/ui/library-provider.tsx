import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useReducer,
  useState,
  type Dispatch,
  type ReactNode,
} from "react"
import type { FolderSource } from "../application/ports"
import {
  libraryStart,
  stepLibraryPlace,
  type LibraryPlace,
  type LibraryPlaceEvent,
} from "../model/library-place"
import { libraryToOpen, openLibraryEventName, type LibraryOpening } from "../open-library"

export type PlaceControl = readonly [LibraryPlace, Dispatch<LibraryPlaceEvent>]

interface OpeningHeld {
  readonly opening: LibraryOpening | null
  readonly taken: () => void
}

const FoldersContext = createContext<FolderSource | undefined>(undefined)
const OpeningContext = createContext<OpeningHeld>({ opening: null, taken: () => {} })

export function LibraryProvider({
  folders,
  children,
}: {
  folders: FolderSource | undefined
  children: ReactNode
}) {
  const [opening, setOpening] = useState<LibraryOpening | null>(null)
  useEffect(() => {
    const open = (event: Event) => setOpening(libraryToOpen(event))
    window.addEventListener(openLibraryEventName, open)
    return () => window.removeEventListener(openLibraryEventName, open)
  }, [])
  const held = useMemo(() => ({ opening, taken: () => setOpening(null) }), [opening])
  return (
    <FoldersContext.Provider value={folders}>
      <OpeningContext.Provider value={held}>{children}</OpeningContext.Provider>
    </FoldersContext.Provider>
  )
}

export function useFolderSource(): FolderSource | undefined {
  return useContext(FoldersContext)
}

export function useLibraryPlace(opened: () => void): PlaceControl {
  const { opening, taken } = useContext(OpeningContext)
  const control = useReducer(stepLibraryPlace, opening, (at) =>
    at === null
      ? libraryStart
      : stepLibraryPlace(libraryStart, { type: "openAt", ...at }),
  )
  const [, dispatch] = control
  useEffect(() => {
    if (opening === null) return
    dispatch({ type: "openAt", ...opening })
    opened()
    taken()
  }, [opening, taken, opened, dispatch])
  return control
}
