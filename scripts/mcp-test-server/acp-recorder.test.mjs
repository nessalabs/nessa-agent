import assert from "node:assert/strict"
import test from "node:test"

import { launchRecord } from "./acp-recorder.mjs"

test("a launch line keeps argv and names but never a secret's value", () => {
  const line = JSON.parse(
    launchRecord(["node", "agent.mjs"], {
      PATH: "/bin",
      ANTHROPIC_API_KEY: "sk-real",
      CLAUDE_CODE_OAUTH_TOKEN: "oauth",
      HOME: "/home/x",
    }),
  )
  assert.deepEqual(line, {
    direction: "launch",
    argv: ["node", "agent.mjs"],
    environment: {
      ANTHROPIC_API_KEY: "<secret>",
      CLAUDE_CODE_OAUTH_TOKEN: "<secret>",
      HOME: "/home/x",
      PATH: "/bin",
    },
  })
})
