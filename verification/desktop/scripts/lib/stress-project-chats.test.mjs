import assert from "node:assert/strict"
import { test } from "node:test"
import { JSDOM } from "jsdom"
import { css } from "./selectors.mjs"
import { readProjectChatLayout } from "./stress-project-chats.mjs"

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
  HTMLElement.prototype.checkVisibility = function ({ opacityProperty }) {
    return !opacityProperty || !this.closest('[style*="opacity: 0"]')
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
  const readLayout = dom.window.eval(`(${readProjectChatLayout})`)
  return {
    at: (selector) => document.querySelector(selector),
    read: () =>
      readLayout({
        projectSelector: '.project-page[data-project="target"]',
        openedTab: "chat:mine",
        said: "fixture message",
        css,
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
  const message = at("#message")
  message.textContent = "some other conversation's message"
  assert.equal(read(), false)
  message.textContent = "fixture message"
  message.style.visibility = "hidden"
  assert.equal(read(), false)
  message.style.visibility = ""
  at("main").setAttribute("inert", "")
  assert.equal(read(), false)
  at("main").removeAttribute("inert")
  const duplicate = message.cloneNode(true)
  message.after(duplicate)
  assert.equal(read(), false)
  duplicate.remove()
  assert.ok(read())
})

test("a good layout still waits while the fixture message is unpainted or covered", (t) => {
  const { at, read } = fixture(t)
  const transcript = at("#transcript")
  transcript.style.opacity = "0"
  assert.equal(read(), false)
  transcript.style.opacity = ""
  at("main").setAttribute("data-covering", "")
  assert.equal(read(), false)
  at("main").removeAttribute("data-covering")
  assert.equal(read().failures.length, 0)
})

test("bad geometry is returned even if it prevents the fixture message from painting", (t) => {
  const { at, read } = fixture(t)
  const transcript = at("#transcript")
  at("main").setAttribute("data-covering", "")
  transcript.dataset.height = "0"
  transcript.dataset.top = "49"
  const bad = read()
  assert.equal(bad.failures.length, 2)
  assert.match(bad.failures[0], /box collapsed to 100 × 0 px/)
  assert.match(bad.failures[1], /starts 49 px below/)
  transcript.dataset.height = "20"
  transcript.dataset.top = "1"
  assert.equal(read(), false)
  at("main").removeAttribute("data-covering")
  assert.equal(read().failures.length, 0)
})
