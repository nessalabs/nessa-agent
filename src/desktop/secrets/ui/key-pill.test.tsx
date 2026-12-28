// @vitest-environment jsdom
import { chipForWord } from "@nessa-ui/react/chat-composer-chips"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it } from "vitest"
import { sampleSecretsGateway } from "../adapters/sample-secrets"
import { withKeyNames } from "../application/key-names"
import { withKeysNamed, withoutTheTellingLine } from "../model/named-text"
import { keyChip, WithKnownKeys } from "./key-pill"
import { SecretsProvider } from "./secrets-context"

const saved = (name: string) => ({ name, lastFour: "7Key", keptIn: "vault" as const })

it("[NAMEDSECRET-014|test|drawn-as-a-pill] a kept key's name is a pill, and the rest is text", async () => {
  const host = document.createElement("div")
  const root = createRoot(host)
  const text = "try $GROQ, not $PATH or ${GROQ}!"
  await act(async () =>
    root.render(
      <SecretsProvider value={sampleSecretsGateway([saved("GROQ")])}>
        <WithKnownKeys text={text} />
      </SecretsProvider>,
    ),
  )
  expect(
    [...host.querySelectorAll<HTMLElement>("[data-key-pill]")].map(
      (pill) => pill.dataset.keyPill,
    ),
  ).toEqual(["GROQ", "GROQ"])
  expect(host.textContent).toBe("try GROQ, not $PATH or GROQ!")
  act(() => root.unmount())
})

it("[NAMEDSECRET-014|test|known-names-only] follows what the gateway last answered", async () => {
  const gateway = withKeyNames(sampleSecretsGateway([saved("GROQ")]))
  const chip = (word: string) => {
    const shown = chipForWord([keyChip(gateway.names.snapshot())], word, false)
    return shown && [shown.label, shown.textValue]
  }
  expect(chip("$GROQ")).toBeNull()
  let heard = 0
  gateway.names.subscribe(() => (heard += 1))
  await gateway.list()
  expect(chip("$GROQ")).toEqual(["GROQ", "$GROQ"])
  expect(chip("$PATH")).toBeNull()
  await gateway.keep(
    { name: "NEW", value: "k".repeat(30), service: undefined },
    "memory",
    "chat",
  )
  expect(chip("$NEW")).toEqual(["NEW", "$NEW"])
  await gateway.forget("GROQ")
  expect(chip("$GROQ")).toBeNull()
  expect(heard).toBe(3)
})

it("[NAMEDSECRET-014|test|the-telling-line-is-not-shown] only the line this window wrote", () => {
  const one = withKeysNamed("use $ONE", [], ["ONE"])
  const shown = withoutTheTellingLine(withKeysNamed(one, [], ["ONE", "TWO"]))
  expect([...shown.names].sort()).toEqual(["ONE", "TWO"])
  expect(withoutTheTellingLine(one)).toEqual({
    text: "use $ONE",
    names: new Set(["ONE"]),
  })
  const own = "read this\n\n$ONE is a key kept by me."
  expect(withoutTheTellingLine(own)).toEqual({ text: own, names: new Set() })
})
