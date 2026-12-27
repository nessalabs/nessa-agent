import { createContext, useContext, type ReactNode } from "react"
import type { SubagentSource } from "../../application/ports"

const SubagentsContext = createContext<SubagentSource | null>(null)

export function SubagentsProvider({
  source,
  children,
}: {
  source: SubagentSource
  children: ReactNode
}) {
  return <SubagentsContext.Provider value={source}>{children}</SubagentsContext.Provider>
}

export function useSubagentSource(): SubagentSource {
  const source = useContext(SubagentsContext)
  if (!source)
    throw new Error(
      "useSubagentSource needs a SubagentsProvider: the source comes from composition",
    )
  return source
}
