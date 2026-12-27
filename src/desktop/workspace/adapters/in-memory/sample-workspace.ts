/**
 * The in-memory source's sample index: sections, channels, sessions
 * and their conversations, dated relative to `now` so they always read as
 * recent. Only `in-memory-source.ts` reads this; nothing else in the window
 * knows it exists.
 */
import type {
  Channel,
  WorkspaceIndex,
  Section,
  SessionSummary,
} from "../../model/workspace-index"
import type { Activity, Message, Transcript } from "../../model/transcript"
import type { ChatProfile } from "../../model/team-chat-profile"
import type { SampleSession } from "./sample-content"
import { labsSamples } from "./sample-labs"
import { starredSamples } from "./sample-starred"
import { sampleAsks, sampleQuestions } from "./sample-asks"
import { artifactsSample, dashboardSample } from "./sample-artifacts"

const minute = 60_000
const samples = [artifactsSample, dashboardSample, ...starredSamples, ...labsSamples]

const sections: Section[] = [
  { id: "starred", name: "Starred" },
  { id: "labs", name: "Nessa Labs" },
  { id: "personal", name: "Personal" },
]

export interface MoreSample {
  readonly channels: readonly Channel[]
  readonly samples: readonly SampleSession[]
}

const nothingMore: MoreSample = { channels: [], samples: [] }

const channel = (
  id: string,
  sectionId: string,
  topic: string,
  isPrivate = false,
): Channel => ({ id, name: id, sectionId, topic, private: isPrivate })

const channels: Channel[] = [
  channel("desktop-app", "starred", "The Tauri desktop window: shell, home, composer"),
  channel("release", "starred", "Cutting, signing and shipping builds", true),
  channel("gateway", "labs", "nessa-gateway and the ACP harness"),
  channel("sdk", "labs", "nessa-sdk: models, lifecycle, public API"),
  channel("design-system", "labs", "nessa_ui components and tokens"),
  channel("onboarding", "labs", "First run and agent detection"),
  {
    ...channel("brand-site", "labs", "The team's marketing site"),
    owner: { kind: "group", id: "design" },
  },
  channel("reading-list", "personal", "Papers and posts worth the time"),
  channel("home-lab", "personal", "The NAS, the Pi, and backups"),
  channel("writing", "personal", "Drafts and notes"),
  channel("dotfiles", "personal", "Shell, editor and machine setup"),
]

export const sampleProfiles: ChatProfile[] = [
  {
    id: "pf_reviewer",
    name: "Reviewer",
    agent: "claude",
    model: "claude-opus-5",
    access: "ask",
  },
  {
    id: "pf_builder",
    name: "Builder",
    agent: "codex",
    model: "gpt-5.6-terra",
    access: "auto",
  },
]

/** The sample workspace as it stands at `now`: its index, and every conversation. */
export function sampleWorkspace(
  now: number,
  more: MoreSample = nothingMore,
): {
  index: WorkspaceIndex
  transcripts: Map<string, Transcript>
} {
  const ago = (minutes: number) => now - minutes * minute
  const all = [...more.samples, ...samples]
  const sessions: SessionSummary[] = all.map((sample) => ({
    id: sample.id,
    channelId: sample.channelId,
    title: sample.title,
    model: sample.model,
    // A chat whose agent asked the person waits on them.
    status:
      sampleAsks[sample.id] || sampleQuestions[sample.id]
        ? "needs-you"
        : (sample.status ?? "idle"),
    startedAt: ago(sample.started ?? sample.messages[0]?.[1] ?? sample.updated),
    updatedAt: ago(sample.updated),
    preview: sample.preview,
    ...(sample.now === undefined ? {} : { now: sample.now }),
    ...(sampleAsks[sample.id] ? { ask: sampleAsks[sample.id] } : {}),
    ...(sampleQuestions[sample.id] ? { questions: [sampleQuestions[sample.id]] } : {}),
    pinned: sample.pinned ?? false,
    unread: sample.unread ?? false,
    revision: 1,
  }))
  const transcripts = new Map(
    all.map((sample): [string, Transcript] => {
      const messages: Message[] = sample.messages.map(
        ([role, minutes, parts, asked], index) =>
          role === "note"
            ? {
                id: `${sample.id}-${index + 1}`,
                role,
                at: ago(minutes),
                parts: [],
                note: {
                  id: `${sample.id}-note-${index + 1}`,
                  text: parts
                    .map((part) => (part.kind === "text" ? part.text : ""))
                    .join(""),
                  author: { kind: "owner", surface: "desktop" },
                  deliveryState: "recorded",
                },
              }
            : {
                id: `${sample.id}-${index + 1}`,
                role,
                at: ago(minutes),
                turn: index,
                parts,
                ...asked,
              },
      )
      const activity: Activity | null = sample.activity
        ? { label: sample.activity[0], since: now - sample.activity[1] * 1000 }
        : null
      return [
        sample.id,
        {
          sessionId: sample.id,
          messages,
          activity,
          approvals: sample.approval ? [sample.approval] : [],
          ...(sampleQuestions[sample.id]
            ? { questions: [sampleQuestions[sample.id]] }
            : {}),
          revision: 1,
          ...(sample.runtime ? { runtime: sample.runtime } : {}),
          ...(sample.lease ? { lease: sample.lease } : {}),
          ...(sample.companions ? { companions: sample.companions } : {}),
          ...(sample.published ? { published: sample.published } : {}),
        },
      ]
    }),
  )
  return {
    index: { sections, channels: [...more.channels, ...channels], sessions },
    transcripts,
  }
}
