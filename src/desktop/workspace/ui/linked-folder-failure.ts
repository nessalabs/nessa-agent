import type { LinkedFolderFailure } from "../application/ports"

export const linkedFolderFailureText: Readonly<Record<LinkedFolderFailure, string>> = {
  gone: "The chat isn’t waiting for this any more.",
  "too-many": "This project has as many linked folders as it can.",
  "not-a-folder": "That isn’t a folder.",
  "not-found": "That folder isn’t there any more.",
  "not-supported": "That folder can’t be linked.",
  "not-allowed": "You can’t change this project.",
  unavailable: "That didn’t go through. Try again.",
}
