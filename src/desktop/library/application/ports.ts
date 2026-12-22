import type { CloudPart } from "../../cloud/application/ports"
import type { FolderChange, LibraryFolder } from "../model/library-folders"

export interface FolderSource extends CloudPart<FolderChange> {
  folders(): Promise<readonly LibraryFolder[]>
}
