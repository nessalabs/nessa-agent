import { waitFor } from "../../src/index.ts"

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf"
export const CONTROL = "\uE009"
export const ENTER = "\uE007"

const ANSWER_MS = 30_000

type ElementReference = { readonly [ELEMENT]: string }

export type NativePage = {
  read<T>(script: string, ...args: readonly unknown[]): Promise<T>
  until<T>(
    script: string,
    holds: (value: T) => boolean,
    what: string,
    ...args: readonly unknown[]
  ): Promise<T>
  click(selector: string, name?: string): Promise<void>
  type(selector: string, text: string): Promise<void>
  fill(selector: string, text: string): Promise<void>
  press(modifier: string, key: string): Promise<void>
  close(): Promise<void>
}

const FIND = `
  const [selector, name] = arguments;
  const said = (each) => (each.getAttribute("aria-label") ?? each.textContent ?? "").trim();
  return Array.from(document.querySelectorAll(selector)).find((each) =>
    each.checkVisibility() && !each.disabled && (name === null || said(each) === name)) ?? null;`

const TAKES_FOCUS = `
  const [field] = arguments;
  field.focus();
  return document.activeElement === field;`

class DriverRefusal extends Error {
  readonly code: string

  constructor(code: string, asked: string, answer: string) {
    super(`WebDriver refused ${asked}: ${answer}`)
    this.code = code
  }
}

const wasReplaced = (error: unknown) =>
  error instanceof DriverRefusal && error.code === "stale element reference"

export async function openNativePage(
  origin: string,
  binary: string,
  abort: AbortSignal,
): Promise<NativePage> {
  const ask = async <T>(
    method: "GET" | "POST" | "DELETE",
    path: string,
    body?: unknown,
    signal: AbortSignal = abort,
  ): Promise<T> => {
    const response = await fetch(`${origin}${path}`, {
      method,
      ...(body === undefined
        ? {}
        : {
            headers: { "content-type": "application/json" },
            body: JSON.stringify(body),
          }),
      signal: AbortSignal.any([signal, AbortSignal.timeout(ANSWER_MS)]),
    })
    const answer = (await response.json()) as { readonly value: T }
    if (!response.ok)
      throw new DriverRefusal(
        (answer.value as { readonly error?: string } | null)?.error ?? "",
        `${method} ${path}`,
        JSON.stringify(answer),
      )
    return answer.value
  }
  const { sessionId } = await ask<{ readonly sessionId: string }>("POST", "/session", {
    capabilities: {
      alwaysMatch: { "webkitgtk:browserOptions": { binary, args: [] } },
    },
  })
  const session = `/session/${sessionId}`
  const read = <T>(script: string, ...args: readonly unknown[]) =>
    ask<T>("POST", `${session}/execute/sync`, { script, args })
  const pathOf = (found: ElementReference) => `${session}/element/${found[ELEMENT]}`
  const onElement = (
    selector: string,
    name: string | null,
    act: (found: ElementReference) => Promise<boolean>,
    what: string,
  ) =>
    waitFor(
      async () => {
        const found = await read<ElementReference | null>(FIND, selector, name)
        if (found === null) return false
        try {
          return await act(found)
        } catch (error) {
          if (wasReplaced(error)) return false
          throw error
        }
      },
      (done) => done,
      abort,
      what,
    )
  const press = (selector: string, name: string | null, how: "click" | "clear") =>
    onElement(
      selector,
      name,
      async (found) => {
        await ask("POST", `${pathOf(found)}/${how}`, {})
        return true
      },
      `${selector}${name === null ? "" : ` named ${JSON.stringify(name)}`} to be usable`,
    )
  const type = async (selector: string, text: string) => {
    await onElement(
      selector,
      null,
      async (found) => {
        if (!(await read<boolean>(TAKES_FOCUS, found))) return false
        await ask("POST", `${pathOf(found)}/value`, { text })
        return true
      },
      `${selector} to take the keyboard`,
    )
  }
  return {
    read,
    until: (script, holds, what, ...args) =>
      waitFor(() => read(script, ...args), holds, abort, what),
    click: async (selector, name) => {
      await press(selector, name ?? null, "click")
    },
    type,
    fill: async (selector, text) => {
      await press(selector, null, "clear")
      await type(selector, text)
    },
    press: async (modifier, key) => {
      await ask("POST", `${session}/actions`, {
        actions: [
          {
            type: "key",
            id: "keyboard",
            actions: [
              { type: "keyDown", value: modifier },
              { type: "keyDown", value: key },
              { type: "keyUp", value: key },
              { type: "keyUp", value: modifier },
            ],
          },
        ],
      })
    },
    close: async () => {
      await ask("DELETE", session, undefined, AbortSignal.timeout(ANSWER_MS))
    },
  }
}
