import type { WorkspaceDependencies } from "./workspace"
import type { IssuesSource } from "./issues/application/ports"
import { fixtureAppPlugin, fixtureConversation, samplePlugin } from "./widgets/sample"
import type { AppWidgetPlugin, NativeWidgetPlugin } from "./widgets"
import {
  joinSubagentSources,
  sampleSubagentKey,
  subagentsPlugin,
  type SubagentSource,
} from "./subagents"
import { sampleSubagentSource } from "./subagents/sample"
import { answerOutsideApp } from "./browser/browser-everyday"
import { sampleBrowserJournal } from "./browser/sample-journal"
import nessaMark from "../../src-tauri/icons/nessa-icon.svg"
import { sampleIssues } from "./issues/adapters/in-memory/sample-issues"
import {
  inMemoryChannels,
  inMemorySharing,
  inMemoryArtifacts,
  inMemoryTerminals,
  inMemorySource,
  learnFixtureAgents,
  sampleAnsweredSession,
  sampleAppSession,
  sampleArtifactDigest,
  sampleArtifactSeeds,
  sampleChanges,
  sampleDecisions,
  sampleDecisionInsights,
  sampleDecisionsCall,
  sampleWidgetSession,
  type InMemoryArtifacts,
  type InMemorySource,
} from "./workspace/sample"
import type { InstalledAppsGateway } from "./installed-apps/adapters/installed-apps-gateway"
import { sampleInstalledApps } from "./installed-apps/adapters/sample-installed-apps"
import type {
  ChangesSource,
  DecisionInsightsSource,
  DecisionSource,
  DecisionsCallSource,
  TerminalSource,
} from "./workspace"

export interface SampleTimers {
  readonly now: () => number
  readonly elapsed: () => number
  readonly after: (ms: number, run: () => void) => () => void
}

export interface SampleFixtureApp {
  readonly sandbox: Parameters<typeof fixtureAppPlugin>[0]["sandbox"]
  readonly page: Parameters<typeof fixtureAppPlugin>[0]["page"]
}

export interface SampleParts {
  readonly source: InMemorySource
  readonly subagents: SubagentSource
  readonly widgets: readonly NativeWidgetPlugin[]
  readonly fixtureApp: (app: SampleFixtureApp) => AppWidgetPlugin
  readonly sharing: NonNullable<WorkspaceDependencies["sharing"]>
  readonly channels: NonNullable<WorkspaceDependencies["channels"]>
  readonly issues: IssuesSource
  readonly decisions: DecisionSource
  readonly decisionInsights: DecisionInsightsSource
  readonly decisionsCall: DecisionsCallSource
  readonly changes: ChangesSource
  readonly artifacts: InMemoryArtifacts
  readonly terminals: TerminalSource
  readonly installedApps: InstalledAppsGateway
}

export type SampleWorkspace = (timers: SampleTimers) => SampleParts

export const sampleWorkspace: SampleWorkspace = ({ now, elapsed, after }) => {
  learnFixtureAgents()
  answerOutsideApp(sampleBrowserJournal(now))
  const source = inMemorySource({ now, after })
  return {
    source,
    subagents: joinSubagentSources(
      [{ key: sampleSubagentKey, source: sampleSubagentSource({ now, after }) }],
      { warn: (message) => console.warn(message) },
    ),
    widgets: [samplePlugin(sampleWidgetSession), subagentsPlugin()],
    fixtureApp: ({ sandbox, page }) =>
      fixtureAppPlugin({
        sessionId: sampleAppSession,
        sandbox,
        timers: { after },
        newId: () => crypto.randomUUID(),
        page,
        conversation: fixtureConversation(source.appMessage),
      }),
    sharing: inMemorySharing({ now }),
    channels: inMemoryChannels({
      add: (channel) => source.addChannel(channel),
      icons: { "desktop-app": nessaMark },
    }),
    issues: sampleIssues(now),
    decisions: sampleDecisions({ now, live: source.ownerDecisions }),
    decisionInsights: sampleDecisionInsights({
      now,
      answeredIn: { sessionId: sampleAnsweredSession, onFollowUp: source.onFollowUp },
    }),
    decisionsCall: sampleDecisionsCall({ after, elapsed }),
    changes: sampleChanges(),
    artifacts: inMemoryArtifacts({
      seeds: sampleArtifactSeeds,
      now,
      digestOf: sampleArtifactDigest,
    }),
    terminals: inMemoryTerminals({ now }),
    installedApps: sampleInstalledApps({
      installed: ["student-workspace", "lab-notes", "side-chat"],
      pinned: ["student-workspace"],
    }),
  }
}
export { seedParkingMock } from "./issues/fixture/parking-mock"
