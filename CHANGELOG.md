# Changelog

## Unreleased

### Source compatibility

- `FragmentCoverageTarget` now includes the distinct `PeerRoundtrip` target
  (`interaction:peer_roundtrip`) so callers can schedule and count S08 request /
  response coverage independently from the general S08 scenario target. This
  additive public enum variant is source-breaking for downstream exhaustive
  `match` expressions; they must handle `PeerRoundtrip` (or add a fallback arm).
  Keeping a distinct feedback identity is required for the new coverage target,
  so it is not encoded as an unrelated opcode or scenario variant.
- Integer dataflow GPR-version evidence is carried in the generated Scene/Slot
  manifest. It is reconstructed from final architectural operands and an
  emitter-recorded slot span, so `PairFragment` retains its existing public
  struct shape.
