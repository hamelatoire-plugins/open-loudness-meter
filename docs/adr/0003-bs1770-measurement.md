---
status: accepted (built)
---

# Loudness is measured to ITU-R BS.1770-4 and EBU R128

The meter follows BS.1770-4 for loudness and true peak, EBU Tech 3341 for momentary (400 ms), short-term (3 s) and integrated loudness, and EBU Tech 3342 for the loudness range, so its readings match other compliant meters and the targets streaming services and broadcasters publish. `src/meter.rs` does all of it, and its tests run the reference cases from Tech 3341 and 3342 on synthetic tones.

- **K-weighting** is computed for the session's sample rate from the filter's analog parameters, rather than using the 48 kHz coefficients printed in BS.1770, so 44.1 kHz and 96 kHz read the same as 48 kHz.
- **Steps of 100 ms.** Every reading updates ten times a second. Momentary is the last 4 steps and short-term the last 30, so gating blocks overlap by 75% as BS.1770 asks.
- **Gating with histograms.** The integrated loudness and the range keep a histogram of block loudness from -70 to +30 LUFS in 0.01 LU bins, with each bin's summed energy, instead of a list of every block. Memory stays fixed however long the measurement runs, nothing allocates on the audio thread, and the integrated loudness is exact except for blocks in the same 0.01 LU bin as the relative gate.
- **True peak** oversamples 4x (2x at 192 kHz and above) with a 24-tap-per-phase Kaiser-windowed sinc. BS.1770's own 48-tap example filter is 4x at 48 kHz; the longer filter keeps a flat passband when 96 kHz sessions also oversample 4x.
- **Channels.** Mono and stereo, each channel weighted 1.0, so a mono signal reads 3 LU below the same signal on both stereo channels, as BS.1770 specifies.

## Considered Options

- **The `ebur128` crate (a port of libebur128):** proven, but its default mode keeps every gating block in a list that grows with the programme, and every upgrade would need checking for allocations on the audio thread. The measurement here is a few hundred lines, tested against the EBU cases, and allocates only in `Meter::new`.
- **Storing every 400 ms block:** exact at the relative gate, but grows by 36,000 entries an hour.

## Consequences

- Surround layouts aren't supported. Adding them means the BS.1770 channel weights (1.41 for the surrounds, 0 for the LFE).
- Changing the measurement should keep the Tech 3341 and 3342 tests passing.
