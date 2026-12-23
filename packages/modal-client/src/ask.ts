export type StartAsk = {
  op: "start"
  name: string
  group: string
  index: number
  shape: string
  gpu: string | null
  region: string | null
  image: string
  ask: string
  until: number
  timeMs: number
  privateNetwork: boolean
}

export type RunAsk = {
  op: "run"
  id: string
  script: string
  input: string
  timeMs: number
  keep: number
}

export type Ask =
  { op: "list"; group: string | null } | StartAsk | { op: "stop"; ids: string[] } | RunAsk

export type Asked = Ask & {
  token: { id: string; secret: string }
}

export type MachineAnswer = {
  id: string
  state: string
  group: string
  index: string
  shape: string
  region: string | null
  ask: string
  until: string
}

export type Refused = {
  kind: "keyRefused" | "quota" | "noRoom" | "notFound" | "rejected" | "lost"
  detail: string
}
