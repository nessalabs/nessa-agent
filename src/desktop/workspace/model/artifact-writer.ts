import { personName } from "../../../conversation"
import { appActorName } from "../../issues/model/app-actor"
import type { ArtifactAuthor } from "./artifacts"

export function artifactWriterName(author: ArtifactAuthor, agent: string): string {
  const person = () => personName({ displayName: author.personName })
  if (author.app !== undefined)
    return appActorName({ id: author.app, person: author.person }, person)
  if (author.kind === "agent") return agent
  return person()
}

export function appWriterNote(
  shown: { readonly author: ArtifactAuthor } | undefined,
): string | undefined {
  if (shown?.author.app === undefined) return undefined
  return artifactWriterName(shown.author, "")
}
