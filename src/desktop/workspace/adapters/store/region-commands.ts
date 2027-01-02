import type { LibraryOpening } from "../../../library/open-library"
import type { WorkspaceCommand } from "./commands"

export interface RegionCommands {
  readonly newItem?: () => WorkspaceCommand
  readonly showLibrary?: (at?: LibraryOpening) => WorkspaceCommand
  readonly showApp?: (appId: string) => WorkspaceCommand
}
