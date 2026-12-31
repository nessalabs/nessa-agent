import type { ChatSetup, SetupState } from "../../model/chat-setup"

type Failure = Extract<ChatSetup, { state: "failed" }>

export const askToLook = ({ commands, at }: Failure) =>
  `Nessa could not get this project ready: \`${commands[at] ?? ""}\` failed. Find out why and fix it.`

export function troubleWords({ trouble, commands, at }: Failure): string {
  const command = commands[at] ?? ""
  switch (trouble) {
    case "tool-missing":
      return `${command.split(" ")[0]} isn’t installed.`
    case "lock-file-old":
      return "The lock file is out of date."
    case "no-network":
      return "There was no network."
    case "disk-full":
      return "The disk is full."
    case "took-too-long":
      return "It took too long."
    case "nessa-stopped":
      return "Nessa stopped meanwhile."
    case "unknown":
      return `${command} failed.`
  }
}

export function refusedWords(refused: NonNullable<SetupState["refused"]>): string {
  switch (refused) {
    case "changed-meanwhile":
      return "This changed meanwhile."
    case "turned-off":
      return "This is turned off in Settings, Chat."
    case "not-taken":
      return "That didn’t reach Nessa. Try again."
  }
}
