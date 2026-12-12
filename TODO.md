# RangeRate TODO

The [README](README.md) describes the current CLI and the synthetic Doppler test.
The receiver test uses a stub. Live RTL-SDR reception and Raspberry Pi operation remain unverified.

Include the code and its tests in each feature change.
Verify each result and its failure case before you mark a task complete.
Identify synthetic inputs and live observations separately in all exports.

## P0 — Record and verify a satellite pass

- [ ] **Verify RTL-SDR capture.** Record a real beacon pass and reopen the SigMF files in a fresh process.
  Check the sample count, center frequency, UTC and station coordinates.
  Disconnect the receiver during a second capture.
  Verify that the archive marks the partial capture as incomplete.

- [ ] **Measure receiver error.** Use a stable reference to estimate frequency bias, drift and capture latency.
  Check the correction against a second reference interval.
  Show an uncalibrated result when the reference disappears.

- [ ] **Track the satellite carrier.** Follow a continuous frequency curve through a pass with a stronger stationary interferer.
  Compare the measured curve with an independent trace.
  Leave gaps where the signal disappears.

- [ ] **Estimate measurement uncertainty.** Include clock error, receiver calibration and frequency estimation error in each result.
  Check interval coverage against known signals at several noise levels.
  Flag missing inputs instead of assigning zero uncertainty.

- [ ] **Run unattended observations on a Raspberry Pi.** Refresh orbital elements and record two successive passes under systemd.
  Restart the Pi between passes.
  Verify that the scheduler avoids duplicate captures and preserves previous data when storage fills.

## P1 — Operate the station and replay observations

- [ ] **Serve observations through a Rust API.** Store pass metadata and sample locations in PostgreSQL.
  Retrieve an observation by ID after a service restart.
  Return an explicit error for a missing sample file.

- [ ] **Build Mission Control and Stations views.** Show receiver health, antenna configuration, calibration age and upcoming passes in UTC.
  Disconnect the receiver and verify that the dashboard removes the live status.

- [ ] **Stream the spectrum and waterfall.** Send FFT frames and frequency markers over WebSockets.
  Verify the frequency axis at two sample rates.
  Mark dropped frames and reject overlays without frequency metadata.

- [ ] **Link orbital and Doppler replay.** Synchronize the ground track, spectrum, predicted shift, measured shift and residuals to one UTC cursor.
  Seek to a known sample and verify its position against Skyfield.
  Suppress invalid measurements across gaps.

- [ ] **Search and export the archive.** Filter observations by station, satellite and UTC interval.
  Export raw SigMF data, orbital elements, calibration and analysis settings.
  Verify repeatable results after import and detect altered sample files.

## P2 — Run reproducible experiments

- [ ] **Measure orbital prediction error.** Replay one recording against element sets of different ages.
  Hold receiver corrections constant and plot residuals against element age.
  Separate elements issued after the observation from historical predictions.

- [ ] **Map antenna coverage.** Group calibrated reception quality by azimuth and elevation.
  Control for range, frequency and transmitter power.
  Distinguish unobserved directions from weak reception.

- [ ] **Characterize transmitters and interference.** Compare bandwidth, modulation and frequency drift across passes.
  Track persistent terrestrial signals between passes.
  Leave ambiguous transmitter identities unresolved.

- [ ] **Connect distributed receivers.** Upload observations from two stations with distinct identities and clock offsets.
  Retry an interrupted transfer and verify that the archive contains one complete copy.

- [ ] **Compare ground and balloon reception.** Align ground and airborne observations by UTC and receiver position.
  Compare occupancy, noise, reception quality, temperature and oscillator stability.
  Exclude intervals without synchronization or position data.

- [ ] **Publish a reproducible dataset and benchmark.** Include a live recording, analysis settings, hardware details, commands and measured results.
  Reproduce the published figures from a clean checkout.
  Keep synthetic benchmarks separate from field measurements.
