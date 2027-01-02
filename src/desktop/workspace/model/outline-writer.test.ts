import { expect, it } from "vitest"
import type { ArtifactAuthor } from "./artifacts"
import { astra as model } from "../testing"
import { outlineWriter } from "./outline-writer"

const agent: ArtifactAuthor = { kind: "agent", person: "saurav" }
const person: ArtifactAuthor = { kind: "person", person: "saurav" }

const since = 100_000

it("[OUTLINE-003|test|every-case] names the agent only while the turn that wrote the newest version runs", () => {
  for (const running of [true, false] as const)
    for (const author of [agent, person, undefined])
      for (const recordedAt of [since - 5_000, since, since + 5_000]) {
        const newest = author && { author, recordedAt }
        const isWriting = running && author === agent && recordedAt >= since
        expect(
          outlineWriter(
            { ...(running ? { running } : {}), runningSinceOnGateway: since, model },
            newest,
          ),
          JSON.stringify({ running, author, recordedAt }),
        ).toBe(isWriting ? "Codex" : undefined)
      }
  expect(outlineWriter(undefined, { author: agent, recordedAt: since })).toBeUndefined()
})
