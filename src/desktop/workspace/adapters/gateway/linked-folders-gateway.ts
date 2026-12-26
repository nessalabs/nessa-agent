import {
  LinkedFolderErrorCode,
  refusalAmong,
  refusalCode,
  type ClientGroups,
} from "@nessa/client/internal"
import {
  LinkedFolderError,
  type LinkedFolderFailure,
  type LinkedFolders,
} from "../../application/ports"

type Calls = {
  readonly sharing: Pick<
    ClientGroups["sharing"],
    "addLinkedFolder" | "removeLinkedFolder" | "listLinkedFolders" | "answerFolderAsk"
  >
}

const linkedFolderRefusal = refusalAmong(LinkedFolderErrorCode)

const failures: Readonly<Record<LinkedFolderErrorCode, LinkedFolderFailure>> = {
  [LinkedFolderErrorCode.FolderAskGone]: "gone",
  [LinkedFolderErrorCode.TooManyFolders]: "too-many",
  [LinkedFolderErrorCode.NotAFolder]: "not-a-folder",
  [LinkedFolderErrorCode.PathNotFound]: "not-found",
  [LinkedFolderErrorCode.FolderNotSupported]: "not-supported",
  [LinkedFolderErrorCode.Unavailable]: "unavailable",
}

function failureOf(error: unknown): LinkedFolderFailure {
  const known = linkedFolderRefusal(error)
  if (known) return failures[known]
  return refusalCode(error) === "not_allowed" ? "not-allowed" : "unavailable"
}

export function linkedFoldersGateway({
  connected,
}: {
  readonly connected: () => Promise<Calls>
}): LinkedFolders {
  const ask = async <Answer>(
    call: (sharing: Calls["sharing"]) => Promise<Answer>,
  ): Promise<Answer> => {
    try {
      return await call((await connected()).sharing)
    } catch (error) {
      throw new LinkedFolderError(failureOf(error), { cause: error })
    }
  }
  return {
    list: async (projectId) =>
      (await ask((sharing) => sharing.listLinkedFolders({ projectId }))).items.map(
        ({ path }) => path,
      ),
    link: async (projectId, path) => {
      await ask((sharing) => sharing.addLinkedFolder({ projectId, path }))
    },
    unlink: async (projectId, path) => {
      await ask((sharing) => sharing.removeLinkedFolder({ projectId, path }))
    },
    answer: async (askId, allow) => {
      await ask((sharing) => sharing.answerFolderAsk({ askId, allow }))
    },
  }
}
