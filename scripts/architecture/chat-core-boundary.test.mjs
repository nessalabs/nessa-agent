import assert from "node:assert/strict"
import test from "node:test"
import { chatCoreViolations } from "./chat-core-boundary.mjs"

const from = "src/chat-core/application/make-model-change.ts"

test("[CHATCORE-003|test|imports-neither-app] the core reaches its own parts and the client, and nothing of an app", () => {
  for (const item of ["../model/model-change", "./other", "@nessa/client/internal"])
    assert.deepEqual(chatCoreViolations(from, [item]), [], item)
  for (const item of [
    "../../conversation",
    "../../desktop/workspace/model/transcript",
    "../../panel/model/access",
    "../../agents/picker-models",
    "../../store",
    "react",
    "react-redux",
    "@reduxjs/toolkit",
    "@nessa-ui/react/button",
    "@tauri-apps/api/core",
  ])
    assert.equal(chatCoreViolations(from, [item]).length, 1, item)
  assert.deepEqual(chatCoreViolations("src/panel/ui/app.tsx", ["react"]), [])
})
