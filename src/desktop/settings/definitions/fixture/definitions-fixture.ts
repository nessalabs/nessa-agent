import type {
  DefinitionFileAbout,
  DefinitionFound,
  DefinitionNumbers,
  DefinitionRuns,
  DefinitionTurn,
  DefinitionVersion,
} from "@nessa/client/internal"
import type { Changed, DefinitionsGateway, ToSave } from "../application/ports"
import { mainFile, refKey, type Ref, type Saved } from "../model/definition"
import { onComputer } from "../model/found"
import { bytesOf, halvesOf } from "../model/words"

type Files = Readonly<Record<string, string>>
interface Version {
  readonly about: DefinitionVersion
  readonly description: string
  readonly files: Files
  readonly bodyStart: number
  readonly runs?: DefinitionRuns
  readonly numbers?: DefinitionNumbers
}
interface Held {
  saved: Saved
  readonly versions: Version[]
}

export type Sample = "some" | "many" | "empty" | "failed"

const now = 1_700_086_400_000
const day = 86_400_000

const numbersOf = (
  version: number,
  turns: number,
  failed: number,
  stopped: number,
): DefinitionNumbers => ({
  version,
  turns,
  finished: turns - failed - stopped,
  failed,
  stopped,
  durationMs: turns * 96_000,
  turnsWithTokens: turns,
  inputTokens: turns * 24_000,
  outputTokens: turns * 4_400,
  toolCalls: turns * 9,
  toolFailures: turns,
  toolDenials: 0,
  turnsLoaded: Math.round(turns * 0.8),
  lastAtMs: now,
})

const reviewing = (steps: readonly string[]) =>
  `Review a change the way a careful colleague would.\n\n## How to work\n\n${steps
    .map((step) => `- ${step}`)
    .join(
      "\n",
    )}\n\n## What to write\n\n- One line for each problem, the worst first.\n- Leave formatting alone. A tool does that.\n`

const long = Array.from(
  { length: 40 },
  (_, at) =>
    `## Part ${at + 1}\n\nRead what is there before you add to it. Ask for the smallest access that does the job.\n\n- Say what went wrong and what the person can do next.\n- Keep one owner for each piece of data.\n\n### When it breaks\n\nTry it once with nothing in it and once with far too much.\n`,
).join("\n")

function versionOf(
  ref: Ref,
  version: number,
  what: {
    readonly note: string
    readonly description: string
    readonly body: string
    readonly files?: Files
    readonly runs?: DefinitionRuns
    readonly numbers?: DefinitionNumbers
    readonly savedAtMs?: number
  },
): Version {
  const header = `---\nname: ${ref.name}\ndescription: ${what.description}\n---\n\n`
  return {
    about: {
      version,
      digest: `${ref.name}:${version}`,
      savedBy: "you",
      note: what.note,
      savedAtMs: what.savedAtMs ?? now - (30 * day) / version,
    },
    description: what.description,
    files: { [mainFile(ref.kind)]: header + what.body, ...what.files },
    bodyStart: new TextEncoder().encode(header).length,
    ...(what.runs ? { runs: what.runs } : {}),
    ...(what.numbers ? { numbers: what.numbers } : {}),
  }
}

const listedModel = (modelId: string, displayName: string) => ({
  modelId,
  displayName,
  reasoning: { effortLevels: ["low", "medium", "high"], startLevels: [] },
  fastMode: false,
  maxContextWindowTokens: 200_000,
})

export const definitionsCatalog = {
  gatewayEpoch: "preview",
  snapshotId: 1,
  agents: [
    {
      agent: "claude",
      models: [
        listedModel("claude-opus-5-6", "Claude Opus 5.6"),
        listedModel("claude-sonnet-5-6", "Claude Sonnet 5.6"),
      ],
    },
    { agent: "codex", models: [listedModel("gpt-5.5-codex", "GPT-5.5 Codex")] },
  ],
}

const onOpus = (...skills: string[]): DefinitionRuns => ({
  agent: "claude",
  model: "claude-opus-5-6",
  effort: "medium",
  skills: skills.map((name) => ({ name })),
})

const steps = [
  "Read the tests of what changed, then the diff.",
  "Give file and line for each problem. No line, no finding.",
  "If nothing is wrong, say that in one line and stop.",
  "When a function changes, open every place that calls it.",
]

const own: readonly (readonly [
  Ref,
  number,
  readonly Parameters<typeof versionOf>[2][],
])[] = [
  [
    { kind: "agent", name: "release-manager" },
    2,
    [
      {
        note: "First version",
        description: "Prepares a release and asks before it publishes.",
        body: "You take a release from the last merged change to a published build.\n",
        runs: onOpus("write-release-notes"),
        numbers: numbersOf(1, 41, 14, 5),
      },
      {
        note: "Tries the installer before it asks",
        description:
          "Prepares a release: checks main, writes the notes, builds, and asks before it publishes.",
        body: "You take a release from the last merged change to a published build.\n\n## Every release\n\n- Check that main builds before you touch the version.\n- Open the built app once before you ask for a yes.\n",
        runs: onOpus(
          "write-release-notes",
          "review-pull-requests",
          "read-crash-logs",
          "plugin-handbook",
        ),
        numbers: numbersOf(2, 118, 7, 9),
      },
    ],
  ],
  [
    { kind: "agent", name: "bug-hunter" },
    1,
    [
      {
        note: "First version",
        description: "Finds the cause of a bug and proves it with a failing test.",
        body: "Find the cause before you change anything.\n",
        runs: { agent: "codex", model: "gpt-5.5-codex", skills: [] },
      },
    ],
  ],
  [
    { kind: "skill", name: "review-pull-requests" },
    3,
    steps.map((_, at) => ({
      note: ["First version", "Names file and line", "Says so when nothing is wrong", ""][
        at
      ],
      description: "Use when someone asks for a review of a pull request or a diff.",
      body: reviewing(steps.slice(0, at + 1)),
      ...(at > 1
        ? {
            files: {
              "examples/good-finding.md": "upload-queue.ts:48. The lock is released.\n",
            },
          }
        : {}),
      numbers: numbersOf(at + 1, [64, 118, 212, 6][at], [19, 21, 7, 1][at], 4),
    })),
  ],
  [
    { kind: "skill", name: "write-release-notes" },
    1,
    [
      {
        note: "First version",
        description: "Use when a release needs notes people can read.",
        body: "Write what changed for the person, not for the code.\n",
      },
    ],
  ],
  [
    { kind: "skill", name: "plugin-handbook" },
    1,
    [
      {
        note: "First version",
        description: "Use when building, checking or shipping a plugin.",
        body: long,
        files: {
          "guides/permissions.md": "# Permissions\n\nAsk for the smallest.\n",
          "scripts/check.sh": "#!/bin/sh\nset -e\npnpm check\n",
        },
        numbers: numbersOf(1, 40, 2, 1),
      },
    ],
  ],
  [
    { kind: "skill", name: "read-crash-logs" },
    1,
    [
      {
        note: "",
        description: "Use when an app crashed and there is a log.",
        body: "Start at the crashed thread.\n",
      },
    ],
  ],
]

const found: readonly DefinitionFound[] = [
  {
    id: "claude/agent/design-critic.md",
    kind: "agent",
    source: "claude",
    ready: {
      name: "design-critic",
      description:
        "Looks at a screen and says what feels off. Use it before a design is handed over, after a big change to a page, or when something looks wrong and nobody can say why. Give it a picture or an address.",
      standing: "new",
      latest: 0,
      archived: false,
      fields: [
        { field: "name", fate: "same" },
        { field: "tools", fate: "kept_aside" },
        { field: "color", fate: "kept_aside" },
      ],
      needs: [{ name: "check-contrast" }],
      leftOut: 0,
    },
  },
  {
    id: "claude/skill/check-contrast",
    kind: "skill",
    source: "claude",
    ready: {
      name: "check-contrast",
      description:
        "Use when text may be hard to read: on pictures, on glass, in dark mode, in disabled buttons and in charts. Measures each pair of colors and names the closest one that passes.",
      standing: "new",
      latest: 0,
      archived: false,
      fields: [],
      needs: [],
      leftOut: 2,
    },
  },
  {
    id: "codex/agent/test-writer.toml",
    kind: "agent",
    source: "codex",
    ready: {
      name: "test-writer",
      description: "Writes the test that fails first.",
      standing: "new",
      latest: 0,
      archived: false,
      fields: [],
      needs: [{ name: "a-skill-that-is-gone" }],
      leftOut: 0,
    },
  },
  {
    id: "shared/skill/read-crash-logs",
    kind: "skill",
    source: "shared",
    ready: {
      name: "read-crash-logs",
      description: "Use when an app crashed and there is a log.",
      standing: "changed",
      latest: 1,
      archived: false,
      fields: [],
      needs: [],
      leftOut: 0,
    },
  },
  {
    id: "claude/agent/old-notes.md",
    kind: "agent",
    source: "claude",
    problem: { file: "old-notes.md", field: "description", problem: "missing" },
  },
]

const manyFound: readonly DefinitionFound[] = Array.from({ length: 36 }, (_, at) => ({
  id: `${at < 24 ? "shared" : "claude"}/skill/found-${at + 1}`,
  kind: "skill",
  source: at < 24 ? "shared" : "claude",
  ...(at < 24 ? { origin: at < 16 ? "cloudflare/skills" : "clerk/skills" } : {}),
  ready: {
    name: at === 0 ? "a".repeat(64) : `found-${at + 1}`,
    description: `Use when part ${at + 1} of the work needs a second look. ${"It goes through every step and says what is missing. ".repeat(6)}`,
    standing: "new",
    latest: 0,
    archived: false,
    fields: [],
    needs: [],
    leftOut: 0,
  },
}))

const manyOf = (kind: Ref["kind"], count: number) =>
  Array.from({ length: count }, (_, at) => {
    const ref: Ref = {
      kind,
      name: `${["check", "write", "plan", "test", "read"][at % 5]}-${["news", "tables", "builds", "colors", "queries", "words", "pictures"][at % 7]}-${at + 1}`,
    }
    const version = {
      note: "First version",
      description: `Use when there is work of kind ${at + 1}.`,
      body: "Do it well.\n",
    }
    return [ref, 1, [version]] as const
  })

export function definitionsFixture(sample: Sample): DefinitionsGateway {
  const held = new Map<string, Held>()
  const hold = ([ref, inUse, versions]: (typeof own)[number]) => {
    const all = versions.map((each, at) => versionOf(ref, at + 1, each))
    const used = all[inUse - 1]
    held.set(refKey(ref), {
      versions: all,
      saved: {
        ...ref,
        description: used.description,
        inUse,
        latest: all.length,
        archived: false,
        changedAtMs: all[all.length - 1].about.savedAtMs,
        turns: all.reduce((sum, { numbers }) => sum + (numbers?.turns ?? 0), 0),
        ...(used.runs ? { runs: used.runs } : {}),
      },
    })
  }
  if (sample === "some" || sample === "many") own.forEach(hold)
  if (sample === "many") [...manyOf("agent", 14), ...manyOf("skill", 130)].forEach(hold)
  let onTheComputer =
    sample === "empty" ? [] : sample === "many" ? [...found, ...manyFound] : [...found]

  const one = (ref: Ref): Held => {
    const item = held.get(refKey(ref))
    if (!item) throw new Error(`No sample ${refKey(ref)}`)
    return item
  }
  const changed = (ref: Ref, patch: Partial<Saved>): Changed => {
    const item = one(ref)
    item.saved = { ...item.saved, ...patch }
    const { latest, inUse, archived } = item.saved
    return { ok: true, now: { version: latest, latest, inUse, archived } }
  }
  const textOf = (before: string, part: ToSave["files"][number]) =>
    part.text === undefined
      ? before
      : halvesOf(before, part.keepStart ?? 0).header +
        part.text +
        halvesOf(before, bytesOf(before) - (part.keepEnd ?? 0)).body
  const save = (ref: Ref, what: ToSave): Changed => {
    if (held.get(refKey(ref))?.saved.archived)
      return { ok: false, why: "definition_archived" }
    if ((held.get(refKey(ref))?.saved.latest ?? 0) !== what.ifLatest)
      return { ok: false, why: "definition_changed" }
    const base = held.get(refKey(ref))?.versions[(what.baseVersion ?? 0) - 1]
    const main = mainFile(ref.kind)
    const files = Object.fromEntries(
      what.files.map((file) => [file.path, textOf(base?.files[file.path] ?? "", file)]),
    )
    const body = files[main].replace(/^---\n[\s\S]*?\n---\n\n?/, "")
    const { [main]: _, ...others } = files
    const runs = what.runs ?? base?.runs
    const version = versionOf(ref, what.ifLatest + 1, {
      note: what.note,
      description: what.description ?? base?.description ?? "",
      body,
      files: others,
      savedAtMs: now,
      ...(runs ? { runs } : {}),
    })
    if (!held.has(refKey(ref))) {
      hold([ref, 1, [{ note: what.note, description: "", body }]])
      one(ref).versions.length = 0
    }
    one(ref).versions.push(version)
    return changed(ref, {
      latest: version.about.version,
      changedAtMs: now,
      ...(version.about.version === 1 ? { description: version.description } : {}),
    })
  }

  return {
    async list(kind) {
      if (sample === "failed") throw new Error("No answer")
      return [...held.values()]
        .map(({ saved }) => saved)
        .filter((each) => each.kind === kind)
    },
    async get(ref, version) {
      const { saved, versions } = one(ref)
      const { about, description, files, bodyStart, runs } = versions[version - 1]
      const abouts: DefinitionFileAbout[] = Object.entries(files).map(([path, text]) => ({
        path,
        bytes: text.length,
        digest: `${path}:${text}`,
      }))
      return {
        latest: saved.latest,
        inUse: saved.inUse,
        archived: saved.archived,
        files: abouts,
        version: about,
        description,
        bodyStart,
        ...(runs ? { runs } : {}),
      }
    },
    text: async (ref, version, path) => one(ref).versions[version - 1].files[path],
    versions: async (ref) => ({
      items: one(ref)
        .versions.map(({ about }) => about)
        .reverse(),
      more: false,
    }),
    numbers: async (ref) =>
      one(ref)
        .versions.flatMap(({ numbers }) => numbers ?? [])
        .reverse(),
    async turns(ref) {
      const count = Math.min(12, one(ref).saved.turns)
      const turn = (at: number): DefinitionTurn => ({
        number: count - at,
        version: one(ref).saved.inUse,
        sessionId: at % 4 === 3 ? "gone" : "11111111-1111-4111-8111-111111111111",
        turnId: `turn-${at}`,
        outcome: at === 2 ? "failed" : at === 5 ? "stopped" : "finished",
        ...(at === 2 ? { error: "provider_overloaded" } : {}),
        endedAtMs: now - at * 3_600_000,
        durationMs: 60_000 + at * 7_000,
        toolCalls: 4,
        toolFailures: 0,
        toolDenials: 0,
        loads: 1,
      })
      return { items: Array.from({ length: count }, (_, at) => turn(at)), more: false }
    },
    found: async () => onComputer(onTheComputer, sample === "many" ? ["codex"] : []),
    save: async (ref, what) => save(ref, what),
    async use(ref, version) {
      const { description, runs } = one(ref).versions[version - 1]
      return changed(ref, { inUse: version, description, ...(runs ? { runs } : {}) })
    },
    putAway: async (ref, archived) => changed(ref, { archived }),
    draw: async (ref, look) => changed(ref, { look }),
    async add(item) {
      const { name, kind, id, ready } = item
      const saved = await save(
        { kind, name },
        {
          files: [{ path: mainFile(kind), text: "It came from this computer.\n" }],
          note: "",
          ifLatest: ready.latest,
          description: ready.description,
        },
      )
      if (saved.ok) onTheComputer = onTheComputer.filter((each) => each.id !== id)
      return saved
    },
  }
}
