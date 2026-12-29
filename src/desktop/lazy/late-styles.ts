import type { Plugin } from "vite"

const HELPER = "\0vite/preload-helper.js"

const STEPS = [
  {
    from: /\blink\.href = dep;/,
    to: 'link.href = dep; if (isCss) link.media = "not all";',
  },
  {
    from: /\blink\.addEventListener\("load", res\);/,
    to: 'link.addEventListener("load", () => { link.sheet.media.mediaText = "all"; res(); });',
  },
] as const

export function holdLateStyles(helper: string): string {
  return STEPS.reduce((code, { from, to }) => {
    if (!from.test(code))
      throw new Error(`Vite's preload helper no longer has ${from.source}`)
    return code.replace(from, to)
  }, helper)
}

export function lateStyles(): Plugin {
  return {
    name: "nessa-late-styles",
    apply: "build",
    transform(code, id) {
      if (id !== HELPER) return
      return { code: holdLateStyles(code), map: null }
    },
  }
}
