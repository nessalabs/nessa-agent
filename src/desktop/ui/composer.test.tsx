// @vitest-environment jsdom
import { listedModels } from "../../test/listed-models"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { Composer, type ComposerImages } from "./composer"

let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
})

afterEach(() => host.remove())

const press = (control: HTMLElement | null | undefined, key = "Enter") =>
  act(async () => {
    control?.focus()
    control?.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }))
  })
const moreButton = () => host.querySelector<HTMLButtonElement>(".desktop-composer-more")
const menuItems = () => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')]

it("does not measure an empty draft, closes its page, and still measures nonempty drafts", async () => {
  const root = createRoot(host)
  const changes: boolean[] = []
  const sheet = document.createElement("style")
  sheet.textContent = ".desktop-composer textarea { line-height: 24px; padding: 0; }"
  document.head.append(sheet)
  const before = Object.getOwnPropertyDescriptor(
    HTMLTextAreaElement.prototype,
    "scrollHeight",
  )
  let reads = 0
  Object.defineProperty(HTMLTextAreaElement.prototype, "scrollHeight", {
    configurable: true,
    get() {
      reads++
      return 8 * 24
    },
  })
  const render = (page: boolean, text: string) =>
    act(async () =>
      root.render(
        <Composer
          page={page}
          onPageChange={(next) => changes.push(next)}
          text={text}
          onTextChange={() => {}}
          placeholder={"A wrapping placeholder ".repeat(20)}
          model={undefined}
          models={listedModels()}
          onModelChange={() => {}}
        />,
      ),
    )
  try {
    await render(false, "")
    expect(reads).toBe(0)
    expect(changes).toEqual([])
    await render(true, "")
    expect(reads).toBe(0)
    expect(changes).toEqual([false])
    await render(false, Array.from({ length: 8 }, () => "draft line").join("\n"))
    expect(reads).toBeGreaterThan(0)
    expect(changes).toEqual([false, true])
  } finally {
    await act(async () => root.unmount())
    sheet.remove()
    if (before)
      Object.defineProperty(HTMLTextAreaElement.prototype, "scrollHeight", before)
    else Reflect.deleteProperty(HTMLTextAreaElement.prototype, "scrollHeight")
  }
})

it("sends on a press of Return, and nothing on its repeats", async () => {
  const sent: string[] = []
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Composer
        page={false}
        onPageChange={() => {}}
        onSend={(text) => sent.push(text)}
        text="ship it"
        onTextChange={() => {}}
        model={undefined}
        models={listedModels()}
        onModelChange={() => {}}
      />,
    ),
  )
  const field = host.querySelector("textarea")
  if (!field) throw new Error("no textarea")
  const enter = (repeat: boolean) =>
    act(async () => {
      field.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "Enter",
          code: "Enter",
          repeat,
          bubbles: true,
          cancelable: true,
        }),
      )
    })
  await enter(true)
  expect(sent).toEqual([])
  await enter(false)
  expect(sent).toEqual(["ship it"])
  await act(async () => root.unmount())
})

it("[COMPPILL-003|unit|word-confirmed] does not send on the Return that confirms an input method's word", async () => {
  const sent: string[] = []
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Composer
        page={false}
        onSend={(text) => sent.push(text)}
        text="日本"
        onTextChange={() => {}}
        model={undefined}
        models={listedModels()}
      />,
    ),
  )
  const field = host.querySelector("textarea")
  const press = (keyCode: number) =>
    act(async () => {
      field?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Enter", keyCode, bubbles: true }),
      )
    })
  await press(229)
  expect(sent).toEqual([])
  await press(13)
  expect(sent).toEqual(["日本"])
  await act(async () => root.unmount())
})

it("offers a paste of images to its owner, shows each as a tile it can take off, and sends images alone", async () => {
  const pasted: File[][] = []
  const removed: string[] = []
  const sent: string[] = []
  const root = createRoot(host)
  const render = (images: ComposerImages["images"]) =>
    act(async () =>
      root.render(
        <Composer
          page={false}
          onPageChange={() => {}}
          onSend={(text) => sent.push(text)}
          text=""
          onTextChange={() => {}}
          model={undefined}
          models={listedModels()}
          onModelChange={() => {}}
          images={{
            images,
            onPaste: (files) => pasted.push(files),
            onRemove: (id) => removed.push(id),
          }}
        />,
      ),
    )
  await render([])
  const field = host.querySelector("textarea")
  const send = host.querySelector<HTMLButtonElement>('button[aria-label="Send"]')
  if (!field || !send) throw new Error("no composer")
  expect(send.disabled).toBe(true)
  const shot = new File([new Uint8Array([1])], "image.png", { type: "image/png" })
  const paste = new Event("paste", { bubbles: true, cancelable: true })
  Object.defineProperty(paste, "clipboardData", {
    value: { getData: () => "", files: [shot], items: [] },
  })
  await act(async () => {
    field.dispatchEvent(paste)
  })
  expect(pasted).toEqual([[shot]])
  expect(paste.defaultPrevented).toBe(true)
  await render([
    {
      id: "i",
      kind: "image",
      name: "image.png",
      mimeType: "image/png",
      size: 1,
      url: "blob:shot",
    },
  ])
  expect(host.querySelector(".desktop-composer-images img")?.getAttribute("src")).toBe(
    "blob:shot",
  )
  expect(send.disabled).toBe(false)
  await act(async () => send.click())
  expect(sent).toEqual([""])
  await act(async () =>
    host
      .querySelector<HTMLButtonElement>('button[aria-label="Remove image.png"]')
      ?.click(),
  )
  expect(removed).toEqual(["i"])
  await act(async () => root.unmount())
})

it("offers files picked with Attach to its owner, and shows a file by its name, not a picture", async () => {
  const picked: File[][] = []
  const root = createRoot(host)
  const render = (images: ComposerImages["images"]) =>
    act(async () =>
      root.render(
        <Composer
          page={false}
          onPageChange={() => {}}
          onSend={() => {}}
          text=""
          onTextChange={() => {}}
          model={undefined}
          models={listedModels()}
          onModelChange={() => {}}
          images={{ images, onPaste: (files) => picked.push(files), onRemove: () => {} }}
        />,
      ),
    )
  await render([])
  const input = host.querySelector<HTMLInputElement>('input[type="file"]')
  if (!input) throw new Error("no file input")
  expect(input.multiple).toBe(true)
  let opened = 0
  input.addEventListener("click", () => opened++)
  await press(moreButton())
  await act(async () => menuItems()[0]?.click())
  expect(opened).toBe(1)
  const pdf = new File(["%PDF"], "plan.pdf", { type: "application/pdf" })
  Object.defineProperty(input, "files", { value: [pdf], configurable: true })
  await act(async () => {
    input.dispatchEvent(new Event("change", { bubbles: true }))
  })
  expect(picked).toEqual([[pdf]])
  await render([
    {
      id: "f",
      kind: "file",
      name: "plan.pdf",
      mimeType: "application/pdf",
      size: 4,
      url: "blob:pdf",
    },
  ])
  const tile = host.querySelector('.desktop-composer-image[data-kind="file"]')
  expect(tile?.textContent).toContain("plan.pdf")
  expect(tile?.querySelector("img")).toBeNull()
  await act(async () => root.unmount())
})

it("offers no Attach without an owner for attachments", async () => {
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Composer
        layout="line"
        page={false}
        onPageChange={() => {}}
        text=""
        onTextChange={() => {}}
        model={undefined}
        models={listedModels()}
      />,
    ),
  )
  await press(moreButton())
  expect(menuItems()).toEqual([])
  expect(document.querySelectorAll('[role="menuitemradio"]')).toHaveLength(3)
  await act(async () => root.unmount())
})

it("leaves a paste of text to the field", async () => {
  const pasted: File[][] = []
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Composer
        page={false}
        onPageChange={() => {}}
        text=""
        onTextChange={() => {}}
        model={undefined}
        models={listedModels()}
        onModelChange={() => {}}
        images={{
          images: [],
          onPaste: (files) => pasted.push(files),
          onRemove: () => {},
        }}
      />,
    ),
  )
  const field = host.querySelector("textarea")
  if (!field) throw new Error("no textarea")
  const paste = new Event("paste", { bubbles: true, cancelable: true })
  Object.defineProperty(paste, "clipboardData", {
    value: { getData: () => "cells", files: [new File(["x"], "cells.png")], items: [] },
  })
  await act(async () => {
    field.dispatchEvent(paste)
  })
  expect(pasted).toEqual([])
  expect(paste.defaultPrevented).toBe(false)
  await act(async () => root.unmount())
})

it("shows Stop in place of Send while given one, and holds it while a stop is asked", async () => {
  let stops = 0
  const root = createRoot(host)
  const render = (stopping: boolean) =>
    act(async () =>
      root.render(
        <Composer
          page={false}
          onPageChange={() => {}}
          onSend={() => {}}
          onStop={{ stop: () => stops++, stopping }}
          text=""
          onTextChange={() => {}}
          model={undefined}
          models={listedModels()}
          onModelChange={() => {}}
        />,
      ),
    )
  await render(false)
  const button = () => host.querySelector<HTMLButtonElement>(".desktop-send")
  expect(host.querySelector('[aria-label="Send"]')).toBeNull()
  expect(button()?.getAttribute("aria-label")).toBe("Stop")
  expect(button()?.type).toBe("button")
  await act(async () => button()?.click())
  expect(stops).toBe(1)
  await render(true)
  expect(button()?.disabled).toBe(true)
  await act(async () => root.unmount())
})

it("[SENDFAIL-003|unit|too-long-kept] says on Stop why the draft cannot be sent, and Return leaves it", async () => {
  const sent: string[] = []
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Composer
        page={false}
        onSend={(text) => sent.push(text)}
        unsendable={{ tone: "warning", text: "Too long" }}
        onStop={{ stop: () => {} }}
        text="ship it"
        onTextChange={() => {}}
        model={undefined}
        models={listedModels()}
      />,
    ),
  )
  const stop = host.querySelector<HTMLButtonElement>("[aria-label='Stop']")
  expect(stop?.disabled).toBe(false)
  expect(stop?.dataset.tooltip).toBe("Too long")
  expect(stop?.dataset.attention).toBe("warning")
  await act(async () => {
    host
      .querySelector("textarea")
      ?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
  expect(sent).toEqual([])
  await act(async () => root.unmount())
})

it("shows the model it is given, and only that", async () => {
  const root = createRoot(host)
  const render = (model: { provider: string; modelId: string } | undefined) =>
    act(async () =>
      root.render(
        <Composer
          page={false}
          onPageChange={() => {}}
          text=""
          onTextChange={() => {}}
          model={model}
          models={listedModels()}
          onModelChange={() => {}}
        />,
      ),
    )
  const shown = () =>
    host.querySelector(".desktop-chip-model")?.getAttribute("aria-label") ?? ""
  await render({ provider: "anthropic", modelId: "claude-opus-5" })
  expect(shown()).toContain("Claude Opus 5")
  await render({ provider: "openai", modelId: "gpt-6-astra" })
  expect(shown()).toContain("GPT-6 Astra")
  await render({ provider: "openai", modelId: "not-in-the-catalogue" })
  expect(host.querySelector(".desktop-chip-model")?.textContent).toContain("Choose model")
  await act(async () => root.unmount())
})

it("offers Fast and the levels only where the catalogue records them for the model", async () => {
  const root = createRoot(host)
  const render = (modelId: string) =>
    act(async () =>
      root.render(
        <Composer
          page={false}
          onPageChange={() => {}}
          text=""
          onTextChange={() => {}}
          model={{ provider: "anthropic", modelId }}
          models={listedModels()}
          onModelChange={() => {}}
        />,
      ),
    )
  const chip = () => host.querySelector<HTMLButtonElement>(".desktop-chip-model")
  const fast = () =>
    document.querySelector<HTMLButtonElement>(
      '[data-slot="model-level-picker-foot"] [aria-pressed]',
    )
  const shown = () => chip()?.getAttribute("aria-label")
  await render("claude-opus-5")
  expect(shown()).toBe("Change model, currently Claude Opus 5, Medium")
  await act(async () => chip()?.click())
  expect(fast()?.disabled).toBe(false)
  await act(async () => fast()?.click())
  expect(fast()?.getAttribute("aria-pressed")).toBe("true")
  expect(shown()).toBe("Change model, currently Claude Opus 5, Medium, Fast")
  await render("claude-sonnet-5")
  expect(fast()?.disabled).toBe(true)
  expect(shown()).toBe("Change model, currently Claude Sonnet 5, Medium")
  await render("claude-haiku-4-5-20251001")
  expect(shown()).toBe("Change model, currently Claude Haiku 4.5")
  await render("claude-opus-5")
  expect(shown()).toBe("Change model, currently Claude Opus 5, Medium, Fast")
  await act(async () => root.unmount())
})

it("chooses a model from every model, which closes the picker, and keeps the level across models", async () => {
  const root = createRoot(host)
  const picks: { provider: string; modelId: string }[] = []
  let model = { provider: "anthropic", modelId: "claude-opus-5" }
  const render = () =>
    act(async () =>
      root.render(
        <Composer
          page={false}
          onPageChange={() => {}}
          text=""
          onTextChange={() => {}}
          model={model}
          models={listedModels()}
          onModelChange={(next) => {
            picks.push(next)
            model = next
          }}
        />,
      ),
    )
  await render()
  const chip = () => host.querySelector<HTMLButtonElement>(".desktop-chip-model")
  const dialog = () => document.querySelector('[data-slot="model-level-picker"]')
  const row = (id: string) =>
    document.querySelector<HTMLElement>(
      `[data-slot="model-level-picker-row"][data-model="${id}"]`,
    )
  const pick = async (tab: string, id: string) => {
    await act(async () => chip()?.click())
    await act(async () =>
      document
        .querySelector<HTMLButtonElement>('[data-slot="model-level-picker-all"]')
        ?.click(),
    )
    await act(async () =>
      document.querySelector<HTMLButtonElement>(`[data-tab="${tab}"]`)?.click(),
    )
    await act(async () => row(id)?.click())
    await render()
  }
  const said = () => chip()?.getAttribute("aria-label")
  try {
    await act(async () => chip()?.click())
    expect(dialog()).not.toBeNull()
    await press(document.querySelector<HTMLElement>('[role="slider"]'), "ArrowRight")
    expect(said()).toBe("Change model, currently Claude Opus 5, High")
    expect(dialog()).not.toBeNull()
    await act(async () => chip()?.click())
    await pick("anthropic", "claude-sonnet-5")
    expect(picks).toEqual([{ provider: "anthropic", modelId: "claude-sonnet-5" }])
    expect(dialog()).toBeNull()
    expect(said()).toBe("Change model, currently Claude Sonnet 5, High")
    await pick("openai", "gpt-5.6-sol")
    expect(said()).toBe("Change model, currently GPT-5.6 Sol, High")
    expect(picks.at(-1)).toEqual({ provider: "openai", modelId: "gpt-5.6-sol" })
  } finally {
    await act(async () => root.unmount())
  }
})

it.each([
  ["below", false],
  ["line", true],
  ["rows", true],
] as const)(
  "[COMPOSER-002|component|one-prop-places-the-controls] places the model and access for the %s layout",
  async (layout, inside) => {
    const root = createRoot(host)
    await act(async () =>
      root.render(
        <Composer
          layout={layout}
          page={false}
          text=""
          onTextChange={() => {}}
          model={undefined}
          models={listedModels()}
          onModelChange={() => {}}
          access={{ value: "auto-approval", onChange: () => {} }}
        />,
      ),
    )
    try {
      const form = host.querySelector<HTMLElement>("form.desktop-composer")
      const strip = host.querySelector(".desktop-composer-strip")
      expect(form?.dataset.shape).toBe(layout === "rows" ? "rows" : "line")
      expect(form?.querySelector(".desktop-chip-model") !== null).toBe(inside)
      expect(moreButton() !== null).toBe(inside)
      expect(strip !== null).toBe(!inside)
      expect(strip?.querySelector(".desktop-composer-access")?.textContent).toBe(
        inside ? undefined : "Auto approval",
      )
      expect(host.querySelectorAll(".desktop-chip-model")).toHaveLength(1)
    } finally {
      await act(async () => root.unmount())
    }
  },
)

it.each([
  [90, "rows"],
  [240, "line"],
] as const)(
  "[COMPOSER-002|component|narrow-field] an empty field %d px wide is drawn as %s",
  async (width, shape) => {
    const clientWidth = vi
      .spyOn(HTMLElement.prototype, "clientWidth", "get")
      .mockReturnValue(width)
    const root = createRoot(host)
    await act(async () =>
      root.render(
        <Composer
          page={false}
          text=""
          onTextChange={() => {}}
          model={undefined}
          models={listedModels()}
          onModelChange={() => {}}
        />,
      ),
    )
    try {
      expect(
        host.querySelector<HTMLElement>("form.desktop-composer")?.dataset.shape,
      ).toBe(shape)
    } finally {
      await act(async () => root.unmount())
      clientWidth.mockRestore()
    }
  },
)

it("starts a voice call from +, and says one is on instead of starting another", async () => {
  let started = 0
  const root = createRoot(host)
  const render = (active: boolean) =>
    act(async () =>
      root.render(
        <Composer
          page={false}
          text=""
          onTextChange={() => {}}
          model={undefined}
          models={listedModels()}
          voice={{ active, start: () => started++ }}
        />,
      ),
    )
  try {
    await render(false)
    await press(moreButton())
    expect(menuItems().map((item) => item.textContent)).toEqual(["Start a voice call"])
    await act(async () => menuItems()[0]?.click())
    expect(started).toBe(1)
    await render(true)
    await press(moreButton())
    expect(menuItems()[0]?.textContent).toBe("In a voice call")
    expect(menuItems()[0]?.hasAttribute("data-disabled")).toBe(true)
  } finally {
    await act(async () => root.unmount())
  }
})

it("marks itself empty until anything is typed or attached, and its circle takes focus", async () => {
  const root = createRoot(host)
  const render = (text: string, images: ComposerImages["images"] = []) =>
    act(async () =>
      root.render(
        <Composer
          page={false}
          onPageChange={() => {}}
          text={text}
          onTextChange={() => {}}
          model={{ provider: "anthropic", modelId: "claude-opus-5" }}
          models={listedModels()}
          onModelChange={() => {}}
          images={{ images, onPaste: () => {}, onRemove: () => {} }}
        />,
      ),
    )
  try {
    await render("")
    const form = host.querySelector("form.desktop-composer")
    expect(form?.hasAttribute("data-empty")).toBe(true)
    const wake = host.querySelector<HTMLButtonElement>(".desktop-composer-wake")
    expect(wake?.getAttribute("aria-label")).toBe("Write a message")
    expect(wake?.querySelector(".desktop-provider-mark")).not.toBeNull()
    await act(async () => wake?.click())
    expect(document.activeElement).toBe(wake)
    await render("  ")
    expect(form?.hasAttribute("data-empty")).toBe(false)
    await render("draft")
    expect(form?.hasAttribute("data-empty")).toBe(false)
    await render("", [
      {
        id: "a",
        kind: "file",
        name: "notes.txt",
        mimeType: "text/plain",
        size: 1,
        url: "blob:notes",
      },
    ])
    expect(form?.hasAttribute("data-empty")).toBe(false)
  } finally {
    await act(async () => root.unmount())
  }
})

it("says nothing of its own: every note is its control's tooltip, and the form holds only the draft and its row", async () => {
  const root = createRoot(host)
  const warning = (text: string) => ({ tone: "warning" as const, text })
  await act(async () =>
    root.render(
      <Composer
        layout="line"
        page={false}
        onPageChange={() => {}}
        onSend={() => {}}
        text="a draft"
        onTextChange={() => {}}
        model={undefined}
        models={listedModels()}
        onModelChange={() => {}}
        modelNote={warning("Model didn’t change. Choose again to try.")}
        access={{
          value: "ask-approval",
          onChange: () => {},
          note: warning("This model doesn’t offer that access."),
        }}
        images={{
          images: [],
          onPaste: () => {},
          onRemove: () => {},
          note: warning("An image can be 5 MiB at most."),
        }}
      />,
    ),
  )
  const form = host.querySelector(".desktop-composer")
  if (!form) throw new Error("no composer")
  expect([...form.children].map((child) => child.className)).toEqual([
    "desktop-composer-body",
    "desktop-composer-row",
    "desktop-composer-wake",
  ])
  expect(form.querySelector('[role="status"], [role="alert"], [aria-live]')).toBeNull()
  const said = (selector: string) => {
    const control = form.querySelector(selector)
    return [
      control?.getAttribute("data-tooltip"),
      control?.getAttribute("data-attention"),
    ]
  }
  expect(said(".desktop-composer-more")).toEqual([
    "An image can be 5 MiB at most.\nThis model doesn’t offer that access.",
    "warning",
  ])
  expect(said(".desktop-composer-wake")).toEqual([
    "Model didn’t change. Choose again to try.",
    "warning",
  ])
  const picker = form.querySelector(".desktop-chip-model")?.closest(".desktop-tip-anchor")
  expect([
    picker?.getAttribute("data-tooltip"),
    picker?.getAttribute("data-attention"),
  ]).toEqual(["Model didn’t change. Choose again to try.", "warning"])
  await act(async () => root.unmount())
})
