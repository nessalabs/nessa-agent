import { useContext, useState, type ReactNode } from "react"
import { ChoosingFolder } from "../../../folder-picker/ui/choosing-folder"
import { MachineFoldersContext } from "../../../folder-picker/ui/machine-folders-context"
import { parseQualifiedId } from "../../model/gateway-id"
import { folderWords } from "../../model/waiting-decisions"

export interface FolderQuestion {
  readonly askId: string
  readonly sessionId: string
  readonly question: string
  readonly focuses?: boolean
  readonly onChosen: (words: string) => void
}

export function useFolderAnswer(stillAsked: (askId: string) => boolean): {
  readonly ask: ((question: FolderQuestion) => void) | undefined
  readonly choosing: boolean
  readonly surface: ReactNode
} {
  const canChoose = useContext(MachineFoldersContext) !== undefined
  const [opened, setAsked] = useState<FolderQuestion | null>(null)
  const asked = opened && stillAsked(opened.askId) ? opened : null
  const close = () => setAsked(null)
  return {
    ask: canChoose ? setAsked : undefined,
    choosing: asked !== null,
    surface: asked ? (
      <ChoosingFolder
        asks={asked.question}
        leavesFocus={asked.focuses}
        start={{ machineId: parseQualifiedId(asked.sessionId).gatewayId }}
        onDone={(chosen) => {
          close()
          if (chosen) asked.onChosen(folderWords(chosen))
        }}
      />
    ) : null,
  }
}
