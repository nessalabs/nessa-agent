import type { Feature, State } from "@nessalabs/lightbox"
import { useEffect, useState } from "react"
import { Provider } from "react-redux"
import { loadWorkspace, openSession } from "../../adapters/store/commands"
import type { SetupSource } from "../../application/ports"
import type { ChatSetup, SetupAnswer } from "../../model/chat-setup"
import { fakeSource, settle, testStore } from "../../testing"
import { SetupProvider } from "../chrome/setup-source"
import { SetupCard } from "./setup-card"

const sessionId = "c"
const commands = ["pnpm install --frozen-lockfile"]

function Card({ source }: { source: SetupSource }) {
  const [store, setStore] = useState<ReturnType<typeof testStore>>()
  useEffect(() => {
    let gone = false
    void (async () => {
      const made = testStore(fakeSource())
      await made.dispatch(loadWorkspace())
      made.dispatch(openSession({ sessionId }))
      await settle()
      if (!gone) setStore(made)
    })()
    return () => {
      gone = true
    }
  }, [])
  if (!store) return null
  return (
    <Provider store={store}>
      <SetupProvider source={source}>
        <SetupCard sessionId={sessionId} />
      </SetupProvider>
    </Provider>
  )
}

async function shown(canvas: HTMLElement, selector: string): Promise<HTMLElement> {
  for (let tries = 0; tries < 100; tries++) {
    const found = canvas.querySelector<HTMLElement>(selector)
    if (found) return found
    await new Promise((resolve) => setTimeout(resolve, 20))
  }
  throw new Error(`${selector} never appeared`)
}

function state(
  setup: ChatSetup,
  { press, answer = "done" }: { press?: string; answer?: SetupAnswer } = {},
): State {
  const source: SetupSource = { read: async () => setup, step: async () => answer }
  return {
    render: () => <Card source={source} />,
    play: async ({ canvas }) => {
      await shown(canvas, `[data-chat-setup="${setup.state}"]`)
      if (press) (await shown(canvas, press)).click()
    },
  }
}

const failed = {
  state: "failed",
  commands,
  at: 0,
  trouble: "lock-file-old",
  said: 'ERR_PNPM_OUTDATED_LOCKFILE  Cannot install with "frozen-lockfile" because pnpm-lock.yaml is not up to date with package.json',
} as const satisfies ChatSetup

export default {
  title: "Transcript/Setup card",
  widths: [320, 480, 720],
  tags: ["setup"],
} satisfies Feature

export const Asks = state({ state: "asks", commands })
export const AsksForSeveral = state({
  state: "asks",
  commands: [...commands, "uv sync --frozen", "bundle install"],
})
export const ChangedMeanwhile = state(
  { state: "asks", commands },
  { press: ".publish-ask-answers button:last-child", answer: "changed-meanwhile" },
)
export const Running = state({ state: "running", commands })
export const Failed = state(failed)
export const FailedWithItsLog = state(failed, { press: ".setup-more" })
export const FailedForALongCommand = state({
  ...failed,
  trouble: "unknown",
  commands: [`./scripts/${"a-very-long-folder-name/".repeat(6)}prepare.sh`],
  said: "",
})
