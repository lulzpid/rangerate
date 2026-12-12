import { useEffect, useRef } from "react";
export type Row = {
  utc: string;
  predicted_hz: number;
  measured_hz: number | null;
  residual_hz: number | null;
  snr_db: number | null;
  receiver_error_hz: number | null;
  residual_std_hz: number | null;
  bin_half_width_hz: number;
  range_km: number;
  rate_km_s: number;
  azimuth_deg: number;
  elevation_deg: number;
  age_days: number;
  spectrum_db?: number[];
};
export type Report = {
  station: {
    carrier_hz: number;
    latitude_deg: number;
    longitude_deg: number;
    height_m: number;
    receiver_bias_hz: number | null;
    drift_hz_per_s: number | null;
    tle: string[];
  };
  description: string | null;
  start: string;
  rate: number;
  center: number;
  fft: number;
  band: number;
  rows: Row[];
};
export const fmt = (v: number | null, d = 2) =>
  v == null ? "—" : v.toFixed(d);
export const clock = (t: string) => t.slice(11, 19);
type Props = { rows: Row[]; at: number; seek: (i: number) => void };
const cyan = "#5dddef",
  amber = "#ffbb62",
  grid = "#29343c";
export function Plot({
  rows,
  at,
  seek,
  kind,
}: { kind: "shift" | "error" | "snr" } & Props) {
  const ref = useRef<HTMLCanvasElement>(null);
  const shift = kind === "shift",
    snr = kind === "snr";
  const value = (r: Row) =>
    shift ? r.measured_hz : snr ? r.snr_db : r.residual_hz;
  useEffect(() => {
    const canvas = ref.current!;
    function draw() {
      const w = canvas.clientWidth,
        h = canvas.clientHeight,
        d = devicePixelRatio;
      canvas.width = w * d;
      canvas.height = h * d;
      const c = canvas.getContext("2d")!;
      c.scale(d, d);
      const left = 48,
        right = w - 28,
        top = 14,
        bottom = h - 25;
      const x = (i: number) =>
        left + ((right - left) * i) / Math.max(1, rows.length - 1);
      const max = rows.reduce(
        (m, r) =>
          Math.max(
            m,
            Math.abs(value(r) ?? 0),
            shift ? Math.abs(r.predicted_hz) : 0,
          ),
        0.01,
      );
      const step = 10 ** Math.floor(Math.log10(max));
      const bound = (Math.ceil((max / step) * 2) * step) / 2;
      const y = (v: number) =>
        bottom - (bottom - top) * (snr ? v / bound : (1 + v / bound) / 2);
      c.font = "11px ui-monospace,monospace";
      c.fillStyle = "#95a7b5";
      function line(x: number, y: number, X: number, Y: number, color = grid) {
        c.beginPath();
        c.moveTo(x, y);
        c.lineTo(X, Y);
        c.strokeStyle = color;
        c.stroke();
      }
      c.textAlign = "right";
      const count = shift ? 8 : 4;
      for (let j = 0; j <= count; j++) {
        const v = bound * (snr ? j / count : (2 * j) / count - 1);
        line(left, y(v), right, y(v), v === 0 ? "#45555f" : grid);
        c.fillText(
          String(+(shift ? v / 1000 : v).toPrecision(3)),
          left - 9,
          y(v) + 4,
        );
      }
      c.textAlign = "center";
      const ticks = w < 500 ? 3 : 6;
      for (let j = 0; j <= ticks; j++) {
        const i = Math.round((j * (rows.length - 1)) / ticks);
        line(x(i), top, x(i), bottom);
        c.fillText(clock(rows[i].utc), x(i), h - 5);
      }
      function trace(
        get: (r: Row) => number | null,
        color: string,
        dots = false,
      ) {
        c.beginPath();
        let gap = true;
        c.strokeStyle = c.fillStyle = color;
        c.lineWidth = 1.7;
        rows.forEach((r, i) => {
          const v = get(r);
          if (v === null) {
            gap = true;
            return;
          }
          if (dots) {
            if (
              gap ||
              i % Math.max(1, Math.round(rows.length / (w / 10))) === 0
            )
              c.fillRect(x(i) - 1.6, y(v) - 1.6, 3.2, 3.2);
          } else if (gap) {
            c.moveTo(x(i), y(v));
            c.fillRect(x(i) - 1, y(v) - 1, 2, 2);
          } else c.lineTo(x(i), y(v));
          gap = false;
        });
        c.stroke();
        const v = get(rows[at]);
        if (v !== null) {
          c.beginPath();
          c.arc(x(at), y(v), 4, 0, Math.PI * 2);
          c.fill();
          c.strokeStyle = "#11181d";
          c.stroke();
        }
      }
      c.setLineDash([4, 4]);
      line(x(at), top, x(at), bottom, "#8297a2");
      c.setLineDash([]);
      if (shift) trace((r) => r.predicted_hz, cyan);
      trace(value, snr ? cyan : amber, shift);
    }
    const observer = new ResizeObserver(draw);
    observer.observe(canvas);
    draw();
    return () => observer.disconnect();
  }, [at, rows, kind]);
  return (
    <canvas
      className={kind}
      aria-label={kind + " by UTC"}
      ref={ref}
      onPointerMove={(e) => {
        if (e.pointerType === "mouse" || e.buttons)
          seek(
            Math.round(
              ((e.nativeEvent.offsetX - 48) /
                (e.currentTarget.clientWidth - 76)) *
                (rows.length - 1),
            ),
          );
      }}
    />
  );
}
export function Sky({ rows, at }: Props) {
  const pos = (r: Row) => {
    const a = (r.azimuth_deg * Math.PI) / 180,
      radius = ((90 - r.elevation_deg) * 100) / 90;
    return [130 + radius * Math.sin(a), 130 - radius * Math.cos(a)];
  };
  const [x, y] = pos(rows[at]);
  return (
    <svg
      className="sky"
      viewBox="0 0 260 260"
      aria-label="Pass above the local horizon"
    >
      <defs>
        <clipPath id="horizon">
          <circle cx="130" cy="130" r="100" />
        </clipPath>
      </defs>
      <g fill="none" stroke="#33434f">
        {[100, 66.67, 33.33].map((r) => (
          <circle key={r} cx="130" cy="130" r={r} />
        ))}
        {[0, 45, 90, 135].map((a) => (
          <path
            key={a}
            transform={"rotate(" + a + " 130 130)"}
            d="M30 130H230"
            strokeDasharray={a % 90 ? "3 4" : ""}
          />
        ))}
      </g>
      <g fill="#a1b4c1" textAnchor="middle" fontSize="11">
        <text x="130" y="19">
          N
        </text>
        <text x="130" y="249">
          S
        </text>
        <text x="14" y="134">
          W
        </text>
        <text x="246" y="134">
          E
        </text>
        <text x="144" y="63">
          30°
        </text>
        <text x="144" y="97">
          60°
        </text>
      </g>
      <g clipPath="url(#horizon)">
        <polyline
          points={rows.map(pos).join(" ")}
          fill="none"
          stroke={cyan}
          strokeWidth="1.8"
          strokeDasharray="4 4"
        />
        <polyline
          points={rows
            .slice(0, at + 1)
            .map(pos)
            .join(" ")}
          fill="none"
          stroke={cyan}
          strokeWidth="2"
        />
        <circle cx={x} cy={y} r="10" fill={amber} opacity=".18" />
        <circle cx={x} cy={y} r="4" fill={amber} />
      </g>
    </svg>
  );
}
export function Spectrum({
  data,
  at,
  seek,
}: {
  data: Report;
  at: number;
  seek: Props["seek"];
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  const { rows, band } = data;
  const bins = rows[at].spectrum_db;
  useEffect(() => {
    if (!bins) return;
    const c = ref.current!.getContext("2d")!;
    rows.forEach((r, i) =>
      r.spectrum_db?.forEach((db, j) => {
        c.fillStyle =
          db > 27 ? amber : "hsl(192 70% " + Math.min(75, 5 + db * 2) + "%)";
        c.fillRect(j, i, 1, 1);
      }),
    );
  }, [rows, bins?.length]);
  if (!bins) return <p>Run analysis again to add spectrum data.</p>;
  return (
    <>
      <h2>
        FFT peak power <small>dB above noise · 0–60</small>
      </h2>
      <svg
        viewBox={"0 0 " + bins.length + " 60"}
        preserveAspectRatio="none"
        className="fft"
      >
        <polyline
          fill="none"
          stroke={cyan}
          strokeWidth=".7"
          points={bins.map((v, i) => i + "," + (60 - v)).join(" ")}
        />
      </svg>
      <div className="axis">
        <span>−{band} Hz</span>
        <span>Carrier</span>
        <span>+{band} Hz</span>
      </div>
      <h2>
        Waterfall <small>Time increases downwards</small>
      </h2>
      <div className="water">
        <canvas
          ref={ref}
          width={bins.length}
          height={rows.length}
          onPointerDown={(e) =>
            seek(
              Math.floor(
                (e.nativeEvent.offsetY / e.currentTarget.clientHeight) *
                  rows.length,
              ),
            )
          }
        />
        <i style={{ top: (100 * (at + 0.5)) / rows.length + "%" }} />
      </div>
    </>
  );
}
