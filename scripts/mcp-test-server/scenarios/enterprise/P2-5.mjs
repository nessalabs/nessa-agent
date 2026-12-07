export const PHRASES = {
  enterpriseSmoke: "Enterprise smoke: one model call through the launch's provider",
  sandboxTurnToken:
    "Enterprise sandbox: one model call through the runner, then say the turn token",
  sandboxNextTurn:
    "Enterprise sandbox next turn: call the model, then say the turn token",
}

export const SAID = {
  enterpriseSmoke: "Enterprise smoke answered: ",
  sandboxTurnToken: "Enterprise sandbox answered:\n",
  sandboxNextTurn: "Enterprise sandbox next turn answered:\n",
}

export const SANDBOX_MODEL = "claude-fake-1"

export function turns() {
  return [
    {
      when: PHRASES.enterpriseSmoke,
      steps: [
        { do: "model", stream: true, save: "smoke" },
        { do: "credential", save: "token" },
        {
          do: "text",
          chunks: [
            SAID.enterpriseSmoke,
            "status=${smoke.status} provider=${smoke.providerRequestId} credential=${smoke.credential} token=${token}",
          ],
        },
        { do: "end" },
      ],
    },
    {
      when: PHRASES.sandboxTurnToken,
      steps: [
        { do: "model", model: SANDBOX_MODEL, keepErrors: true, save: "call" },
        { do: "credential", save: "token" },
        {
          do: "text",
          chunks: [
            SAID.sandboxTurnToken,
            "status=${call.status}\nprovider=${call.providerRequestId}\ntoken=${token}\n",
          ],
        },
        { do: "end" },
      ],
    },
    {
      when: PHRASES.sandboxNextTurn,
      steps: [
        { do: "model", model: SANDBOX_MODEL, keepErrors: true, save: "call" },
        { do: "credential", save: "token" },
        {
          do: "text",
          chunks: [
            SAID.sandboxNextTurn,
            "status=${call.status}\nprovider=${call.providerRequestId}\ntoken=${token}\n",
          ],
        },
        { do: "end" },
      ],
    },
  ]
}
