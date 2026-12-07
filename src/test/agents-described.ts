import type { AgentsDescribeResult } from "@nessa/client"
import { beforeEach } from "vitest"
import { learnAgents } from "../onboarding/model/onboarding"
import described from "./agents-described.json"

const learn = () => learnAgents(described as AgentsDescribeResult)

learn()
beforeEach(learn)
