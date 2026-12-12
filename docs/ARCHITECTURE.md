# RangeRate architecture

## Dashboard views

The table describes the planned dashboard. The current [replay console](../README.md#replay-an-observation) uses recorded observations.

| View | Purpose |
| --- | --- |
| Mission Control | Active observations, receiver status, upcoming passes |
| Spectrum | Live FFT, waterfall, frequency markers |
| Orbital | Satellite positions, ground tracks, coverage |
| Doppler | Predicted and measured frequency curves |
| Stations | Receiver health, antenna configuration, calibration |
| Archive | Historical recordings and replay |
| Experiments | Comparative analysis and exported results |

For help with unusual patterns in the Spectrum waterfall, see [SatNOGS Artifacts](https://wiki.satnogs.org/Artifacts).

## Preliminary schematic

The proposed architecture adds SatNOGS observations to the local archive. It also lets the CLI retrieve reports through the same Rust API as the dashboard.

![RangeRate combines RTL-SDR samples with orbit predictions. The Rust API supplies local results and imported SatNOGS observations to the React dashboard and CLI.](preliminary-schematic.png)

## Current data flow

1. The Rust CLI reads the station coordinates, carrier frequency and orbital elements from the station file.
2. The CLI starts `rtl_sdr` to record I/Q samples. With `--rise`, it uses the predicted elevation to schedule the capture.
3. The analyzer reads the [SigMF](https://sigmf.org/) files and measures the carrier shift. It compares each measurement with the predicted Doppler shift and applies any receiver correction.
4. The analyzer saves JSON and HTML reports beside the SigMF files.
5. The React dashboard loads JSON reports through the read-only Rust API or opens a local report directly. The CLI reads files directly.

## Signal processing approach

RangeRate uses deterministic digital signal processing (DSP) instead of AI or machine-learning models. The analyzer finds the carrier with a [fast Fourier transform](https://grokipedia.com/page/Fast_Fourier_transform) (FFT) and compares it with the predicted [Doppler shift](https://grokipedia.com/page/Doppler_effect). The same samples and settings always give the same result. This lets you repeat, test and audit each measurement. New analysis features follow the same rule.
