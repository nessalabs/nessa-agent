export interface PickerMachine {
  readonly machineId: string
  readonly name: string
  readonly about?: string
  readonly cloud: boolean
}

export interface ReachedMachine {
  readonly gatewayId: string
  readonly label: string
  readonly isLocal: boolean
  readonly cloudBox?: unknown
  readonly isOrganization?: boolean
}

export function pickerMachines(
  reached: readonly ReachedMachine[],
  here = false,
): readonly PickerMachine[] {
  return reached
    .filter(
      ({ isOrganization, isLocal }) => isOrganization !== true && (isLocal || !here),
    )
    .sort((left, right) => Number(right.isLocal) - Number(left.isLocal))
    .map(({ gatewayId, label, isLocal, cloudBox }) => ({
      machineId: gatewayId,
      name: label,
      ...(isLocal
        ? {}
        : {
            about:
              cloudBox === undefined
                ? "Another computer of yours"
                : "Your cloud computer",
          }),
      cloud: cloudBox !== undefined,
    }))
}
