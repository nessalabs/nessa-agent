import type { CloudPart } from "../../cloud/application/ports"
import type { FolderChange, LibraryFolder, NewArtifact } from "../model/library-folders"
import type { LibraryRow } from "../model/library-row"

export interface FolderSource extends CloudPart<FolderChange> {
  folders(): Promise<readonly LibraryFolder[]>
  make(requestId: string, artifact: NewArtifact): Promise<LibraryRow>
}
