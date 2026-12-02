import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { composerControls } from "../lib/selectors.mjs"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { existsSync, renameSync } from "node:fs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import {
  INSTANCE,
  dock,
  expectShown,
  pageText,
  prompt,
  shows,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "restores",
  default: 1,
  what: "restored conversations opened in the window: one shows its saved history, and one whose source is gone refuses a send and keeps the draft",
  after: 10,
  make: (knobs) =>
    Array.from({ length: knobs.restores }, (_, slot) => ({ kind: "restore", slot })),
}

/**
 * restore: a restored conversation is opened and shows its saved record;
 * another, whose source file is moved aside, refuses Send and
 * keeps the draft
 */
export default async function restoreStep(run, step, failures) {
  const manifest = run.stack.restore
  const loaded = manifest?.loaded?.[step.slot]
  const missing = manifest?.missing?.[step.slot]
  const source = manifest?.source
  if (!loaded || !missing || !source)
    throw new Error("the stress restore was not prepared")
  if (!existsSync(source))
    failures.push(`the restored source ${source} is not there to load`)
  // Both restored conversations start archived, so followers do not fetch
  // them before this step. Listing the loaded one is setup. The window
  // opens it while the source is still there, and the client reads the
  // result only after that.
  const prepare = await connectClient(run.stack.gateway, INSTANCE, "panel")
  let listed = false
  try {
    const result = await prepare.conversation.unarchive(loaded.id)
    listed = result.applied === true
    if (!listed) failures.push("the restored conversation was already listed")
  } catch (error) {
    failures.push(`the restored conversation could not be listed: ${error.message}`)
  } finally {
    prepare.close()
  }
  if (listed) {
    await openStressConversation(run.page, loaded.id, loaded.title)
    // The list preview is "restored-history". This sentence is only the turn.
    if (!(await shows(run.page, "restored turn text", 15_000))) {
      failures.push(
        `the restored history was not shown: ${JSON.stringify((await pageText(run.page)).slice(0, 500))}`,
      )
    }
    const panel = await connectClient(run.stack.gateway, INSTANCE, "panel")
    try {
      const view = await panel.conversation.read(loaded.id)
      const said = (view.messages ?? [])
        .map((turn) => `${turn.status ?? ""} ${turn.userText ?? ""}`)
        .join("\n")
      if (!said.includes("restored turn text"))
        failures.push(
          `the gateway view did not load the restored history: ${JSON.stringify(said)}`,
        )
    } catch (error) {
      failures.push(`the gateway could not read the restored history: ${error.message}`)
    } finally {
      panel.close()
    }
  }
  const hidden = `${source}.aside`
  renameSync(source, hidden)
  let revealed = false
  try {
    const listing = await connectClient(run.stack.gateway, INSTANCE, "panel")
    try {
      const result = await listing.conversation.unarchive(missing.id)
      revealed = result.applied === true
      if (!revealed)
        failures.push("the conversation whose source is gone was already listed")
    } catch (error) {
      failures.push(
        `the conversation whose source is gone could not be listed: ${error.message}`,
      )
    } finally {
      listing.close()
    }
    if (revealed) {
      await openStressConversation(run.page, missing.id, missing.title)
      const text = prompt(run, STRESS.restore, step, " missing")
      const box = dock(run.page).locator("textarea")
      await box.fill(text)
      await dock(run.page)
        .getByRole(...composerControls.send)
        .click({ timeout: 10_000 })
      await expectShown(run.page, "no longer at its source", failures)
      // The desktop keeps a refused send as the unsent message, which is the
      // draft: the words stay on screen, in the field or beside the refusal.
      const kept = await waitFor(
        async () =>
          (await box.inputValue()) === text || (await pageText(run.page)).includes(text),
        10_000,
      )
      if (!kept) {
        failures.push(
          `a send whose restored source is gone did not keep the draft: ${JSON.stringify(await box.inputValue())} ${JSON.stringify((await pageText(run.page)).slice(0, 500))}`,
        )
      }
    }
  } finally {
    if (revealed) {
      const listing = await connectClient(run.stack.gateway, INSTANCE, "panel")
      try {
        await listing.conversation.archive(missing.id)
      } catch (error) {
        failures.push(
          `the conversation whose source is gone stayed listed: ${error.message}`,
        )
      } finally {
        listing.close()
      }
    }
    if (existsSync(hidden)) renameSync(hidden, source)
  }
  await openStressConversation(run.page, run.main.id, run.main.title)
}
