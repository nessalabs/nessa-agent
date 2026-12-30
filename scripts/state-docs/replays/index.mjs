import { artifactDraftReplay } from "./artifact-draft.mjs"
import { artifactThreadWorkingReplay } from "./artifact-thread-working.mjs"
import { artifactViewReplay } from "./artifact-view.mjs"
import { changeGuideViewReplay } from "./change-guide-view.mjs"
import { chatDetailsCardReplay } from "./chat-details-card.mjs"
import { clientCallReplay } from "./client-call.mjs"
import { decisionReadsReplay } from "./decision-reads.mjs"
import { desktopFailureToastsReplay } from "./desktop-failure-toasts.mjs"
import { followReplay } from "./follow.mjs"
import { githubSheetReplay } from "./github-sheet.mjs"
import { issuesMovesReplay } from "./issues-moves.mjs"
import { REPLAY_SOURCES } from "./manifest.mjs"
import { mcpAppViewLifecycleReplay } from "./mcp-app-view-lifecycle.mjs"
import { orgOfferKeeperReplay } from "./org-offer-keeper.mjs"
import { outsideAppKeysReplay } from "./outside-app-keys.mjs"
import { providerSlotViewReplay } from "./provider-slot-view.mjs"
import { retryRowReplay } from "./retry-row.mjs"
import { terminalRecordReplay } from "./terminal-record.mjs"

export const replays = [
  artifactDraftReplay,
  artifactViewReplay,
  chatDetailsCardReplay,
  clientCallReplay,
  changeGuideViewReplay,
  retryRowReplay,
  desktopFailureToastsReplay,
  outsideAppKeysReplay,
  orgOfferKeeperReplay,
  decisionReadsReplay,
  providerSlotViewReplay,
  githubSheetReplay,
  mcpAppViewLifecycleReplay,
  issuesMovesReplay,
  artifactThreadWorkingReplay,
  followReplay,
  terminalRecordReplay,
]

export { REPLAY_SOURCES }
