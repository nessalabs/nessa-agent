#!/usr/bin/env node
/**
 * `acp-recorder.mjs`, logging also how the agent was started.
 *
 *   node acp-launch-recorder.mjs <marker> <command> [args...]
 *
 * The log is a file of this process's own beside the existing file
 * `<marker>` (`<marker>-<start ms>-<pid>.jsonl`, so a launcher that checks
 * every path it is given sees a file), and its first line is
 * `{"direction":"launch","argv":[...],"environment":{...}}`, with the value
 * of every variable whose name says it holds a secret replaced by `<secret>`.
 */
import { main } from "./acp-recorder.mjs"

main(process.argv.slice(2), { launch: true })
