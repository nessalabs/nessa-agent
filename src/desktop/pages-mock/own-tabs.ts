import {
  notesArtifactId,
  tripArtifactId,
  tripSessionId,
} from "../workspace/adapters/in-memory/sample-pages"
import type { ArtifactTab } from "./model"

export const tripTab: ArtifactTab = {
  id: tripArtifactId,
  kind: "page",
  title: "Trip planner",
  sessionId: tripSessionId,
}
export const notesTab: ArtifactTab = {
  id: notesArtifactId,
  kind: "document",
  title: "Lisbon notes",
  sessionId: tripSessionId,
}

export const sintra = "slow-iberia.example/sintra"
