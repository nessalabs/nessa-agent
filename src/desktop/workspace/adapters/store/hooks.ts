import { useDispatch, useStore } from "react-redux"
import type { DesktopDispatch, DesktopStore } from "../../../store"

export const useWorkspaceDispatch = useDispatch.withTypes<DesktopDispatch>()
export { useWorkspaceSelector } from "./selector-paint"
export const useWorkspaceStore = useStore.withTypes<DesktopStore>()
