import type { ArtifactRef } from "../model/artifact-ref"
import type {
  AccountKeyChange,
  AccountKeyStanding,
  KeyDevice,
} from "../model/account-key"
import type {
  CopiesChange,
  CopiesStanding,
  CopyKey,
  CopyRows,
  CopyStates,
  OpenedCopy,
} from "../model/copies"
import type { CloudUsage } from "../model/usage"

export interface CloudPart<Change> {
  change(requestId: string, change: Change): Promise<void>
  follow(changed: () => void): () => void
}

export interface CopiesSource extends CloudPart<CopiesChange> {
  standing(): Promise<CopiesStanding>
  statesOf(artifacts: readonly ArtifactRef[]): Promise<CopyStates>
  rows(computerId: string, after?: string): Promise<CopyRows>
  open(copy: CopyKey): Promise<OpenedCopy>
}

export interface AccountKeySource extends CloudPart<AccountKeyChange> {
  standing(): Promise<AccountKeyStanding>
  devices(): Promise<readonly KeyDevice[]>
  followDevices(changed: () => void): () => void
}

export interface UsageSource {
  usage(accountId: string): Promise<CloudUsage>
  follow(changed: () => void): () => void
}
