import type { ReactNode } from "react"
import { CodeBlockProvider } from "@nessa-ui/react/code-block"
import { useColorSchemeInEffect } from "../adapters/color-scheme-preference"

export function ColorSchemeCodeBlocks({ children }: { children: ReactNode }) {
  return <CodeBlockProvider mode={useColorSchemeInEffect()}>{children}</CodeBlockProvider>
}
