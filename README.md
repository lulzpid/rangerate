# RangeRate

[![A ground station tracks a satellite above a mountain range. Signal traces cross the horizon.](assets/rangerate-hero.webp)](assets/rangerate-hero.png)

RangeRate combines a Rust CLI with a React/TSX dashboard for satellite Doppler measurements. It predicts passes, records raw RTL-SDR samples and analyzes single-channel SigMF files.
Each analysis produces an offline HTML report and a JSON file.

See the [dashboard views](docs/ARCHITECTURE.md#dashboard-views) and [preliminary schematic](docs/ARCHITECTURE.md#preliminary-schematic) in the [architecture guide](docs/ARCHITECTURE.md).

The repository retains the [PolyForm Noncommercial License 1.0.0](LICENSE.md).

## Task shortcuts

Run `just` to list the tasks in the [justfile](justfile).
The commands below use Rust, Python 3, uv, Node.js and Aube.

- `just check` checks Rust formatting, runs Clippy and the tests, and builds the dashboard.
- `just demo serve` generates the synthetic observation and starts the [local console](http://127.0.0.1:8787).
- `just serve` starts the console for existing observations.

Both `just check` and `just demo` replace the demo files in `observations/synthetic/`.
If port 8787 is in use, run `just demo serve 8788`.
For the optional [browser test](#replay-an-observation) on that port, run `just browser 8788` in a second terminal.

## Reproduce a synthetic observation

Use a current stable Rust toolchain, Python 3 and uv.

```sh
cargo build --release --locked
cargo test --locked
cargo clippy --all-targets -- -D warnings
python3 tests/receiver.py
uv run --with skyfield==1.55 tests/skyfield_check.py
uv run --with skyfield==1.55 tests/fit_check.py
```

Open [the generated report](observations/synthetic/demo.html) after the test.
The example uses a historical ISS orbit and an artificial 437 MHz carrier.
It makes no claim about an actual transmitter.
The receiver test uses a command stub.

The Skyfield test selects a pass near the element epoch.
It compares 180 predictions with independent topocentric velocities.
It generates three minutes of noisy I/Q with a known bias and drift.
The test rejects a maximum prediction difference of 2 Hz or more.
It also rejects a maximum absolute calibrated residual of 3 Hz or more.

## Replay an observation

Run the synthetic test above first. Install Node.js and Aube for the dashboard.

```sh
(cd web && aube ci && aubr build)
target/release/rangerate serve observations
```

Open [the local console](http://127.0.0.1:8787).
Select Archive to change observations. Select Refresh after a new capture.
Use Open JSON for a report outside the archive.
For offline use, open `web/dist/index.html` directly and select a report.

The read-only API lists reports at `/api/observations`.
Each entry names a JSON file one directory below the archive root with a matching SigMF metadata file.
Append the entry to the API path to retrieve the report.
Reports include the station coordinates. Use a dedicated archive directory.

Use the replay slider to inspect a frame across all views.
The spectrum shows the maximum FFT power in each of up to 384 frequency columns.
The scale uses whole dB above the estimated noise floor and clips negative values to zero.
The horizontal axis covers the search interval about the carrier.
The waterfall uses local I/Q data without Doppler correction.
Older JSON files require a new analysis for spectrum replay.
Export CSV saves the measurements without the spectrum arrays.

The optional browser test requires the local Undetect cluster, UNDETECT_KEY and the console with the synthetic observation.

```sh
node web/check.mjs
```

## Compare orbital elements

```sh
target/release/rangerate compare observations/synthetic/demo.json
target/release/rangerate compare observations/synthetic/demo.json historical.tle > scores.csv
```

Supply two lines per element set without satellite names.
The first CSV row uses the original elements.
Each additional row uses the same detected frames, carrier, receiver correction and station position.
The epoch column uses the original TLE year and day format.
The centered RMS excludes each set’s mean residual.
This removes a constant frequency offset. It also removes any constant prediction error.
Use independent calibration to separate transmitter and receiver drift.

Use `--offset-hz` to subtract a known frequency offset from every measurement.

## Fit orbital elements

```sh
target/release/rangerate fit pass1.json pass2.json pass3.json > fitted.tle
target/release/rangerate compare later.json fitted.tle --offset-hz 250
```

The `fit` command adjusts the original TLE to the detected frames of several passes.
It prints the new TLE to standard output. It prints the changes, the frequency offset and the RMS of each pass to standard error.
Replace 250 with the offset from the fit. Score a pass that was not in the fit.

By default, the command adjusts mean anomaly and mean motion and estimates one offset for all passes.
Use `--elements` to select other elements. Use `--offset per-pass` to estimate one offset for each pass.
The command rejects passes that do not constrain the selected elements.
The standard errors include random noise only. They exclude errors in the orbit model, the clock and the station position.

`just fit` tests the command with synthetic Skyfield passes. It has not been tested with live recordings.
See the [orbit fit guide](docs/ORBIT-FIT.md).

## Predict and analyze

```sh
target/release/rangerate --station station.example.json predict 2014-12-16T08:38:00Z 60 > pass.csv
target/release/rangerate --station observations/synthetic/station.json analyze observations/synthetic/demo --fft 8192 --band 10000
```

For real observations, use a separate station file with current TLE lines and the nominal carrier frequency in Hz.
Use WGS84 latitude and east longitude in degrees and ellipsoid height in meters.
Match the coordinates to the actual receiver site.
The station file supplies the observer position.

Supply the common path of the .sigmf-meta and .sigmf-data files without either suffix.
Use one cu8 capture at sample zero with UTC datetime, center frequency and an integer sample rate.
The analyzer omits the last incomplete FFT frame.
It replaces the .html and .json files with the same base name.
Keep the station file at a different path.

The band argument specifies the search half-width in Hz around the nominal carrier.
Keep the full search interval inside the sampled band.
Offset the tuner from the carrier to avoid the DC null.

## Measurement limits

- SGP4 supplies the satellite state in TEME. The observer velocity includes Earth rotation. The sidereal angle uses UTC as an approximation for UT1.
- Positive range rate means recession. The shift in Hz equals minus the carrier frequency times the range rate in km/s divided by 299792.458.
- The analyzer removes DC and applies a Hann window. It selects the strongest peak and interpolates three log-power bins.
- The detector requires peak power above 32 times the estimated noise power per bin. The estimate uses the median power divided by ln(2).
- A stronger interferer can dominate the result. A blank measurement indicates no accepted peak.
- The residual equals the measured shift minus the prediction and the receiver error. A positive receiver bias increases the measured frequency.
- Supply independent calibration values for receiver bias and drift. The drift model starts at capture time. Null values give zero correction.
- The report shows the half-bin width and the sample standard deviation of nine consecutive residuals. Neither quantity covers all uncertainty sources.
- TLE age is signed. A negative value indicates an observation before the element epoch.

## RTL-SDR and Raspberry Pi

Install the rtl_sdr executable and configure USB access for the station account.
Synchronize the system clock before capture.
Use a center frequency appropriate for the actual carrier.

```sh
target/release/rangerate --station station.json record observations --center 436950000 --seconds 60
target/release/rangerate --station station.json record observations --center 436950000 --seconds 300 --rise 10
```

The second command checks the next 24 hours at ten-second intervals.
It waits for the next upward crossing of 10 degrees.
A short pass between checks can escape detection.
Each observation directory contains the station configuration, raw samples, metadata and reports.
UTC estimates the receiver process start. Device startup latency remains unknown.

The [systemd service](deploy/rangerate.service) repeats the second command after each exit.
Create a rangerate account with USB access through plugdev.
Adjust the group and frequency in the service file for your station.
Build the release on the Pi before installation.

```sh
sudo install -m 755 target/release/rangerate /usr/local/bin/rangerate
sudo install -m 644 station.json /etc/rangerate.json
sudo install -m 644 deploy/rangerate.service /etc/systemd/system/rangerate.service
sudo systemctl daemon-reload
sudo systemctl enable --now rangerate.service
```

Refresh the TLE and restart the service when the elements change.
Allow 144 MB per five-minute capture at 240000 samples/s, plus space for reports.
The service retains all observations under /var/lib/rangerate.
Check free space regularly.

## Related projects

- [STRF](https://github.com/cbassa/strf) is the closest project. It extracts Doppler curves from SDR recordings, identifies satellites and fits TLEs interactively.
- [tlea](https://github.com/LD-bit/tlea) estimates the orbit of OPS-SAT-1 from Doppler and laser ranging data with a Kalman filter in MATLAB.
- [Ground Station](https://github.com/sgoudelis/ground-station) schedules observations, controls station hardware and decodes telemetry in a browser.
- [doppler](https://github.com/cubehub/doppler) corrects the Doppler shift of an I/Q stream with a TLE.

RangeRate reads SigMF files, detects the carrier without manual point selection and writes offline reports.
Its `compare` command scores a fitted TLE on a pass that was not in the fit.

[License](LICENSE.md) | [Issues](https://todo.sr.ht/~nicoandmee/rangerate)
