import assert from "node:assert/strict"
import { test } from "node:test"
import { JSDOM } from "jsdom"
import { css } from "./selectors.mjs"
import { projectChatWitness } from "./stress-project-chats.mjs"

function fixture(t) {
  const dom = new JSDOM(
    `<main>
      <div class="project-page" data-project="target">
        <div class="project-tabs">
          <div id="tab" role="tab" data-tab="chat:mine" aria-selected="true" aria-controls="sheet"></div>
        </div>
        <div id="sheet" class="project-tab-body" role="tabpanel" aria-labelledby="tab">
          <div class="project-chat">
            <article id="pane" data-pane-key="1" data-pane-focused>
              <button aria-label="Pane Actions"></button>
              <div id="transcript" class="workspace-transcript" data-transcript-view="detailed" data-top="1">
                <div class="workspace-message" data-role="user">
                  <div id="message" class="workspace-bubble">fixture message</div>
                </div>
              </div>
            </article>
          </div>
        </div>
      </div>
    </main>`,
    { runScripts: "outside-only" },
  )
  t.after(() => dom.window.close())
  const { document, HTMLElement, DOMRect } = dom.window
  dom.window.CSS = { escape: (value) => value }
  document.elementFromPoint = () =>
    document.querySelector("[data-covering]") ?? document.getElementById("message")
  HTMLElement.prototype.checkVisibility = function ({
    opacityProperty,
    visibilityProperty,
  }) {
    return (
      Boolean(this.getClientRects().length) &&
      (!opacityProperty || !this.closest('[style*="opacity: 0"]')) &&
      (!visibilityProperty || dom.window.getComputedStyle(this).visibility === "visible")
    )
  }
  HTMLElement.prototype.getBoundingClientRect = function () {
    return new DOMRect(
      0,
      Number(this.dataset.top ?? 0),
      100,
      Number(this.dataset.height ?? 20),
    )
  }
  HTMLElement.prototype.getClientRects = function () {
    return this.isConnected && !this.closest("[hidden]")
      ? [this.getBoundingClientRect()]
      : []
  }
  const witness = dom.window.eval(`(${projectChatWitness})`)
  return {
    at: (selector) => document.querySelector(selector),
    read: (captured) =>
      witness({
        projectSelector: '.project-page[data-project="target"]',
        openedTab: "chat:mine",
        said: "fixture message",
        css,
        captured,
      }),
  }
}

test("a selected tab and focused pane are not ready until their live transcript mounts", (t) => {
  const { at, read } = fixture(t)
  const transcript = at("#transcript")
  transcript.remove()
  assert.equal(read(), false)
  transcript.removeAttribute("data-transcript-view")
  transcript.setAttribute("data-read-only", "")
  at("#pane").append(transcript)
  assert.equal(read(), false)
  transcript.removeAttribute("data-read-only")
  transcript.setAttribute("data-transcript-view", "detailed")
  assert.equal(read().failures.length, 0)
})

test("a foreign, ambiguously linked, or unfocused transcript cannot witness the selected tab", (t) => {
  const { at, read } = fixture(t)
  const tab = at("#tab")
  const sheet = at("#sheet")
  const pane = at("#pane")
  const duplicate = sheet.cloneNode(true)
  for (const [element, name, wrong] of [
    [tab, "data-tab", "chat:theirs"],
    [tab, "aria-controls", "other-sheet"],
    [sheet, "aria-labelledby", "other-tab"],
    [pane, "data-pane-focused", null],
  ]) {
    const correct = element.getAttribute(name)
    if (wrong === null) element.removeAttribute(name)
    else element.setAttribute(name, wrong)
    assert.equal(read(), false, name)
    element.setAttribute(name, correct)
  }
  sheet.after(duplicate)
  assert.equal(read(), false)
  duplicate.remove()
  const foreign = sheet.ownerDocument.createElement("div")
  for (const id of ["tab", "sheet"]) {
    foreign.id = id
    at("main").prepend(foreign)
    assert.equal(read(), false, id)
    foreign.remove()
  }
  assert.equal(read().failures.length, 0)
})

test("a missing, hidden, covered, or duplicate message cannot supply transcript readiness", (t) => {
  const { at, read } = fixture(t)
  const { transcript } = read()
  const exposed = () => read(transcript)
  const message = at("#message")
  message.textContent = "some other conversation's message"
  assert.equal(exposed(), false)
  message.textContent = "fixture message"
  message.style.visibility = "hidden"
  assert.equal(exposed(), false)
  message.style.visibility = ""
  at("main").setAttribute("inert", "")
  assert.equal(exposed(), false)
  at("main").removeAttribute("inert")
  at("main").setAttribute("aria-hidden", "true")
  assert.equal(exposed(), false)
  at("main").removeAttribute("aria-hidden")
  const duplicate = message.cloneNode(true)
  message.after(duplicate)
  assert.equal(exposed(), false)
  duplicate.remove()
  assert.equal(exposed(), true)
})

test("confirmation waits for the same transcript even after its geometry was sampled", (t) => {
  const { at, read } = fixture(t)
  const { transcript, failures } = read()
  assert.equal(failures.length, 0)
  const message = at("#message")
  const row = message.parentElement
  message.remove()
  assert.equal(read(transcript), false)
  row.append(message)
  transcript.style.opacity = "0"
  assert.equal(read(transcript), false)
  transcript.style.opacity = ""
  at("main").setAttribute("data-covering", "")
  assert.equal(read(transcript), false)
  at("main").removeAttribute("data-covering")
  assert.equal(read(transcript), true)
  transcript.replaceWith(transcript.cloneNode(true))
  assert.equal(read(transcript), false)
})

test("the first mounted geometry is retained independently of later visibility or repairs", (t) => {
  const { at, read } = fixture(t)
  const transcript = at("#transcript")
  const pane = at("#pane")
  transcript.remove()
  assert.equal(read(), false)
  transcript.style.visibility = "hidden"
  transcript.dataset.height = "0"
  transcript.dataset.top = "49"
  pane.append(transcript)
  const bad = read()
  assert.equal(bad.failures.length, 2)
  assert.match(bad.failures[0], /box collapsed to 100 × 0 px/)
  assert.match(bad.failures[1], /starts 49 px below/)
  transcript.dataset.height = "20"
  transcript.dataset.top = "1"
  transcript.style.visibility = ""
  assert.equal(read(bad.transcript), true)
  assert.equal(read().failures.length, 0)
  assert.match(bad.failures[1], /starts 49 px below/)
})
