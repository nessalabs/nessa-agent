const pressesOrCloses: readonly string[] = ["Escape", "Enter", " "]

let keyed = false
let moving = false

if (typeof window !== "undefined") {
  window.addEventListener(
    "keydown",
    ({ key, metaKey, ctrlKey, altKey }) => {
      keyed = true
      moving = !(metaKey || ctrlKey || altKey || pressesOrCloses.includes(key))
    },
    true,
  )
  window.addEventListener("pointerdown", () => (keyed = false), true)
}

export const lastInputWasKey = () => keyed

export const lastKeyCouldMoveFocus = () => keyed && moving
