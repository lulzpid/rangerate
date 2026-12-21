import csv
import json
import re
import subprocess
from datetime import datetime, timedelta, timezone
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from skyfield.api import EarthSatellite, load, wgs84

CLI = "target/release/rangerate"
station = json.loads(Path("station.example.json").read_text())
ts = load.timescale(builtin=True)
site = wgs84.latlon(station["latitude_deg"], station["longitude_deg"], station["height_m"])
rng = np.random.default_rng(7)


def adjust(line, **changes):
    columns = {"inclination": (8, 16, "8.4f"), "node": (17, 25, "8.4f"),
               "anomaly": (43, 51, "8.4f"), "motion": (52, 63, "11.8f")}
    for name, change in changes.items():
        a, b, form = columns[name]
        line = line[:a] + format(float(line[a:b]) + change, form) + line[b:]
    digits = sum(int(c) if c.isdigit() else c == "-" for c in line[:68])
    return line[:68] + str(digits % 10)


first, second = station["tle"]
SHIFT = {"anomaly": 0.3, "motion": 0.0006}
OFFSET = 250


def passes(line, count):
    sat = EarthSatellite(first, line, ts=ts)
    begin = datetime(2014, 12, 17, tzinfo=timezone.utc)
    times, events = sat.find_events(site, ts.from_datetime(begin),
                                    ts.from_datetime(begin + timedelta(days=4)), 10)
    rises = [t.utc_datetime() for t, e in zip(times, events) if e == 0]
    sets = [t.utc_datetime() for t, e in zip(times, events) if e == 2]
    return sat, list(zip(rises, sets))[:count]


def write(path, sat, window, offset, noise=5):
    seconds = np.arange(0, (window[1] - window[0]).total_seconds())
    utc = [window[0] + timedelta(seconds=float(s)) for s in seconds]
    top = (sat - site).at(ts.from_datetimes(utc))
    rate = (top.position.km * top.velocity.km_per_s).sum(axis=0) / top.distance().km
    hz = -rate * station["carrier_hz"] / 299792.458 + offset + rng.normal(0, noise, len(utc))
    rows = [{"utc": t.isoformat(), "measured_hz": h, "receiver_error_hz": None}
            for t, h in zip(utc, hz)]
    rows[len(rows) // 3]["measured_hz"] = None
    path.write_text(json.dumps({"station": station, "rows": rows}))
    return str(path)


def fit(*args):
    return subprocess.run([CLI, "fit", *args], capture_output=True, text=True)


def offsets(result):
    return [float(x) for x in re.findall(r"offset (-?[\d.]+) Hz", result.stderr)]


def rms(report, tle, offset):
    out = subprocess.check_output([CLI, "compare", report, str(tle), "--offset-hz", str(offset)],
                                  text=True)
    return [float(row["rms_hz"]) for row in csv.DictReader(out.splitlines())]


with TemporaryDirectory() as tmp:
    tmp = Path(tmp)
    tle = tmp / "fitted.tle"
    truth = adjust(second, **SHIFT)
    sat, windows = passes(truth, 7)
    assert len(windows) == 7
    reports = [write(tmp / f"{i}.json", sat, w, OFFSET) for i, w in enumerate(windows)]
    training, held = reports[:5], reports[6]

    result = fit(*training)
    assert result.returncode == 0, result.stderr
    print(result.stderr, end="")
    tle.write_text(result.stdout)
    fitted = result.stdout.splitlines()
    assert len(fitted) == 2 and fitted[0] == first
    assert abs(float(fitted[1][43:51]) - float(truth[43:51])) < 0.01
    assert abs(float(fitted[1][52:63]) - float(truth[52:63])) < 1e-4
    offset = offsets(result)[0]
    assert abs(offset - OFFSET) < 2
    old, new = rms(held, tle, offset)
    print("Held-out RMS (Hz): old", old, "fitted", new)
    assert old > 100 and new < 7
    assert rms(held, tle, 0)[1] > 200

    varied = [write(tmp / f"v{i}.json", sat, w, 100 * i) for i, w in enumerate(windows[:5])]
    result = fit("--offset", "per-pass", *varied)
    assert result.returncode == 0, result.stderr
    assert np.allclose(offsets(result), np.arange(5) * 100, atol=3)
    shared = fit(*varied)
    after = [float(x) for x in re.findall(r"and ([\d.]+) Hz after", shared.stderr)]
    assert max(after) > 50

    for bad in (training[:1], training[:1] * 3):
        result = fit(*bad)
        print(result.stderr.strip())
        assert result.returncode and not result.stdout
        assert "do not constrain" in result.stderr

    result = fit(*training, "--elements", "mean-anomaly,argument-of-perigee")
    print(result.stderr.strip())
    assert result.returncode and "do not constrain" in result.stderr
    result = fit(training[0], "--elements", "mean-anomaly")
    assert result.returncode == 0, result.stderr

    other = json.loads(Path(training[1]).read_text())
    other["station"]["tle"][1] = truth
    (tmp / "other.json").write_text(json.dumps(other))
    result = fit(training[0], str(tmp / "other.json"))
    assert result.returncode and "Different initial elements" in result.stderr

    moved = adjust(second, **SHIFT, node=0.02, inclination=0.005)
    sat, windows = passes(moved, 7)
    reports = [write(tmp / f"m{i}.json", sat, w, OFFSET) for i, w in enumerate(windows)]
    for extra in ([], ["--elements", "mean-anomaly,mean-motion,inclination,right-ascension"]):
        result = fit(*reports[:5], *extra)
        assert result.returncode == 0, result.stderr
        tle.write_text(result.stdout)
        score = rms(reports[6], tle, offsets(result)[0])
        print("Held-out RMS with plane error (Hz): old", score[0], "fitted", score[1])
        assert score[1] < (7 if extra else score[0])
