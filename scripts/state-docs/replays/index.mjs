import { artifactDraftReplay } from "./artifact-draft.mjs"
import { artifactViewReplay } from "./artifact-view.mjs"
import { changeGuideViewReplay } from "./change-guide-view.mjs"
import { chatDetailsCardReplay } from "./chat-details-card.mjs"
import { desktopFailureToastsReplay } from "./desktop-failure-toasts.mjs"
import { REPLAY_SOURCES } from "./manifest.mjs"
import { orgOfferKeeperReplay } from "./org-offer-keeper.mjs"
import { outsideAppKeysReplay } from "./outside-app-keys.mjs"
import { retryRowReplay } from "./retry-row.mjs"

export const replays = [
  artifactDraftReplay,
  artifactViewReplay,
  chatDetailsCardReplay,
  changeGuideViewReplay,
  retryRowReplay,
  desktopFailureToastsReplay,
  outsideAppKeysReplay,
  orgOfferKeeperReplay,
]

export { REPLAY_SOURCES }
