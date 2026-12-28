import { KeyFingerprint } from "@nessa-ui/react/key-fingerprint"

export function SharedNumber({ number }: { number: string }) {
  return (
    <p className="account-key-number" data-account-key-number={number}>
      <KeyFingerprint
        value={number}
        groupSize={3}
        aria-label={`Number ${[...number].join(" ")}`}
      />
    </p>
  )
}
