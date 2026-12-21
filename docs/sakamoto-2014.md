# Notes: Sakamoto (2014)

Y. Sakamoto, "Orbit Determination Network System for Micro and Nano Satellites Using Low-Cost Ground Stations," *Trans. JSASS Aerospace Tech. Japan*, vol. 12, no. ists29, pp. Pf_21-Pf_26, 2014.
[PDF on J-STAGE](https://www.jstage.jst.go.jp/article/tastj/12/ists29/12_Pf_21/_pdf)

The paper is copyrighted (JSASS and ISTS, all rights reserved). This repository links to it and does not include a copy.

## Why it is relevant

The paper shows orbit determination of real LEO nanosatellites from beacon Doppler only.
The equipment cost for one station is approximately USD 5000.
This shows that the method is possible. It does not predict the accuracy of an RTL-SDR station.

## Hardware

- The recommended antenna is a 1.58 m mobile whip with 7.6 dBi gain and no rotator.
- A commercial transceiver converts the 430 MHz CW beacon to audio near 800 Hz.
- A computer sound card records the audio, and an FFT finds the peak. The noise is several hertz.
- An external 10 MHz OCXO with a stability of 1e-8 decreases the measurement error to 1/50.

## Method

The state is position and velocity in an Earth-centered inertial frame at epoch `t0`. Some analyses also estimate the carrier frequency.
The filter is batch least squares with a numerical sensitivity matrix `H`:

```
dX0 = (H^T R^-1 H)^-1 H^T R^-1 dZ
```

The filter repeats the update until `dX0` approaches zero.

| Step | Function | Example settings for 435 MHz |
|---|---|---|
| A1 | Clean the frequency data | 2 s averages; remove points more than 10 Hz from a polynomial in each 30 s segment; remove segments with RMS below 20 Hz, because they show no Doppler shift |
| A2 | Fit each pass alone; keep only its frequency offset | Remove points at 2.5 sigma or more, and repeat |
| A3 | Fit all passes in the window | 3-day window; reject the last pass if the SD is more than 30 Hz |
| A4 | Convert the orbit to a TLE | Fit the TLE parameters through the SGP8 model |

Step A2 discards the single-pass orbit because a short time period gives a large uncertainty.

## Results

All errors are differences from the USSTRATCOM TLE, not from a true orbit.

| Test | Satellite | Frequency RMS | Position RMS | Azimuth RMS | Elevation RMS |
|---|---|---|---|---|---|
| One station, 2013 | CUTE-1 | 28 Hz | 10.6 km | 0.33 deg | 0.18 deg |
| One station, 2013 | KKS-1 | 26 Hz | 6.2 km | 0.24 deg | 0.13 deg |
| Tohoku only, 2012 | CUTE-1 | 33 Hz | 16.3 km | 0.51 deg | 0.21 deg |
| Stuttgart only, 2012 | CUTE-1 | 46 Hz | 11.6 km | 0.31 deg | 0.16 deg |
| Both stations, 2012 | CUTE-1 | 43 Hz | 9.5 km | 0.26 deg | 0.12 deg |

The 2013 test covered 33 CUTE-1 passes (10 eliminated) and 48 KKS-1 passes (17 eliminated).
The 2012 test used 9 passes in approximately 2 days.

## Differences in this project

The RangeRate column includes the [orbit fit](ORBIT-FIT.md).

| Subject | Paper | RangeRate |
|---|---|---|
| Receiver | Transceiver with OCXO | RTL-SDR |
| Recording | Audio peak frequencies | Raw IQ |
| Frequency offset | One for each pass | Shared first; per-pass as a comparison |
| Validation | Comparison with a catalog TLE | Prediction of a held-out pass |
| Output | A new TLE after each pass | A fitted TLE and its score against the old TLE |

The RTL-SDR oscillator is the largest risk. The paper used an OCXO because the stability of typical transceivers was not sufficient.
