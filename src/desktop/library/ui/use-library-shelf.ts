import { useMemo } from "react"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectChannels } from "../../workspace/adapters/store/selectors"
import type { LibraryQuestion } from "../model/library-ask"
import { rowsDrawn } from "../model/library-feed"
import {
  foldersShown,
  narrowed,
  rowsShown,
  type LibraryFolder,
} from "../model/library-folders"
import type { LibraryPlace } from "../model/library-place"
import type { LibraryRow } from "../model/library-row"
import { rowsWhere } from "../model/library-where"
import type { PlaceControl } from "./library-provider"
import { useArtifactPlaces, type ArtifactPlaces } from "./use-artifact-places"
import type { LibraryFeedView } from "./use-library-feed"
import { useLibraryFolders, type LibraryFolders } from "./use-library-folders"

export interface LibraryShelf {
  readonly place: LibraryPlace
  readonly go: PlaceControl[1]
  readonly folders: LibraryFolders
  readonly places: ArtifactPlaces
  readonly tiles: readonly LibraryFolder[]
  readonly rows: readonly LibraryRow[]
  readonly narrowed: boolean
  readonly whereUnknown: boolean
}

export function useLibraryShelf(
  view: LibraryFeedView,
  question: LibraryQuestion,
  control: PlaceControl,
): LibraryShelf {
  const [place, go] = control
  const channels = useWorkspaceSelector(selectChannels)
  const drawn = rowsDrawn(view.feed)
  const places = useArtifactPlaces(drawn)
  const folders = useLibraryFolders(view, control)
  const { all, moved } = folders
  const { known } = places
  const shown = useMemo(() => {
    const tiles = foldersShown(all, place, question, channels)
    const where = rowsWhere(drawn, known, place.where)
    return {
      tiles,
      rows: rowsShown(where.rows, tiles, place, question, moved),
      whereUnknown: where.unknown,
      narrowed: narrowed(question, place),
    }
  }, [all, place, question, channels, drawn, known, moved])
  return { place, go, folders, places, ...shown }
}
