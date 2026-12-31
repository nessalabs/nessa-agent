import type { AgentPages } from "../conversation"
import type { AppDependencies } from "./dependencies"

export const pageReads =
  (conversation: AppDependencies["conversation"]): AgentPages["read"] =>
  ({ artifactId }, file, signal) =>
    conversation.readArtifactFile(artifactId, file, signal)
