import mono from "@fontsource-variable/geist-mono/files/geist-mono-latin-wght-normal.woff2?inline"
import sans from "@fontsource-variable/geist/files/geist-latin-wght-normal.woff2?inline"

const face = (family: string, data: string) =>
  `@font-face{font-family:"${family}";font-style:normal;font-weight:100 900;src:url("${data}") format("woff2")}`

export const appPageFonts =
  face("Geist Variable", sans) + face("Geist Mono Variable", mono)
