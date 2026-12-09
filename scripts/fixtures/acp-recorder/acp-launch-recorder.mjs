#!/usr/bin/env node
import { main } from "./acp-recorder.mjs"

main(process.argv.slice(2), { launch: true })
