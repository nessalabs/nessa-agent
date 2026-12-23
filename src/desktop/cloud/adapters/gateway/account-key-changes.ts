import type { AccountKeyApi } from "@nessa/client"
import type { AccountKeyChange } from "../../model/account-key"

export function send(
  api: AccountKeyApi,
  requestId: string,
  change: AccountKeyChange,
): Promise<unknown> {
  switch (change.kind) {
    case "create":
      return api.create({ requestId })
    case "ask_devices":
      return api.requestApproval({ requestId })
    case "confirm":
      return api.confirmRequest({
        requestId,
        approvalId: change.requestId,
        number: change.number,
      })
    case "stop_asking":
      return api.cancelRequest({ requestId })
    case "use_recovery_code":
      return api.recover({ requestId, recoveryCode: change.code })
    case "accept_replaced":
      return api.acceptReplaced({ requestId, version: change.version })
    case "replace_code":
      return api.replaceCode({
        requestId,
        ...(change.old === "lost" ? {} : { code: change.old.typed }),
      })
    case "approve":
      return api.approve({
        requestId,
        approvalId: change.requestId,
        number: change.number,
      })
    case "turn_away":
      return api.deny({ requestId, approvalId: change.requestId })
    case "remove_device":
      return api.removeDevice({ requestId, deviceId: change.deviceId, code: change.code })
    case "sign_out_device":
      return api.signOutDevice({ requestId, deviceId: change.deviceId })
    case "let_servers_unlock":
      return api.setServerAccess({ requestId, on: true, confirmed: change.understood })
    case "stop_servers":
      return api.setServerAccess({ requestId, on: false, confirmed: false })
  }
}
