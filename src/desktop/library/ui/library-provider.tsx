import {
  createContext,
  useContext,
  useEffect,
  useMemo,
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
import { libraryToOpen, openLibraryEventName } from "../open-library"

export type PlaceControl = readonly [LibraryPlace, Dispatch<LibraryPlaceEvent>]

const FoldersContext = createContext<FolderSource | undefined>(undefined)
const PlaceContext = createContext<PlaceControl | null>(null)

export function LibraryProvider({
  folders,
  children,
}: {
  folders: FolderSource | undefined
  children: ReactNode
}) {
  const [place, dispatch] = useReducer(stepLibraryPlace, libraryStart)
  useEffect(() => {
    const open = (event: Event) => {
      const at = libraryToOpen(event)
      if (at) dispatch({ type: "openAt", ...at })
    }
    window.addEventListener(openLibraryEventName, open)
    return () => window.removeEventListener(openLibraryEventName, open)
  }, [])
  const control = useMemo(() => [place, dispatch] as const, [place])
  return (
    <FoldersContext.Provider value={folders}>
      <PlaceContext.Provider value={control}>{children}</PlaceContext.Provider>
    </FoldersContext.Provider>
  )
}

export function useFolderSource(): FolderSource | undefined {
  return useContext(FoldersContext)
}

export function useLibraryPlace(): PlaceControl {
  const own = useReducer(stepLibraryPlace, libraryStart)
  return useContext(PlaceContext) ?? own
}
