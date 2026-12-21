mod archive;
mod capture;
mod compare;
mod fit;
mod orbit;
mod signal;
use anyhow::{ensure, Context, Result};
use chrono::{DateTime, Duration, Utc};
use clap::{Parser, Subcommand};
use orbit::{Orbit, Prediction};
use serde::Serialize;
use serde_json::Value;
use std::{
    fs::{self, File},
    io::{BufReader, Read},
    path::{Path, PathBuf},
};

#[derive(Parser)]
struct Args {
    #[arg(short, long)]
    station: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Score the original TLE and optional alternative TLE pairs against one report.
    Compare {
        report: PathBuf,
        elements: Vec<PathBuf>,
        /// Subtract a known frequency offset, such as the offset from a fit.
        #[arg(long, default_value_t = 0., allow_negative_numbers = true)]
        offset_hz: f64,
    },
    /// Adjust the original TLE to several passes and print the new TLE.
    Fit(fit::Options),
    /// Serve completed observations on localhost.
    Serve {
        #[arg(default_value = "observations")]
        directory: PathBuf,
        #[arg(long, default_value_t = 8787)]
        port: u16,
        #[arg(long, default_value = "web/dist/index.html")]
        dashboard: PathBuf,
    },
    /// Export orbital predictions at one-second intervals.
    Predict { start: DateTime<Utc>, seconds: u32 },
    /// Analyze a single SigMF capture. Supply the path without its suffix.
    Analyze {
        base: PathBuf,
        #[arg(long, default_value_t = 65536)]
        fft: usize,
        #[arg(long, default_value_t = 15000.)]
        band: f64,
    },
    /// Record immediately or wait for the next pass.
    Record(capture::Options),
}
fn main() -> Result<()> {
    let args = Args::parse();
    let station = || {
        Orbit::new(serde_json::from_slice(&fs::read(
            args.station.as_ref().context("Supply --station FILE")?,
        )?)?)
    };
    match args.command {
        Command::Compare {
            report,
            elements,
            offset_hz,
        } => compare::run(report, elements, offset_hz)?,
        Command::Fit(options) => fit::run(options)?,
        Command::Serve {
            directory,
            port,
            dashboard,
        } => archive::serve(directory, port, dashboard)?,
        Command::Predict { start, seconds } => {
            let orbit = station()?;
            ensure!(seconds > 0, "Duration must be positive");
            let mut csv = csv::Writer::from_writer(std::io::stdout());
            for i in 0..seconds {
                csv.serialize(orbit.at(start + Duration::seconds(i.into()))?)?;
            }
            csv.flush()?;
        }
        Command::Analyze { base, fft, band } => analyze(&station()?, &base, fft, band)?,
        Command::Record(options) => capture::run(&station()?, options)?,
    }
    Ok(())
}
fn suffix(base: &Path, ext: &str) -> PathBuf {
    let mut p = base.as_os_str().to_owned();
    p.push(ext);
    p.into()
}
#[derive(Serialize)]
struct Row {
    #[serde(flatten)]
    prediction: Prediction,
    spectrum_db: Vec<u8>,
    measured_hz: Option<f64>,
    residual_hz: Option<f64>,
    snr_db: Option<f64>,
    receiver_error_hz: Option<f64>,
    residual_std_hz: Option<f64>,
    bin_half_width_hz: f64,
}
fn analyze(orbit: &Orbit, base: &Path, n: usize, band: f64) -> Result<()> {
    let meta: Value = serde_json::from_slice(&fs::read(suffix(base, ".sigmf-meta"))?)?;
    let g = &meta["global"];
    let c = &meta["captures"][0];
    ensure!(
        g["core:datatype"] == "cu8"
            && meta["captures"].as_array().map(Vec::len) == Some(1)
            && c["core:sample_start"] == 0,
        "Expected one cu8 capture at sample zero"
    );
    for (obj, key, default) in [
        (g, "core:num_channels", 1),
        (g, "core:offset", 0),
        (g, "core:trailing_bytes", 0),
        (c, "core:header_bytes", 0),
    ] {
        ensure!(
            obj.get(key).is_none_or(|v| v == default),
            "Unsupported {key}"
        );
    }
    let rate = g["core:sample_rate"]
        .as_f64()
        .context("Missing sample rate")?;
    ensure!(
        rate.fract() == 0. && rate > 0. && rate <= u32::MAX as f64,
        "Invalid sample rate"
    );
    let center = c["core:frequency"]
        .as_f64()
        .context("Missing center frequency")?;
    let start: DateTime<Utc> = serde_json::from_value(c["core:datetime"].clone())?;
    let mut spec = signal::Spectrum::new(n, rate as u32)?;
    let mut buf = vec![0; 2 * n];
    let mut file = BufReader::new(File::open(suffix(base, ".sigmf-data"))?);
    let size = file.get_ref().metadata()?.len();
    ensure!(
        size % 2 == 0 && size >= buf.len() as u64,
        "Truncated I/Q pair or insufficient samples"
    );
    let mut rows = Vec::new();
    let s = &orbit.station;
    for i in 0..size / buf.len() as u64 {
        file.read_exact(&mut buf)?;
        let t = (i as f64 + 0.5) * n as f64 / rate;
        let prediction = orbit.at(start + Duration::nanoseconds((t * 1e9).round() as i64))?;
        let receiver_error_hz = match (s.receiver_bias_hz, s.drift_hz_per_s) {
            (None, None) => None,
            (bias, drift) => Some(bias.unwrap_or_default() + t * drift.unwrap_or_default()),
        };
        let offset = s.carrier_hz - center;
        let (measured_hz, snr_db) = spec
            .measure(&buf, offset, band)?
            .map(|(f, snr)| (f - offset, snr))
            .unzip();
        let residual_hz = measured_hz
            .map(|f| f - prediction.predicted_hz - receiver_error_hz.unwrap_or_default());
        rows.push(Row {
            prediction,
            spectrum_db: spec.trace(),
            measured_hz,
            residual_hz,
            snr_db,
            receiver_error_hz,
            residual_std_hz: None,
            bin_half_width_hz: spec.resolution / 2.,
        });
    }
    for i in 8..rows.len() {
        rows[i].residual_std_hz = scatter(rows[i - 8..=i].iter().map(|r| r.residual_hz));
    }
    #[derive(Serialize)]
    struct Report<'a> {
        description: Option<&'a str>,
        start: DateTime<Utc>,
        rows: &'a [Row],
        station: &'a orbit::Station,
        rate: f64,
        center: f64,
        fft: usize,
        band: f64,
    }
    let json = serde_json::to_string(&Report {
        description: g["core:description"].as_str(),
        start,
        rows: &rows,
        station: s,
        rate,
        center,
        fft: n,
        band,
    })?;
    fs::write(
        suffix(base, ".html"),
        include_str!("report.html").replace("__DATA__", &json.replace('<', "\\u003c")),
    )?;
    let temp = suffix(base, &format!(".json.{}.tmp", std::process::id()));
    let mut output = File::create_new(&temp)?;
    std::io::Write::write_all(&mut output, json.as_bytes())?;
    drop(output);
    fs::rename(temp, suffix(base, ".json"))?;
    println!(
        "{} frames, {} detections, {} unused samples",
        rows.len(),
        rows.iter().filter(|r| r.measured_hz.is_some()).count(),
        size / 2 % n as u64
    );
    Ok(())
}

fn scatter(samples: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    let mut mean = 0.;
    let mut m2 = 0.;
    let mut n = 0.;
    for value in samples {
        let x = value?;
        n += 1.;
        let d = x - mean;
        mean += d / n;
        m2 += d * (x - mean);
    }
    (n > 1.).then(|| (m2 / (n - 1.)).sqrt())
}

#[test]
fn residual_scatter_requires_continuous_data() {
    assert_eq!(
        scatter([Some(1.), Some(2.), Some(3.)].into_iter()),
        Some(1.)
    );
    assert_eq!(scatter([Some(1.), None, Some(3.)].into_iter()), None);
}
