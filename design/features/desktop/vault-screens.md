# Choosing a short vault password and keeping the recovery code

## User intent

A person wants to open their Nessa vault with four digits. The gateway already
allows that once a recovery code was typed back
([rules](../gateway/vault-short-password.md)). The app has to ask for the
password, show the code once, make sure it was saved, and let the person back in
with the code when the password or this computer's key is gone.

## Sources

- `src/vault`: the dialogs, their controllers and the native and gateway adapters.
- `src-tauri/src/vault` and `nessa vault session`: the native app's own pipe.
- The [mock](https://claude.ai/artifact/EapuWRqJ8Jj4J6xq6pg6nw): "Vault password".

## Observations

- The gateway's answer decides every step. `vault_recovery_code_needed` is what
  opens the code step, so the window never judges a password itself.
- `status` says whether a short password can be used here, how long to wait, and
  when a recovery code was set.

```mermaid
stateDiagram-v2
    [*] --> making
    making --> shown: the gateway made a code
    making --> failed: refused or lost
    failed --> making: try again
    shown --> typing: the person saved it
    typing --> shown: show it again
    typing --> confirming: the code typed back
    confirming --> typing: refused, nothing changed
    confirming --> confirmed: the gateway took it
    confirming --> unsure: the answer was lost
    confirmed --> [*]
    unsure --> [*]
```

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether a password is good enough, and whether it needs a code | the gateway |
| How long to wait after wrong passwords | the gateway; the window only counts the seconds down |
| The recovery code step | `src/vault/model/recovery-code.ts`, one for setup, change and Settings |
| The typed password while the code is shown | the open dialog, which drops it when it closes |
| Whether a lost answer may have changed something | `lost_answer` in `nessa-client-core`, and the host for its own pipe |

## Requirements

- **VAULTSCREEN-001** [property]: A code counts as kept only after the gateway took the code that is on the screen, typed back by the person.
  Required scenarios: every-order, skips-typing-is-caught, old-answer-is-caught
- **VAULTSCREEN-002** [property]: A code is confirmed at most once. A lost answer is never sent again, and an open vault says to keep the code and any older one.
  Required scenarios: confirms-once, resend-is-caught, lost-confirmation
- **VAULTSCREEN-003**: A password that needs a code opens the code step and is sent again after it, without being typed twice. Closing the dialog forgets both.
  Required scenarios: short-setup, short-change, closed-half-way, code-lost-before-setup
- **VAULTSCREEN-004**: The hint and the button ask for 4 characters where the key store answers and for 15 elsewhere.
  Required scenarios: minimum-by-computer
- **VAULTSCREEN-005**: After too many wrong passwords the dialog counts the wait down and takes a password again when it ends. The recovery code can be used during the wait.
  Required scenarios: wait-counts-down, code-during-wait, no-fingerprint-during-wait, wait-survives-a-look-at-the-code
- **VAULTSCREEN-006**: The recovery code opens the vault from the unlock dialog. When this computer's key is gone the dialog goes straight to the code. The person is then asked for a new password, and may do that later.
  Required scenarios: unlock-with-code, key-missing, new-password-later, gone-while-changing, new-password-lost
- **VAULTSCREEN-007**: Settings shows whether a recovery code is set and since when, and makes a new one. It says that the old one stops working.
  Required scenarios: code-row, replaces-code, set-while-changing, one-code-at-setup, password-before-code
- **VAULTSCREEN-008**: The native app and the browser offer the same steps and give the same refusals.
  Required scenarios: native-operations, native-lost-confirmation, native-one-at-a-time, gateway-operations
- **VAULTSCREEN-009**: In a real window against a real gateway, a person sets four digits, keeps the code, waits after five wrong passwords, gets back in with the code and sets four new digits.
  Required scenarios: four-digits-in-the-window
- **VAULTSCREEN-010**: Returning to the window reads the vault again without taking the open form away. What was typed stays, and so does the reason a password was refused. A refusal that was only about that moment, such as another session having the vault, goes once the vault could be read.
  Required scenarios: passing-refusal-goes, refusal-stays-after-a-return, form-stays-after-a-return
- **VAULTSCREEN-011**: One dialog serves everyone who waits for the vault. It goes away when the last of them leaves, not the first.
  Required scenarios: another-still-waits

## Alternatives

- Checking the password in the window. It would be a second owner of the rule
  and could disagree with the gateway.
- Making the code before asking for the password, as a first step for everyone.
  Somebody with a long password on a computer without a key store does not need one.
- "I've saved it" without typing the code. The gateway takes a short password only
  after the code was typed, because a code nobody kept locks the person out.

## Plan

- [x] Host and pipe operations for the code.
- [x] The step's model and controller.
- [x] Setup, unlock and change dialogs, and the Settings rows.
- [x] Stories in Chromium and coherence screens.

## Verification

`src/vault/model/recovery-code.test.ts` runs the step in every order of answers,
losses and closings.
`src/vault/ui/vault-screens.test.tsx` presses through the dialogs and the Settings
row with a pretend vault that keeps the gateway's rules. The story
`verification/eval/desktop/stories/vault-short-password.ts` does the same in
Chromium against a built gateway with a key store in a folder. The `vault-*`
coherence screens show each dialog alone.

Saving and reading the key in a real Mac keychain, and Touch ID with a short
password, need a Mac.
