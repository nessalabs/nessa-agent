import {
  createContext,
  useContext,
  useEffect,
  useReducer,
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
import type { LibraryOpening } from "../open-library"

export type PlaceControl = readonly [LibraryPlace, Dispatch<LibraryPlaceEvent>]

const FoldersContext = createContext<FolderSource | undefined>(undefined)

export function LibraryProvider({
  folders,
  children,
}: {
  folders: FolderSource | undefined
  children: ReactNode
}) {
  return <FoldersContext.Provider value={folders}>{children}</FoldersContext.Provider>
}

export function useFolderSource(): FolderSource | undefined {
  return useContext(FoldersContext)
}

export function useLibraryPlace(
  opening: LibraryOpening | undefined,
  opened: (at: LibraryOpening) => void,
): PlaceControl {
  const control = useReducer(stepLibraryPlace, opening, (at) =>
    at === undefined
      ? libraryStart
      : stepLibraryPlace(libraryStart, { type: "openAt", ...at }),
  )
  const [, dispatch] = control
  useEffect(() => {
    if (opening === undefined) return
    dispatch({ type: "openAt", ...opening })
    opened(opening)
  }, [opening, opened, dispatch])
  return control
}
