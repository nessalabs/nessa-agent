import type { AgentsListDetailsResult } from "@nessa/client/internal"
import { beforeEach } from "vitest"
import { learnAgents } from "../onboarding/model/onboarding"
import described from "../../protocol/defaults/agents-described.json"

const learn = () => learnAgents(described as AgentsListDetailsResult)

learn()
beforeEach(learn)
