import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { composerControls } from "../lib/selectors.mjs"
import { join } from "node:path"
import { tinyPng } from "../../../../scripts/conversation-smoke/tiny-png.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  dock,
  ended,
  escapeRegExp,
  prompt,
  send,
  settled,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "attaches",
  default: 1,
  what: "a file and an image picked and sent with text, then a file sent from a whitespace draft that clears on admission",
  shuffled: 660,
}

/**
 * attach: a text file and an image are picked with the composer's
 * Attach button: the file shows by its name, the image as its
 * picture; sent with the message, the conversation holds the
 * image as an image and the file as an upload under its name,
 * the agent is handed the image and finds the file's bytes in
 * its workspace, and the person's message draws both. The
 * window runs under the packaged app's connect-src, so a read
 * of the attachments' bytes the app would block fails here too
 */
export default async function attachStep(run, step, failures) {
  // Picked with the composer's Attach button, from the system's picker: a
  // file no model takes as an image, and an image.
  const notes = Buffer.from(`notes for step ${step.index}\n`)
  const pick = async () => {
    const attach = dock(run.page).getByRole(...composerControls.attachFiles)
    const [chooser] = await Promise.all([
      run.page.waitForEvent("filechooser", { timeout: 5000 }),
      attach.click(),
    ]).catch(() => [undefined])
    return chooser
  }
  const chooser = await pick()
  if (!chooser) {
    failures.push("the composer's Attach button opened no file picker")
    return
  }
  if (!chooser.isMultiple()) failures.push("the file picker takes one file, not many")
  await chooser.setFiles([
    { name: "notes.txt", mimeType: "text/plain", buffer: notes },
    { name: "picked.png", mimeType: "image/png", buffer: tinyPng },
  ])
  const tiles = dock(run.page).locator(composerControls.attachment)
  const fileTile = tiles.filter({ hasText: "notes.txt" })
  if (
    !(await waitFor(
      async () =>
        (await tiles.count()) === 2 &&
        (await fileTile.count()) === 1 &&
        (await fileTile.getAttribute("data-kind")) === "file" &&
        (await fileTile.locator("img").count()) === 0 &&
        (await tiles.locator("img").count()) === 1,
      5000,
    ))
  ) {
    failures.push(
      `the composer shows ${await tiles.count()} attachments, not notes.txt by its name and the image as its picture`,
    )
    return
  }
  if (run.evidence)
    await dock(run.page).screenshot({
      path: join(run.evidence, `attach-${run.engine}-${step.index}-composer.png`),
    })
  const text = prompt(run, STRESS.attach, step)
  const seen = await send(run, run.main.id, text, failures)
  if (!(await waitFor(async () => (await tiles.count()) === 0, 5000)))
    failures.push("the attachments stayed in the composer after Send")
  const { turn } = await settled(run, run.main.id, seen, text, "completed", failures)
  if (!turn) return
  // The conversation holds the image as an image and the file as an
  // original upload under its own name.
  const [image, ...moreImages] = turn.attachments ?? []
  const [upload, ...moreUploads] = turn.uploads ?? []
  if (!image || moreImages.length || image.mimeType !== "image/png")
    failures.push(
      `the attached turn carries ${JSON.stringify(turn.attachments ?? [])}, not one PNG`,
    )
  if (
    !upload ||
    moreUploads.length ||
    upload.name !== "notes.txt" ||
    upload.mimeType !== "text/plain" ||
    upload.size !== notes.length
  )
    failures.push(
      `the attached turn's uploads are ${JSON.stringify(turn.uploads ?? [])}, not notes.txt of ${notes.length} bytes`,
    )
  if (!image || !upload) return
  // The agent was handed the image, and found the file's very bytes where
  // its link points: the gateway placed it in the agent's workspace.
  const said = (turn.parts ?? []).map((part) => part.text ?? "").join("")
  // The link's name is the placed file's, `nessa-<digest>-notes.txt`, with
  // its punctuation escaped for the Markdown it is handed in.
  const placed = new RegExp(
    `^${escapeRegExp(`${SAYS.attach}${image.mimeType} ${image.size} bytes and `)}nessa\\\\?-[0-9a-f]{64}\\\\?-notes\\\\?\\.txt = ${escapeRegExp(JSON.stringify(notes.toString("utf8")))}${escapeRegExp(` for ${text}`)}$`,
  )
  if (!placed.test(said))
    failures.push(
      `the agent said ${JSON.stringify(said)}, not the image and notes.txt's bytes`,
    )
  // The window draws both on the person's message, read back from the
  // conversation once it holds the message, the file by its name.
  const bubble = run.page
    .locator('.workspace-message[data-role="user"]')
    .filter({ hasText: text })
  const held = bubble.locator('ul[aria-label="2 attachments"]:not([data-local-images])')
  if (
    !(await waitFor(
      async () =>
        (await held.locator("img").count()) === 1 &&
        (await held.filter({ hasText: "notes.txt" }).count()) === 1,
      10_000,
    ))
  )
    failures.push("the sent message does not show its image and notes.txt")
  else if (run.evidence)
    await bubble.screenshot({
      path: join(run.evidence, `attach-${run.engine}-${step.index}-sent.png`),
    })

  const fileOnly = await pick()
  if (!fileOnly) {
    failures.push("the attachment-only Send could not open the file picker")
    return
  }
  const name = `${STRESS.attachmentOnly}-${step.index}.txt`
  await fileOnly.setFiles({ name, mimeType: "text/plain", buffer: Buffer.from(name) })
  await tiles.getByText(name, { exact: true }).waitFor({ timeout: 5000 })
  const prior = await send(run, run.main.id, "   ", failures)
  const completed = await waitFor(async () => {
    const view = await run.client.conversation.read(run.main.id)
    const next = view.messages.filter(({ executionId }) => !prior.has(executionId))
    return next.length === 1 && ended(next[0]) ? next[0] : undefined
  }, 30_000)
  if (
    completed?.status !== "completed" ||
    completed.userText !== "" ||
    completed.uploads?.length !== 1 ||
    completed.uploads[0].name !== name
  )
    failures.push(
      `attachment-only turn: expected completed with ${name} and no text; got ${completed?.status ?? "no turn"} with ${JSON.stringify(completed?.uploads?.map(({ name }) => name))} and text ${JSON.stringify(completed?.userText)}`,
    )
  if ((await tiles.count()) !== 0)
    failures.push("the attachment-only Send left a file in the composer")
  const sourceFile = run.page
    .locator('ul[aria-label="1 attachment"]:not([data-local-images])')
    .getByText(name, { exact: true })
  const fileInTranscript = run.page
    .locator('.workspace-message[data-role="user"]')
    .filter({ has: sourceFile })
  if (!(await waitFor(async () => (await fileInTranscript.count()) === 1, 10_000)))
    failures.push(
      `the source-backed user message does not show the attachment-only file ${name}`,
    )
  else if (run.evidence)
    await fileInTranscript.screenshot({
      path: join(run.evidence, `attach-${run.engine}-${step.index}-file-only.png`),
    })
}
