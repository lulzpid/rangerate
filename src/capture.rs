use super::*;
use serde_json::json;
use std::process::Command;

#[derive(clap::Args)]
pub struct Options {
    directory: PathBuf,
    #[arg(long, default_value_t = 240000)]
    rate: u32,
    #[arg(long)]
    center: u32,
    #[arg(long, default_value_t = 60)]
    seconds: u32,
    /// Wait for the next rise across this elevation in degrees.
    #[arg(long)]
    rise: Option<f64>,
}
fn next(orbit: &Orbit, start: DateTime<Utc>, limit: f64) -> Result<DateTime<Utc>> {
    ensure!((0.0..90.).contains(&limit), "Invalid elevation");
    let mut below = orbit.at(start)?.elevation_deg < limit;
    for i in 1..=8640 {
        let t = start + Duration::seconds(i * 10);
        let el = orbit.at(t)?.elevation_deg;
        if below && el >= limit {
            for j in (0..10).rev() {
                let at = t - Duration::seconds(j);
                if orbit.at(at)?.elevation_deg >= limit {
                    return Ok(at);
                }
            }
        }
        below = el < limit;
    }
    anyhow::bail!("No rise in the next 24 hours")
}
pub fn run(orbit: &Orbit, o: Options) -> Result<()> {
    let count = o
        .seconds
        .checked_mul(o.rate)
        .context("Sample count overflow")?;
    ensure!(
        count >= 65536
            && count <= i32::MAX as u32
            && (orbit.station.carrier_hz - o.center as f64).abs() + 15010. < o.rate as f64 / 2.,
        "Check duration, sample rate and center frequency"
    );
    if let Some(limit) = o.rise {
        let at = next(orbit, Utc::now(), limit)?;
        eprintln!("Next rise {at}");
        if let Ok(delay) = (at - Utc::now()).to_std() {
            std::thread::sleep(delay)
        }
    }
    fs::create_dir_all(&o.directory)?;
    let dir = o
        .directory
        .join(Utc::now().format("%Y%m%dT%H%M%S%.3fZ").to_string());
    fs::create_dir(&dir)?;
    let base = dir.join("iq");
    let s = &orbit.station;
    fs::write(dir.join("station.json"), serde_json::to_vec_pretty(s)?)?;
    let data = suffix(&base, ".sigmf-data");
    let start = Utc::now();
    let status = Command::new("rtl_sdr")
        .arg("-f")
        .arg(o.center.to_string())
        .arg("-s")
        .arg(o.rate.to_string())
        .arg("-n")
        .arg(count.to_string())
        .arg(&data)
        .status()
        .context("Install rtl_sdr and check PATH")?;
    ensure!(
        status.success() && fs::metadata(&data)?.len() == u64::from(count) * 2,
        "Incomplete RTL-SDR capture"
    );
    let meta = json!({"global":{"core:version":"1.2.0","core:datatype":"cu8","core:sample_rate":o.rate,"core:hw":"RTL-SDR","core:geolocation":{"type":"Point","coordinates":[s.longitude_deg,s.latitude_deg,s.height_m]},"core:description":"UTC estimates process start. Receiver latency is unknown."},"captures":[{"core:sample_start":0,"core:datetime":start.to_rfc3339_opts(chrono::SecondsFormat::Micros,true),"core:frequency":o.center}],"annotations":[]});
    fs::write(
        suffix(&base, ".sigmf-meta"),
        serde_json::to_vec_pretty(&meta)?,
    )?;
    analyze(orbit, &base, 65536, 15000.)
}
#[test]
fn finds_rise() {
    let orbit =
        Orbit::new(serde_json::from_str(include_str!("../station.example.json")).unwrap()).unwrap();
    let start = "2014-12-16T00:00:00Z".parse().unwrap();
    let at = next(&orbit, start, 10.).unwrap();
    assert!(orbit.at(at).unwrap().elevation_deg >= 10.);
    assert!(orbit.at(at - Duration::seconds(1)).unwrap().elevation_deg < 10.);
    assert!(next(&orbit, start, 90.).is_err());
}
