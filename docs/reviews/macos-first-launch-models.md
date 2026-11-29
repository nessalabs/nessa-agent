# macOS first-launch model evidence

Source checkpoint: `32c9a4d4d1a960dd74b3e6b857c30960fb07a74d`, the reviewed
head of [PR #1530](https://github.com/nessalabs/nessa-agent/pull/1530).
The product source is unchanged in this review. On 2026-11-29, Nessa Docs
`108883365cc01e9c8996423739b65ef1c29acd8c` ran TLC 1.7.4 with one worker,
a 2,000-distinct-state limit and a 20-second limit per run.

| Statechart | Distinct states | Rules held |
| --- | ---: | ---: |
| [Choose the first surface](../state/services/host/startup/launch-and-choose-the-first-surface.md) | 13 | 4 |
| [Reconcile the managed gateway](../state/services/host/startup/recover-or-update-the-managed-gateway.md) | 704 | 12 |
| [Move Nessa to Applications](../state/services/host/startup/move-to-applications.md) | 979 | 8 |
| [Follow the Move result at #1532](https://github.com/nessalabs/nessa-agent/blob/0095b3c8cc30acb77f6fbfac997da0bb9b05d610/docs/state/services/host/startup/observe-the-app-install.md) | 570 | 5 |

All 29 controls produced their expected counterexamples, with no unchecked
rules. The receipts on the four pages apply only to the baseline rules. The last
two controls run additional requirements on the unchanged renderer model; both
fail in that model and match the
[review reproductions](https://github.com/nessalabs/nessa-agent/pull/1530#issuecomment-7253526689).

- In eight steps, an unanswered Move, observer loss, and a fresh same-revision
  Idle read leave neither Check status nor Cancel usable.
- In nine steps, the renderer accepts a newer Installed reply and shows Done;
  failure of the outstanding older observation then hides Done.

Independent source reviews checked the launch refusal, the gateway dispatch
order, and the native and renderer boundaries. They found that the gateway
model needed to distinguish an acknowledged physical worker failure (preserve
matched Ready) from failed acknowledgement or observation (publish a newer
Failed). The native controls now also cover a refused overwrite after staging
and an unconfirmed publication result without implying permission to replace the
occupied name. The positive receipts were rerun after those corrections.

These are finite model checks, not proofs of the implementation. They do not
measure first paint or first runtime execution, verify filesystem or signing
behavior, or replace mounted-DMG and signed cold-launch acceptance. The
[missing worker injection seam](https://github.com/nessalabs/nessa-agent/pull/1530#discussion_r4730769332)
is a separate implementation finding; the model does not make it testable.

## Reproduce just these models

Configure Nessa Docs and its checker as described in the
[state-docs check guide](../../scripts/state-docs/README.md). From the repository
root of the exact [#1532 baseline tree](https://github.com/nessalabs/nessa-agent/tree/0095b3c8cc30acb77f6fbfac997da0bb9b05d610), use the same four page selectors for the receipt and probe commands. The cumulative candidate has a different renderer owner and does not run the archived renderer probes:

```bash
pages=(
  --page=host-startup-launch-and-choose-the-first-surface
  --page=host-startup-recover-or-update-the-managed-gateway
  --page=host-startup-move-to-applications
  --page=host-startup-observe-the-app-install
)
node scripts/state-docs/check.mjs --models "${pages[@]}"
node scripts/state-docs/probe-models.mjs "${pages[@]}"
```

The catalog validates at 188 documents. Whole-atlas coverage still reports the
same one unmodeled page as the 186-document source checkpoint; this change
adds two directly modeled pages and does not change that unrelated owner.
