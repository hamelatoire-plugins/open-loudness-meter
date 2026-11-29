---
status: accepted (built)
---

# The measurement resets when the host starts playing

By default, the meter starts a new measurement each time the host's transport starts, so the integrated loudness and the range describe the pass you just played, not everything since the plugin loaded. The `Reset on play` setting turns this off, for measuring across several takes or in hosts that start and stop the transport often. The standalone app has no transport, so it only resets from the Reset button.

## Consequences

- The setting is saved with the project but isn't automatable.
- A host that reports `playing` during an offline render resets at its start, which is what a render wants.
