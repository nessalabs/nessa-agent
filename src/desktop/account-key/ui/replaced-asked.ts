import { createContext } from "react"

type Ends = (version: number | undefined) => void

export const ReplacedAsked = createContext<() => Ends>(() => () => {})
