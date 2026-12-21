import { appActorName } from "../../issues/model/app-actor"
import type { ArtifactAuthor } from "./artifacts"

export function artifactWriterName(author: ArtifactAuthor, agent: string): string {
  if (author.app !== undefined)
    return appActorName(
      { id: author.app, person: author.person },
      () => author.personName ?? "you",
    )
  if (author.kind === "agent") return agent
  return author.personName ?? "you"
}
