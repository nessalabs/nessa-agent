import type { ClientGroups } from "@nessa/client/internal"
import type { AccountKeyChange } from "../../model/account-key"

export function send(
  api: ClientGroups["cloud"],
  requestId: string,
  change: AccountKeyChange,
): Promise<unknown> {
  const once = { requestId }
  switch (change.kind) {
    case "create":
      return api.createAccountKey(change.nessaHelps ? { nessaHelps: true } : {}, once)
    case "let_nessa_help":
      return api.setAccountKeyNessaHelp({ on: true, confirmed: change.understood }, once)
    case "stop_nessa_help":
      return api.setAccountKeyNessaHelp({ on: false, confirmed: false }, once)
    case "open_with_nessa":
      return api.recoverAccountKeyWithNessa({}, once)
    case "ask_devices":
      return api.requestAccountKeyApproval({}, once)
    case "confirm":
      return api.confirmAccountKeyRequest(
        { approvalId: change.requestId, number: change.number },
        once,
      )
    case "stop_asking":
      return api.cancelAccountKeyRequest({}, once)
    case "use_recovery_code":
      return api.recoverAccountKey({ recoveryCode: change.code }, once)
    case "start_over":
      return api.startAccountKeyOver(
        { version: change.version, confirmed: change.understood },
        once,
      )
    case "accept_replaced":
      return api.acceptAccountKeyReplaced({ version: change.version }, once)
    case "replace_code":
      return api.replaceAccountKeyCode(
        change.old === "lost" ? {} : { code: change.old.typed },
        once,
      )
    case "approve":
      return api.approveAccountKey(
        { approvalId: change.requestId, number: change.number },
        once,
      )
    case "turn_away":
      return api.denyAccountKey({ approvalId: change.requestId }, once)
    case "remove_device":
      return api.removeAccountKeyDevice(
        { deviceId: change.deviceId, code: change.code },
        once,
      )
    case "sign_out_device":
      return api.signOutAccountKeyDevice({ deviceId: change.deviceId }, once)
    case "let_servers_unlock":
      return api.setAccountKeyServerAccess(
        { on: true, confirmed: change.understood },
        once,
      )
    case "stop_servers":
      return api.setAccountKeyServerAccess({ on: false, confirmed: false }, once)
  }
}
