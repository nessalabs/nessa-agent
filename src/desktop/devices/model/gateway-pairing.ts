export function gatewayEnrollmentCommand(port: number, code: string): string {
  const params = JSON.stringify({ address: `GATEWAY_IP:${port}`, code }).replace(
    /[^\x20-\x26\x28-\x7e]/g,
    (unit) => `\\u${unit.charCodeAt(0).toString(16).padStart(4, "0")}`,
  )
  return `nessa call peerGateways.add --params '${params}'`
}
