const SERVER = "nessa-agents"

type Saved = { readonly save?: string; readonly keepErrors?: boolean }

const tool = (name: string, args: Record<string, unknown>, saved: Saved = {}) => ({
  do: "tool" as const,
  title: name,
  call: { server: SERVER, tool: name, arguments: args },
  ...(saved.save === undefined ? {} : { save: saved.save }),
  ...(saved.keepErrors ? { keepErrors: true } : {}),
})

export function writeFile(path: string, text: string) {
  return { do: "write" as const, path, text }
}

export function editFile(path: string, newText: string, oldText?: string | null) {
  return {
    do: "edit" as const,
    path,
    newText,
    ...(oldText === undefined ? {} : { oldText }),
  }
}

export function publish(
  path: string,
  over?: {
    readonly artifactId: string
    readonly baseVersion: number
    readonly replace?: boolean
  },
  saved?: Saved,
) {
  return tool(
    "publish_file",
    {
      path,
      ...(over === undefined
        ? {}
        : {
            artifactId: over.artifactId,
            baseVersion: over.baseVersion,
            ...(over.replace === undefined ? {} : { replace: over.replace }),
          }),
    },
    saved,
  )
}

export function publishAs(path: string, name: string, saved?: Saved) {
  return tool("publish_file", { path, name }, saved)
}

export function publishPage(
  artifactId: string,
  first: { readonly access: "public" | "private"; readonly name?: string } | undefined,
  saved?: Saved,
) {
  return tool("publish_page", { artifactId, ...first }, saved)
}

export function readArtifact(
  artifactId: string,
  at: { readonly version?: number; readonly offset?: number } = {},
  saved?: Saved,
) {
  return tool(
    "read_artifact",
    {
      artifactId,
      ...(at.version === undefined ? {} : { version: at.version }),
      offset: at.offset ?? 0,
    },
    saved,
  )
}

export function editArtifact(
  artifactId: string,
  edits: readonly { readonly old: string; readonly new: string }[],
  saved?: Saved,
  commentId?: string,
) {
  return tool(
    "edit_artifact",
    { artifactId, edits, ...(commentId === undefined ? {} : { commentId }) },
    saved,
  )
}

export function listArtifacts(saved?: Saved) {
  return tool("list_artifacts", {}, saved)
}

export function listComments(artifactId: string, saved?: Saved) {
  return tool("list_artifact_comments", { artifactId }, saved)
}

export function replyToComment(
  artifactId: string,
  commentId: string,
  text: string,
  saved?: Saved,
) {
  return tool("reply_to_artifact_comment", { artifactId, commentId, text }, saved)
}

export function showInvestigation(fields: Record<string, unknown>, saved?: Saved) {
  return tool("show_investigation", fields, saved)
}

export function say(text: string) {
  return { do: "text" as const, chunks: [text] }
}

export const end = { do: "end" as const }
