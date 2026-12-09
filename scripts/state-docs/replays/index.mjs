import { changeGuideViewReplay } from "./change-guide-view.mjs"
import { chatDetailsCardReplay } from "./chat-details-card.mjs"
import { retryRowReplay } from "./retry-row.mjs"

export const replays = [chatDetailsCardReplay, changeGuideViewReplay, retryRowReplay]

export const replayedSources = [
  ...new Set(replays.flatMap((entry) => entry.sources)),
].sort()
