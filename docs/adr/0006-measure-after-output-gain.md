---
status: accepted (built)
---

# The meter measures after the output gain

The plugin applies its output gain first and measures what leaves it, so the meters always show the signal the next plugin or the master bus gets. Auto-gain uses this: it adds the difference between the target and the integrated loudness to the gain, then resets the measurement, so the next pass reads at the target.

## Considered Options

- **Measuring the input and showing the gain as an offset:** the readings wouldn't change after auto-gain, which makes it look like it did nothing, and the true peak after the gain would have to be estimated.

## Consequences

- Changing the gain mid-measurement mixes two levels into the integrated loudness. Reset after changing it by hand.
- The gain parameter's range (±24 dB) limits how far auto-gain can move a signal.
