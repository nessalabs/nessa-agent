export const PHRASES = {
  teamConnector: "Team connector check: whoami on the team's own connector",
  teamPersonal: "Team personal check: report rows on the stack's own server",
}

export const SAID = {
  teamConnector: "Team connector answered for: ",
  teamPersonal: "Personal server total: ",
}

export const TEAM_CONNECTOR_NAME = "teamtools"

export function turns() {
  return [
    {
      when: PHRASES.teamConnector,
      steps: [
        {
          do: "tool",
          server: TEAM_CONNECTOR_NAME,
          tool: "whoami",
          arguments: {},
          save: "who",
        },
        { do: "text", chunks: [SAID.teamConnector, "${who.account}"] },
        { do: "end" },
      ],
    },
    {
      when: PHRASES.teamPersonal,
      steps: [
        {
          do: "tool",
          server: "mcptest",
          tool: "report_rows",
          arguments: {},
          save: "rows",
        },
        { do: "text", chunks: [SAID.teamPersonal, "${rows.total}"] },
        { do: "end" },
      ],
    },
  ]
}
