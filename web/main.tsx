import { useState, useEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import {
  Orbit,
  Activity,
  AudioLines,
  Archive,
  Download,
  FolderOpen,
  Play,
  Pause,
  SkipBack,
  SkipForward,
  RadioTower,
  FlaskConical,
  Satellite,
  RefreshCw,
} from "lucide-react";
import {
  Plot,
  Spectrum,
  Sky,
  fmt,
  clock,
  type Report,
  type Row,
} from "./plots";
const tabs = {
  Doppler: Activity,
  Spectrum: AudioLines,
  Orbital: Orbit,
  Station: RadioTower,
  Experiments: FlaskConical,
  Archive,
};
type Tab = keyof typeof tabs;
function exportCsv(rows: Row[]) {
  const keys = (Object.keys(rows[0]) as (keyof Row)[]).filter(
    (k) => k !== "spectrum_db",
  );
  const csv = [
    keys.join(","),
    ...rows.map((r) => keys.map((k) => r[k]).join(",")),
  ].join("\n");
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([csv], { type: "text/csv" }));
  a.download = "rangerate-" + rows[0].utc.slice(0, 10) + ".csv";
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
function metric(
  name: string,
  v: number | null,
  unit: string,
  d = 2,
  color = "",
) {
  return (
    <div>
      <dt>{name}</dt>
      <dd className={color}>
        {fmt(v, d)} <small>{unit}</small>
      </dd>
    </div>
  );
}
function Summary({ data }: { data: Report }) {
  const a = data.rows.flatMap((r) =>
    r.residual_hz === null ? [] : [r.residual_hz],
  );
  const mean = a.length ? a.reduce((s, v) => s + v, 0) / a.length : null;
  const rms = a.length
    ? Math.sqrt(a.reduce((s, v) => s + v * v, 0) / a.length)
    : null;
  return (
    <>
      <h2>Pass statistics</h2>
      <dl>
        {metric("Detections", a.length, "/ " + data.rows.length, 0)}
        {metric("Mean residual", mean, "Hz")}
        {metric("RMS residual", rms, "Hz")}
      </dl>
      <h2>Signal-to-noise ratio · dB</h2>
    </>
  );
}
function Console({ data, tab }: { data: Report; tab: Tab }) {
  const { rows, station: s } = data;
  const [at, set] = useState(Math.floor(rows.length / 2)),
    [play, toggle] = useState(false),
    [speed, scale] = useState(1);
  const last = rows.length - 1,
    r = rows[at];
  const seek = (i: number) => {
    toggle(false);
    set(Math.max(0, Math.min(last, i)));
  };
  useEffect(() => {
    if (!play) return;
    const start = performance.now(),
      initial = at;
    const id = setInterval(() => {
      const next =
        initial +
        Math.floor(
          ((performance.now() - start) * speed * data.rate) / 1000 / data.fft,
        );
      set(Math.min(next, last));
      if (next >= last) toggle(false);
    }, 40);
    return () => clearInterval(id);
  }, [play, speed]);
  const props = { rows, at, seek };
  return (
    <>
      <div className="headline">
        <div>
          <h1>
            {tab === "Doppler" ? "Doppler analysis" : tab}{" "}
            <em>
              {/synthetic/i.test(data.description ?? "")
                ? "Synthetic"
                : "Replay"}
            </em>
          </h1>
          <p>
            <Satellite size={16} /> NORAD {s.tle[0].slice(2, 7)} <b>·</b>{" "}
            {fmt(s.carrier_hz / 1e6, 3)} MHz <b>·</b> {data.start.slice(0, 10)}{" "}
            <b>·</b> {clock(data.start)} – {clock(rows[last].utc)} UTC
          </p>
        </div>
        <button onClick={() => exportCsv(rows)}>
          <Download />
          Export CSV
        </button>
      </div>
      <dl className="metrics">
        {metric("Predicted shift", r.predicted_hz, "Hz", 2, "cyan")}
        {metric("Measured shift", r.measured_hz, "Hz", 2, "amber")}
        {metric("Residual", r.residual_hz, "Hz")}
        {metric("SNR", r.snr_db, "dB", 1)}
        {metric("Oscillator drift", s.drift_hz_per_s, "Hz/s", 3)}
        {metric("TLE age", r.age_days * 24, "h")}
        {metric("Residual σ · 9 frames", r.residual_std_hz, "Hz", 3)}
      </dl>
      <div className="layout">
        <section>
          {tab === "Doppler" && (
            <>
              <h2>
                Frequency shift <small>kHz</small>
                <span className="legend">
                  <span className="cyan">━ Predicted</span>
                  <span className="amber">▪ Measured</span>
                </span>
              </h2>
              <Plot {...props} kind="shift" />
              <h2>
                Residual error <small>Hz</small>
                <small className="end">
                  {r.receiver_error_hz == null
                    ? "No correction"
                    : "Receiver correction " + fmt(r.receiver_error_hz) + " Hz"}
                </small>
              </h2>
              <Plot {...props} kind="error" />
            </>
          )}
          {tab === "Spectrum" && <Spectrum data={data} at={at} seek={seek} />}
          {tab === "Orbital" && (
            <>
              <h2>
                Local sky track <small>Azimuth / elevation</small>
              </h2>
              <div className="large">
                <Sky {...props} />
              </div>
            </>
          )}
          {tab === "Experiments" && (
            <>
              <Summary data={data} />
              <Plot {...props} kind="snr" />
              <h2>Residual error · Hz</h2>
              <Plot {...props} kind="error" />
            </>
          )}
          {tab === "Station" && (
            <>
              <h2>Receiver configuration</h2>
              <dl>
                {metric("Latitude", s.latitude_deg, "°", 5)}
                {metric("East longitude", s.longitude_deg, "°", 5)}
                {metric("Height", s.height_m, "m")}
                {metric("Center frequency", data.center, "Hz", 0)}
                {metric("Sample rate", data.rate, "S/s", 0)}
                {metric("FFT size", data.fft, "", 0)}
                {metric("Receiver bias", s.receiver_bias_hz, "Hz")}
                {metric("Search half-width", data.band, "Hz", 0)}
              </dl>
              <h2>Orbital elements</h2>
              <pre>{s.tle.join("\n")}</pre>
              <p>{data.description}</p>
            </>
          )}
        </section>
        <aside>
          <h2>
            <Orbit />
            Pass geometry
          </h2>
          {tab !== "Orbital" && <Sky {...props} />}
          <dl>
            {metric("Azimuth", r.azimuth_deg, "°", 1)}
            {metric("Elevation", r.elevation_deg, "°", 1)}
            {metric("Range", r.range_km, "km", 1)}
            {metric("Range rate", r.rate_km_s, "km/s", 3)}
          </dl>
          <h2>Measurement limits</h2>
          <div className="pair">
            FFT half-bin <code>±{fmt(r.bin_half_width_hz)} Hz</code>
          </div>
          <div className="pair">
            Receiver error{" "}
            <code>
              {r.receiver_error_hz == null
                ? "Unknown"
                : fmt(r.receiver_error_hz) + " Hz"}
            </code>
          </div>
        </aside>
      </div>
      <footer>
        <button aria-label="First frame" onClick={() => seek(0)}>
          <SkipBack />
        </button>
        <button
          className="play"
          aria-label={play ? "Pause" : "Play"}
          onClick={() => {
            if (at === last) set(0);
            toggle(!play);
          }}
        >
          {play ? <Pause /> : <Play />}
        </button>
        <button aria-label="Last frame" onClick={() => seek(last)}>
          <SkipForward />
        </button>
        <time>{new Date(r.utc).toISOString().slice(11, 23)} UTC</time>
        <input
          type="range"
          min={0}
          max={last}
          value={at}
          aria-label="Frame"
          onChange={(e) => seek(+e.target.value)}
        />
        <code>
          {at + 1} / {rows.length}
        </code>
        <select
          aria-label="Replay speed"
          value={speed}
          onChange={(e) => scale(+e.target.value)}
        >
          {[1, 2, 5, 10].map((x) => (
            <option key={x} value={x}>
              {x}×
            </option>
          ))}
        </select>
      </footer>
    </>
  );
}
import { z } from "zod";
const num = z.number(),
  optional = num.nullable(),
  utc = z.iso.datetime();
const schema = z.object({
  start: utc,
  description: z.string().nullable(),
  rate: num.positive(),
  center: num,
  fft: num.positive(),
  band: num.positive(),
  station: z.object({
    carrier_hz: num,
    latitude_deg: num,
    longitude_deg: num,
    height_m: num,
    receiver_bias_hz: optional,
    drift_hz_per_s: optional,
    tle: z.array(z.string()).length(2),
  }),
  rows: z
    .array(
      z.object({
        utc,
        predicted_hz: num,
        measured_hz: optional,
        residual_hz: optional,
        snr_db: optional,
        receiver_error_hz: optional,
        residual_std_hz: optional,
        bin_half_width_hz: num,
        range_km: num,
        rate_km_s: num,
        azimuth_deg: num,
        elevation_deg: num,
        age_days: num,
        spectrum_db: z.array(num).max(384).optional(),
      }),
    )
    .min(1),
});
function App() {
  const [tab, change] = useState<Tab>("Doppler"),
    [data, load] = useState<Report>(),
    [list, update] = useState<string[]>([]),
    [error, warn] = useState("");
  const file = useRef<HTMLInputElement>(null),
    version = useRef(0);
  async function open(source: Promise<unknown>) {
    const id = ++version.current;
    try {
      const report = schema.parse(await source);
      if (id !== version.current) return;
      load(report);
      warn("");
      change("Doppler");
    } catch {
      if (id === version.current)
        warn("Cannot open the report. Select a RangeRate analysis JSON file.");
    }
  }
  async function refresh(first = false) {
    try {
      if (location.protocol === "file:") return;
      const response = await fetch("/api/observations", { cache: "no-store" });
      if (!response.ok) throw Error("Archive unavailable");
      const names: string[] = await response.json();
      update(names);
      if (first && names.length && !version.current) await select(names[0]);
    } catch (e) {
      warn(String(e));
    }
  }
  function select(name: string) {
    return open(
      fetch(
        "/api/observations/" +
          name.split("/").map(encodeURIComponent).join("/"),
        { cache: "no-store" },
      ).then((r) => r.json()),
    );
  }
  useEffect(() => {
    refresh(true);
  }, []);
  return (
    <>
      <header>
        <div>
          <strong>
            <Orbit />
            RangeRate
          </strong>
          <nav>
            {(Object.keys(tabs) as Tab[]).map((name) => {
              const Icon = tabs[name];
              return (
                <button
                  key={name}
                  disabled={!data && name !== "Archive"}
                  className={name === (data ? tab : "Archive") ? "active" : ""}
                  onClick={() => change(name)}
                >
                  <Icon />
                  {name}
                </button>
              );
            })}
          </nav>
          <button onClick={() => file.current?.click()}>
            <FolderOpen />
            Open JSON
          </button>
          <input
            hidden
            type="file"
            accept=".json"
            ref={file}
            onChange={(e) => {
              const f = e.target.files?.[0];
              if (f) open(f.text().then(JSON.parse));
              e.target.value = "";
            }}
          />
        </div>
      </header>
      <main>
        {error && (
          <p role="alert" className="amber">
            {error}
          </p>
        )}
        {data && tab !== "Archive" ? (
          <Console key={version.current} data={data} tab={tab} />
        ) : (
          <>
            <h1>Observation archive</h1>
            <p>
              Open a RangeRate JSON report or select an archived observation.
            </p>
            {location.protocol !== "file:" && (
              <button onClick={() => refresh()}>
                <RefreshCw />
                Refresh
              </button>
            )}
            {list.map((name) => (
              <button className="item" key={name} onClick={() => select(name)}>
                <Activity />
                {name}
              </button>
            ))}
          </>
        )}
      </main>
    </>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
