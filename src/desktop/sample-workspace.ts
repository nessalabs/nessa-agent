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
import type { Hearing } from "./dictation"
import { sampleHearing } from "./dictation/sample"
import { answerOutsideApp } from "./browser/browser-everyday"
import { sampleBrowserJournal } from "./browser/sample-journal"
import type { ConnectedFeed } from "./github-issues"
import { sampleGithubFeed } from "./github-issues/adapters/in-memory/sample-github-feed"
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
  sampleChatPlaces,
  sampleHandovers,
  sampleDecisions,
  sampleDecisionInsights,
  sampleDecisionsCall,
  sampleStepAgents,
  sampleTrips,
  sampleWidgetSession,
  sampleSetup,
  sampleWork,
  sampleAppProject,
  sampleAppProjectScene,
  sampleWorkspaceIndex,
  type InMemoryArtifacts,
  type InMemorySource,
  type SampleChatPlaces,
} from "./workspace/sample"
import { sampleOwners } from "./workspace/adapters/in-memory/sample-owners"
import type { CloudSources } from "./cloud"
import type { LiveDocs } from "./live-docs"
import { sampleDocs, sampleDocScene } from "./live-docs/adapters/in-memory/sample-docs"
import type { FolderSource } from "./library"
import type { InMemoryFolders } from "./library/adapters/in-memory/in-memory-folders"
import { sampleFolders } from "./library/adapters/in-memory/sample-folders"
import { sampleCloud, sampleCloudScene } from "./cloud/adapters/in-memory/sample-cloud"
import { ChatFactsReads } from "./chat-card/adapters/chat-facts-reads"
import { sampleChatFacts } from "./chat-card/adapters/in-memory/sample-chat-facts"
import type { InstalledAppsGateway } from "./installed-apps/adapters/installed-apps-gateway"
import { sampleTools, sampleToolsAsk } from "./tools/adapters/sample-tools"
import type { ToolsSource } from "./tools/application/ports"
import { sampleCopies, sampleDatabases } from "./databases/adapters/sample-databases"
import type { DatabasesSource } from "./databases/application/ports"
import { sampleRequests } from "./requests/adapters/sample-requests"
import type { RequestsSource } from "./requests/application/ports"
import {
  sampleFoundServers,
  sampleServices,
} from "./services/adapters/in-memory/sample-services"
import type { ServicesSource } from "./services/application/ports"
import type { WorktreeSettingsGateway } from "./settings/adapters/worktree-settings-gateway"
import { sampleWorktrees } from "./settings/adapters/sample-worktrees"
import type { SimulatorsSource } from "./simulators/application/ports"
import {
  sampleMacFor,
  sampleSimulators,
} from "./simulators/adapters/in-memory/sample-simulators"
import type { MachineFoldersSource } from "./folder-picker/application/ports"
import { sampleMachineFolders } from "./folder-picker/adapters/in-memory/sample-machine-folders"
import { sampleInstalledApps } from "./installed-apps/adapters/sample-installed-apps"
import type {
  ChangesSource,
  SetupSource,
  WorkSource,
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
  readonly githubFeed: ConnectedFeed
  readonly decisions: DecisionSource
  readonly decisionInsights: DecisionInsightsSource
  readonly decisionsCall: DecisionsCallSource
  readonly changes: ChangesSource
  readonly work: WorkSource
  readonly setups: SetupSource
  readonly chatFacts: ChatFactsReads
  readonly artifacts: InMemoryArtifacts
  readonly terminals: TerminalSource
  readonly installedApps: InstalledAppsGateway
  readonly machineFolders: MachineFoldersSource
  readonly simulators: SimulatorsSource
  readonly services: ServicesSource
  readonly tools: ToolsSource
  readonly worktrees: WorktreeSettingsGateway
  readonly databases: DatabasesSource
  readonly requests: RequestsSource
  readonly cloud?: CloudSources
  readonly liveDocs?: LiveDocs
  readonly libraryFolders?: FolderSource
  readonly moves?: SampleChatPlaces
  readonly hearing?: Hearing
  readonly handovers?: NonNullable<WorkspaceDependencies["handovers"]>
}

export type SampleWorkspace = (timers: SampleTimers) => SampleParts

export const sampleWorkspace = sampleWorkspaceFor("")

export function sampleWorkspaceFor(search: string): SampleWorkspace {
  const scene = sampleCloudScene(search)
  const docs = sampleDocScene(search)
  const moves = sampleChatPlaces(search)
  const appProject = sampleAppProjectScene(search)
  const handed = sampleHandovers(search)
  const mac = sampleMacFor(search)
  const asked = new URLSearchParams(search)
  const says = asked.get("says")
  const isDeaf = asked.has("deaf")
  return (timers) => ({
    ...sampleParts(timers, scene, docs, moves, appProject, mac),
    ...(asked.get("beside") === "services" ? { services: withServers() } : {}),
    ...(asked.get("beside") === "servers" ? { services: withServers([]) } : {}),
    ...(asked.get("beside") === "database" ? { databases: sampleDatabases() } : {}),
    ...(asked.get("beside") === "copies" ? { databases: sampleCopies() } : {}),
    ...(asked.get("beside") === "tools"
      ? { tools: sampleTools({ [sampleAppProject]: sampleToolsAsk }) }
      : {}),
    ...(asked.get("beside") === "api" ? { requests: sampleRequests() } : {}),
    ...(handed ? { handovers: handed(timers) } : {}),
    ...(says === null ? {} : { hearing: sampleHearing({ says, isDeaf }) }),
  })
}

const withServers = (own?: readonly []) =>
  sampleServices(own, undefined, { "study-chat-1": sampleFoundServers })

function sampleParts(
  { now, elapsed, after }: SampleTimers,
  scene: ReturnType<typeof sampleCloudScene>,
  docs: ReturnType<typeof sampleDocScene>,
  moves: SampleChatPlaces | undefined,
  appProject: ReturnType<typeof sampleAppProjectScene>,
  mac: ReturnType<typeof sampleMacFor>,
): SampleParts {
  learnFixtureAgents()
  answerOutsideApp(sampleBrowserJournal(now))
  const trips = scene
    ? sampleTrips(scene.tripVersions, docs?.outline !== undefined)
    : undefined
  const artifacts = inMemoryArtifacts({
    seeds: [...(trips?.artifacts ?? []), ...sampleArtifactSeeds],
    now,
    digestOf: sampleArtifactDigest,
    folderOf: (artifact) => folders?.folderOf(artifact),
  })
  const folders: InMemoryFolders | undefined = scene
    ? sampleFolders({ now, after, weather: () => scene.weather }, artifacts)
    : undefined
  const plain = inMemorySource(
    { now, after },
    sampleWorkspaceIndex(now(), trips ?? appProject),
  )
  const source = moves?.moved(plain) ?? plain
  const changes = sampleChanges()
  return {
    source,
    ...(moves ? { moves } : {}),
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
      change: (channelId, next) => source.changeChannel(channelId, next),
      icons: { "desktop-app": nessaMark },
      branches: {
        "desktop-app": {
          items: ["main", "release", "fix/sign-in-after-a-long-sleep"],
          current: "main",
          whole: true,
        },
      },
      suggested: sampleStepAgents,
      owners: sampleOwners,
    }),
    issues: sampleIssues(now),
    githubFeed: sampleGithubFeed({ now, after, onAnswered: source.onAnswered }),
    decisions: sampleDecisions({ now, live: source.ownerDecisions }),
    decisionInsights: sampleDecisionInsights({
      now,
      answeredIn: { sessionId: sampleAnsweredSession, onFollowUp: source.onFollowUp },
    }),
    decisionsCall: sampleDecisionsCall({ after, elapsed }),
    changes,
    work: sampleWork(),
    setups: sampleSetup(),
    chatFacts: new ChatFactsReads(sampleChatFacts(changes, after), now),
    artifacts,
    ...(docs
      ? {
          liveDocs: sampleDocs(docs, {
            after,
            textOf: ({ artifactId }) => artifacts.text(artifactId),
            saveVersion: (key, text) => artifacts.publish(key, text, "person"),
          }),
        }
      : {}),
    terminals: inMemoryTerminals({ now }),
    machineFolders: sampleMachineFolders({ now: now() }),
    simulators: sampleSimulators({ after, mac }),
    services: sampleServices(),
    tools: sampleTools(),
    worktrees: sampleWorktrees(),
    databases: sampleDatabases([]),
    requests: sampleRequests([]),
    installedApps: sampleInstalledApps({
      installed: ["student-workspace", "lab-notes"],
      pinned: appProject?.pinned === false ? [] : ["student-workspace"],
      ...(appProject
        ? {
            projects: { "student-workspace": sampleAppProject },
            ownNewTab: appProject.ownNewTab,
          }
        : {}),
    }),
    ...(scene
      ? {
          cloud: sampleCloud(
            scene,
            { now, after },
            (from, to, { folderId, channelId }) => {
              const inside =
                folderId === undefined ? undefined : folders?.keep(to, folderId)
              artifacts.copy(
                from.artifactId,
                to.artifactId,
                inside?.channelId ?? channelId,
              )
            },
          ),
        }
      : {}),
    ...(folders ? { libraryFolders: folders } : {}),
  }
}
export { seedParkingMock } from "./issues/fixture/parking-mock"
