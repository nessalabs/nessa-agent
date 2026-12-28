import { createContext, useContext, useState, type ReactNode } from "react"
import type { SubagentSource } from "../../application/ports"
import {
  createSubagentSelection,
  type SubagentSelection,
} from "../../application/selection"

const SubagentsContext = createContext<SubagentSource | null>(null)
const SubagentSelectionContext = createContext<SubagentSelection>(
  createSubagentSelection(),
)

export function SubagentsProvider({
  source,
  selection,
  children,
}: {
  source: SubagentSource
  selection?: SubagentSelection
  children: ReactNode
}) {
  const [owned] = useState(() => selection ?? createSubagentSelection())
  return (
    <SubagentsContext.Provider value={source}>
      <SubagentSelectionContext.Provider value={selection ?? owned}>
        {children}
      </SubagentSelectionContext.Provider>
    </SubagentsContext.Provider>
  )
}

export function useSubagentSource(): SubagentSource {
  const source = useContext(SubagentsContext)
  if (!source)
    throw new Error(
      "useSubagentSource needs a SubagentsProvider: the source comes from composition",
    )
  return source
}

export function useSubagentSelection(): SubagentSelection {
  return useContext(SubagentSelectionContext)
}
