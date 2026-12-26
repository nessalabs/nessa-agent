// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it, vi } from "vitest"
import { setComposerText } from "../../workspace/adapters/store/commands"
import { selectComposerDraft } from "../../workspace/adapters/store/selectors"
import { ready } from "../../workspace/testing"
import { sampleSecretsGateway } from "../adapters/sample-secrets"
import { SecretsProvider } from "./secrets-context"
import { useSecretStep } from "./use-secret-step"

const late = vi.hoisted(() => ({ arrive: () => {} }))

vi.mock("./secret-step-code", async () => {
  const parts = await import("./secret-step-parts")
  let arrived: typeof parts | undefined
  const coming = new Promise<typeof parts>((resolve) => {
    late.arrive = () => {
      arrived = parts
      resolve(parts)
    }
  })
  return { secretStepCode: { request: () => coming, loaded: () => arrived } }
})

it("[NAMEDSECRET-003|test|sent-before-the-check] a quote written on while it waits holds the message back", async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const { store } = await ready()
  const [same = "", changed = ""] = Object.keys(store.getState().workspace.sessions)
  const sent: string[] = []
  const press: Record<string, (() => void) | undefined> = {}
  function Chat({ sessionId, comment }: { sessionId: string; comment: string }) {
    const draft = selectComposerDraft(store.getState(), sessionId)
    press[sessionId] = useSecretStep({
      sessionId,
      draft,
      attached: [{ id: "quote", comment }],
      onSend: () => void sent.push(sessionId),
    }).onSend
    return null
  }
  for (const sessionId of [same, changed])
    store.dispatch(setComposerText({ sessionId, text: "hello" }))
  const gateway = sampleSecretsGateway()
  const root = createRoot(document.createElement("div"))
  const draw = (comment: string) =>
    act(async () =>
      root.render(
        <Provider store={store}>
          <SecretsProvider value={gateway}>
            <Chat sessionId={same} comment="why" />
            <Chat sessionId={changed} comment={comment} />
          </SecretsProvider>
        </Provider>,
      ),
    )
  await draw("why")
  press[same]?.()
  press[changed]?.()
  await draw("why not")
  await act(async () => late.arrive())
  expect(sent).toEqual([same])
  await act(async () => root.unmount())
})
