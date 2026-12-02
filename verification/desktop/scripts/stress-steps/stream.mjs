import {
  SAYS,
  STREAM_HOLD_MS,
  STREAM_WORDS,
  STRESS,
  streamWord,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { keys } from "../lib/selectors.mjs"
import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import {
  expectShown,
  fold,
  pageText,
  prompt,
  send,
  settled,
  shows,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "streams",
  default: 1,
  what: "replies streamed in over 512 small chunks and over 16 KB: the newest words are drawn live, still after the sidebar closes and opens, and a fresh read holds every word, nothing left out",
  shuffled: 310,
}

export default async function streamStep(run, step, failures) {
  const text = prompt(run, STRESS.stream, step)
  // Every task the window runs for 50 ms or more while the reply streams.
  await run.page.evaluate(() => {
    window.__stressLongTasks = []
    window.__stressLongObserver?.disconnect()
    window.__stressLongObserver = new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) window.__stressLongTasks.push(entry.duration)
    })
    if (PerformanceObserver.supportedEntryTypes?.includes("longtask"))
      window.__stressLongObserver.observe({ type: "longtask" })
    else window.__stressLongTasks = null
  })
  const seen = await send(run, run.main.id, text, failures)
  const last = streamWord(STREAM_WORDS - 1).trim()
  // Live: the reply's newest words are drawn while the turn still runs,
  // though it streamed more chunks and text than a message keeps.
  if (!(await shows(run.page, last, STREAM_HOLD_MS + 20_000)))
    failures.push(`while streaming, the window never showed the newest words (${last})`)
  else if ((await pageText(run.page)).includes(fold(SAYS.streamEnd)))
    failures.push("the newest words were drawn only after the turn ended")
  const long = await run.page.evaluate(() => {
    window.__stressLongObserver?.disconnect()
    return window.__stressLongTasks
  })
  if (!long) console.log(`stream: long tasks are not measured in ${run.engine}`)
  else
    console.log(
      `stream: ${long.length} tasks of 50 ms or more while ${STREAM_WORDS} words streamed, longest ${Math.round(Math.max(0, ...long))} ms, ${Math.round(long.reduce((sum, each) => sum + each, 0))} ms in all`,
    )
  // The sidebar closed and opened again draws the same reply, not an
  // emptied one.
  await run.page.keyboard.press(keys.toggleSidebar)
  await sleep(400)
  await run.page.keyboard.press(keys.toggleSidebar)
  if (!(await shows(run.page, last, 10_000)))
    failures.push("after the sidebar closed and opened, the newest words are gone")
  let { turn } = await settled(run, run.main.id, seen, text, "completed", failures)
  await expectShown(run.page, SAYS.streamEnd, failures)
  const whole = `${SAYS.stream}${text}${Array.from({ length: STREAM_WORDS }, (_, index) =>
    streamWord(index),
  ).join("")} ${SAYS.streamEnd}`
  const reply = (view) => {
    const answer = view.messages.find((each) => each.executionId === turn?.executionId)
    return {
      answer,
      said: (answer?.parts ?? []).map((part) => part.text ?? "").join(""),
    }
  }
  // The main chat holds more than this reply, so its view may begin partway
  // through it: what it must hold is the reply's end, the newest words.
  const { said: newest } = reply(await run.client.conversation.read(run.main.id))
  if (!newest || !whole.endsWith(newest))
    failures.push(
      `the main chat's read reply does not end with its newest words: ${JSON.stringify(newest.slice(-40))}`,
    )
  // A chat of this reply alone holds all of it: a fresh read, checked as the
  // window checks a view, holds every word in order, joined into a few parts.
  const conversationId = randomUUID()
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  run.checked.push(conversationId)
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, text),
  )
  const alone = await settled(run, conversationId, new Set(), text, "completed", failures)
  turn = alone.turn
  const { answer, said } = reply(await run.client.conversation.read(conversationId))
  if (said !== whole)
    failures.push(
      `the read reply is ${said.length} of ${whole.length} bytes, ending ${JSON.stringify(said.slice(-40))}`,
    )
  if ((answer?.parts.length ?? 0) > 4)
    failures.push(`the reply is ${answer?.parts.length} parts, not joined`)
}
