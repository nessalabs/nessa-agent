import { lazyCode } from "../../../../lazy/lazy-code"

export const serverPortsCode = lazyCode("App connection", () => import("./server-ports"))
