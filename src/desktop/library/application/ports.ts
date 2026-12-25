import type { CloudPart } from "../../cloud/application/ports"
import type {
  ArtifactMove,
  FolderChange,
  LibraryFolder,
  NewArtifact,
} from "../model/library-folders"
import type { LibraryRow } from "../model/library-row"

export interface FolderSource extends CloudPart<FolderChange> {
  folders(): Promise<readonly LibraryFolder[]>
  move(requestId: string, move: ArtifactMove): Promise<number>
  make(requestId: string, artifact: NewArtifact): Promise<LibraryRow>
}
