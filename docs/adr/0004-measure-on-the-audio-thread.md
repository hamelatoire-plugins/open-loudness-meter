---
status: accepted (built)
---

# Loudness is measured on the audio thread, all the time

The meter measures every sample on the audio thread, whether or not its window is open. An integrated loudness or a loudness range has to see the whole programme, so measuring only while the editor shows would give wrong readings after the window was closed for a while. Each sample costs two biquads and a short true-peak filter per channel, which is cheap enough to do in place, without a ring buffer and worker thread between the audio and the measurement.

It stays real-time safe because `Meter` allocates everything when the sample rate is set, and nice-plug's `assert_process_allocs` fails debug builds that allocate during `process`. The audio thread hands readings to the editor through atomics, and the history graph through a fixed ring of atomics (five minutes at ten points a second).

## Consequences

- Nothing added to the per-sample or per-step path may allocate, lock or block.
- The editor's requests (reset, auto-gain) reach the audio thread through an atomic flag, read at the start of each `process` call.
