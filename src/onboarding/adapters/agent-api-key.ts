import { saveAgentApiKey } from "../../host"
import type { AgentApiKeySink } from "../application/ports"

export const nativeAgentApiKeys: AgentApiKeySink = { save: saveAgentApiKey }
