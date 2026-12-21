# Orbit by Ear: the orbit fit

Refine a satellite orbit from UHF beacon Doppler.

The `fit` command exists and passes a synthetic test. No live recording has tested it yet.

## Goal

RangeRate measures how wrong an orbit prediction is. The `fit` command corrects the orbit.

Fit an archived TLE to several recorded passes. Then score the fitted TLE on a later pass that was not in the fit.
The result answers one question: do local RF observations improve an old orbit prediction?

The [notes on Sakamoto (2014)](sakamoto-2014.md) describe the paper that started this work.

## Scope

"Doppler-only" describes the measurements, not the initial information.
The fit uses no measured range, azimuth or elevation, but it starts from a TLE.
Recovery of an unknown orbit is not in scope.

## Command

```sh
rangerate fit pass1.json pass2.json pass3.json > fitted.tle
rangerate compare held-out.json fitted.tle --offset-hz OFFSET
```

- The input is the JSON reports of `analyze`. All reports must have the same initial TLE and carrier.
- The fit uses batch least squares with a numerical sensitivity matrix.
- It adjusts the TLE elements through SGP4, so that the output is a valid TLE pair for `compare`.
- It estimates the frequency offset together with the orbit.
- It does not remove outliers. A stronger interferer in a report can corrupt the fit.

The default elements are mean anomaly and mean motion, because the error of an old TLE is mostly along the track.
Add other elements only when they improve the held-out result.

The command stops with an error in these cases:

- Mean motion is free, but all detections are within one orbit. One pass cannot separate mean motion from mean anomaly reliably.
- Two parameters have almost the same effect. For a near-circular orbit, argument of perigee and mean anomaly cause this error.

## Synthetic test

`just fit` uses Skyfield to generate seven passes of a modified ISS orbit with 5 Hz of noise and an offset of 250 Hz.
The test fits five passes and scores the seventh. These values are not live results.

| Modified elements | Fitted elements | Old TLE RMS | Fitted TLE RMS |
| --- | --- | --- | --- |
| Mean anomaly, mean motion | Same two | 487 Hz | 4.9 Hz |
| Same two, inclination, right ascension | Mean anomaly, mean motion | 493 Hz | 13.0 Hz |
| Same two, inclination, right ascension | Same four | 493 Hz | 5.5 Hz |

## Frequency offset

The measured frequency includes the orbital shift and the oscillator error. At 437 MHz:

| Cause | Frequency change |
| --- | --- |
| Range rate of 6.9 km/s | 10 kHz |
| Oscillator error of 1 ppm | 437 Hz |
| Oscillator error of 0.01 ppm (the OCXO in the paper) | 4.4 Hz |

The paper removes a separate offset for each pass. A shared offset is a stricter test, because more free parameters can hide orbit errors.
A shared offset is valid only if the oscillators are stable between passes. The first recordings must settle this choice.

## Held-out test

- Fit the earlier passes only.
- Apply the offset from the fit to the held-out pass with `--offset-hz`. Do not estimate a new one.
- Use `rms_hz` from `compare` for the blind result. `centered_rms_hz` removes the mean residual, which is the same as a new offset.

Two parts of the test do not exist yet: a plot of all three curves on the same axes, and the timing error at closest approach.

An incorrect offset also moves the point of zero shift. For a pass with a minimum range of 1000 km, the curve slope is approximately 80 Hz/s.
An offset error of 100 Hz then looks like a timing error of more than 1 s.
Use the steepest point of the curve as a second estimate, because a constant offset does not move it.

## Claims

- The held-out recording is the independent test.
- Agreement with a newer TLE is agreement with a catalog orbit. It is not a measured position error.
- A good fit to the training passes is not evidence of a good orbit.
- If the fitted TLE is not better than the old TLE, show where it failed and why.
