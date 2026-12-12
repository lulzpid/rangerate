import csv
import json
import subprocess
import time
from datetime import datetime, timedelta, timezone
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from skyfield.api import EarthSatellite, load, wgs84

station = json.loads(Path("station.example.json").read_text())
ts = load.timescale(builtin=True)
sat = EarthSatellite(*station["tle"], ts=ts)
site = wgs84.latlon(station["latitude_deg"], station["longitude_deg"], station["height_m"])
epoch = datetime(2014, 12, 16, tzinfo=timezone.utc)
times, events = sat.find_events(site, ts.from_datetime(epoch),
                                ts.from_datetime(epoch + timedelta(days=1)), altitude_degrees=10)
peak = times[events == 1][0].utc_datetime().replace(microsecond=0)
start = peak - timedelta(seconds=90)
duration = 180
rate = 65536
n = 8192
carrier = station["carrier_hz"]


def reference(seconds):
    t = ts.from_datetimes([start + timedelta(seconds=float(x)) for x in seconds])
    top = (sat - site).at(t)
    velocity = (top.position.km * top.velocity.km_per_s).sum(axis=0) / top.distance().km
    return -velocity * carrier / 299792.458


dest = Path("observations/synthetic")
dest.mkdir(parents=True, exist_ok=True)
base = dest / "demo"
station.update(receiver_bias_hz=32, drift_hz_per_s=0.25)
config = dest / "station.json"
config.write_text(json.dumps(station))
cli = ["target/release/rangerate", "--station", str(config)]
output = subprocess.check_output(cli + ["predict", start.isoformat(), str(duration)], text=True)
predicted = np.array([float(row["predicted_hz"]) for row in csv.DictReader(output.splitlines())])
expected = reference(range(duration))
assert expected.min() < 0 < expected.max()
error = abs(expected - predicted).max()
print("Maximum Skyfield difference (Hz)", error)
assert error < 2

meta = {"global": {"core:version": "1.2.0", "core:datatype": "cu8", "core:sample_rate": rate,
                   "core:description": "Synthetic Skyfield pass with a simulated receiver"},
        "captures": [{"core:datetime": start.strftime("%Y-%m-%dT%H:%M:%S.000Z"),
                      "core:frequency": carrier - 12000, "core:sample_start": 0}],
        "annotations": []}
base.with_suffix(".sigmf-meta").write_text(json.dumps(meta))
rng = np.random.default_rng(123)
phase = 0
with base.with_suffix(".sigmf-data").open("wb") as data:
    shifts = reference(np.arange(duration + 1))
    for second in range(duration):
        t = np.arange(rate) / rate
        freq = 12000 + shifts[second] + t * np.diff(shifts)[second] + 32 + 0.25 * (second + t)
        angles = phase + np.cumsum(freq) * 2 * np.pi / rate
        phase = angles[-1] % (2 * np.pi)
        iq = 127.5 + 55 * np.column_stack((np.cos(angles), np.sin(angles)))
        np.clip(iq + rng.normal(0, 6, iq.shape), 0, 255).round().astype("u1").tofile(data)
before = time.perf_counter()
cmd = cli + ["analyze", str(base), "--fft", str(n), "--band", "10000"]
subprocess.run(cmd, check=True)
print("Analysis elapsed (s)", time.perf_counter() - before)
rows = json.loads(base.with_suffix(".json").read_text())["rows"]
assert len(rows) == duration * rate // n
residual = max(abs(r["residual_hz"]) for r in rows)
print("Maximum calibrated residual (Hz)", residual)
assert residual < 3
assert all(row["snr_db"] > 30 for row in rows)
bad = subprocess.run(cmd[:-1] + ["25000"], capture_output=True)
assert bad.returncode and b"outside capture" in bad.stderr

for row in rows[::60]:
    spectrum = row["spectrum_db"]
    assert len(spectrum) == 384
    peak = np.argmax(spectrum)
    offset = (peak + 0.5) * 20000 / len(spectrum) - 10000
    assert abs(offset - row["measured_hz"]) < 60


with TemporaryDirectory() as tmp:
    path = Path(tmp) / "alternate.tle"
    first, second = station["tle"]
    changed = first[:20] + "349" + first[23:68]
    checksum = sum(int(c) if c.isdigit() else c == "-" for c in changed) % 10
    path.write_text(f"{changed}{checksum}\n{second}\n")
    compare = [cli[0], "compare", str(base.with_suffix(".json")), str(path)]
    original, alternate = csv.DictReader(subprocess.check_output(compare, text=True).splitlines())
    assert abs(float(alternate["mean_age_days"]) - float(original["mean_age_days"]) - 1) < 1e-8
    errors = np.array([row["residual_hz"] for row in rows])
    assert abs(float(original["rms_hz"]) - np.sqrt(np.mean(errors**2))) < 1e-8
    assert abs(float(original["centered_rms_hz"]) - np.std(errors)) < 1e-8
    assert float(alternate["rms_hz"]) > 100
    path.write_text(path.read_text().replace("25544", "25545"))
    invalid = subprocess.run(compare, capture_output=True)
    assert invalid.returncode and b"Different satellite" in invalid.stderr
