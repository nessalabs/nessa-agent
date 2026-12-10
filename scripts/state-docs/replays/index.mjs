import { artifactDraftReplay } from "./artifact-draft.mjs"
import { artifactViewReplay } from "./artifact-view.mjs"
import { changeGuideViewReplay } from "./change-guide-view.mjs"
import { chatDetailsCardReplay } from "./chat-details-card.mjs"
import { REPLAY_SOURCES } from "./manifest.mjs"
import { retryRowReplay } from "./retry-row.mjs"

export const replays = [
  artifactDraftReplay,
  artifactViewReplay,
  chatDetailsCardReplay,
  changeGuideViewReplay,
  retryRowReplay,
]

export { REPLAY_SOURCES }
