export const PHRASES = {
  enterpriseSmoke: "Enterprise smoke: one model call through the launch's provider",
}

export const SAID = {
  enterpriseSmoke: "Enterprise smoke answered: ",
}

export function turns() {
  return [
    {
      when: PHRASES.enterpriseSmoke,
      steps: [
        { do: "model", stream: true, save: "smoke" },
        {
          do: "text",
          chunks: [
            SAID.enterpriseSmoke,
            "status=${smoke.status} provider=${smoke.providerRequestId} credential=${credentials.modelCredential}",
          ],
        },
        { do: "end" },
      ],
    },
  ]
}
