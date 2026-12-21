use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Observation {
    pub station: orbit::Station,
    rows: Vec<Frame>,
}

#[derive(Deserialize)]
struct Frame {
    utc: DateTime<Utc>,
    measured_hz: Option<f64>,
    receiver_error_hz: Option<f64>,
}

impl Observation {
    pub fn load(path: &Path) -> Result<Self> {
        let file = File::open(path).with_context(|| path.display().to_string())?;
        Ok(serde_json::from_reader(BufReader::new(file))?)
    }
    pub fn detections(&self) -> impl Iterator<Item = (DateTime<Utc>, f64)> + '_ {
        self.rows.iter().filter_map(|row| {
            let hz = row.measured_hz? - row.receiver_error_hz.unwrap_or_default();
            Some((row.utc, hz))
        })
    }
}

#[derive(Serialize)]
struct Score {
    epoch: String,
    mean_age_days: f64,
    detections: usize,
    mean_residual_hz: f64,
    rms_hz: f64,
    centered_rms_hz: f64,
}

fn score(data: &Observation, tle: [String; 2], offset_hz: f64) -> Result<Score> {
    let epoch = tle[0].get(18..32).context("Invalid epoch")?.to_owned();
    for (original, candidate) in data.station.tle.iter().zip(&tle) {
        ensure!(
            candidate.get(2..7) == original.get(2..7),
            "Different satellite"
        );
    }
    let orbit = Orbit::new(orbit::Station {
        tle,
        ..data.station.clone()
    })?;
    let mut detections = 0;
    let (mut age, mut mean, mut sum) = (0., 0., 0.);
    for (utc, hz) in data.detections() {
        let p = orbit.at(utc)?;
        let error = hz - offset_hz - p.predicted_hz;
        detections += 1;
        let delta = error - mean;
        mean += delta / detections as f64;
        sum += delta * (error - mean);
        age += p.age_days;
    }
    ensure!(detections > 0, "No detected carrier");
    let centered_rms_hz = (sum / detections as f64).sqrt();
    Ok(Score {
        epoch,
        mean_age_days: age / detections as f64,
        detections,
        mean_residual_hz: mean,
        rms_hz: mean.hypot(centered_rms_hz),
        centered_rms_hz,
    })
}

pub fn run(report: PathBuf, elements: Vec<PathBuf>, offset_hz: f64) -> Result<()> {
    let data = Observation::load(&report)?;
    let mut scores = vec![score(&data, data.station.tle.clone(), offset_hz)?];
    for path in elements {
        let text = fs::read_to_string(path)?;
        let lines: Vec<_> = text.lines().filter(|l| !l.is_empty()).collect();
        ensure!(
            lines.len().is_multiple_of(2) && !lines.is_empty(),
            "Supply pairs of TLE lines"
        );
        for pair in lines.as_chunks::<2>().0 {
            scores.push(score(
                &data,
                [pair[0].to_string(), pair[1].to_string()],
                offset_hz,
            )?);
        }
    }
    let mut csv = csv::Writer::from_writer(std::io::stdout());
    for row in scores {
        csv.serialize(row)?;
    }
    csv.flush()?;
    Ok(())
}
