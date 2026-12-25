let keyed = false

if (typeof window !== "undefined") {
  window.addEventListener("keydown", () => (keyed = true), true)
  window.addEventListener("pointerdown", () => (keyed = false), true)
}

export const lastInputWasKey = () => keyed
