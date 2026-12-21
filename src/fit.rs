use super::*;
use clap::ValueEnum;
use compare::Observation;
use orbit::Element;

#[derive(clap::Args)]
pub struct Options {
    /// JSON reports of the passes to fit.
    #[arg(required = true)]
    reports: Vec<PathBuf>,
    /// Elements to adjust.
    #[arg(long, value_enum, value_delimiter = ',', default_values = ["mean-anomaly", "mean-motion"])]
    elements: Vec<Element>,
    /// Estimate one frequency offset for all passes or one for each pass.
    #[arg(long, value_enum, default_value = "shared")]
    offset: Offset,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Offset {
    Shared,
    PerPass,
}

// Above this inflation, two parameters have almost the same effect on the data.
const MAX_INFLATION: f64 = 1e5;
const MAX_STEPS: usize = 50;

struct Fit {
    tle: [String; 2],
    offsets: Vec<f64>,
    changes: Vec<f64>,
    errors: Vec<f64>,
}

fn residuals(passes: &[Observation], change: &[(Element, f64)]) -> Result<Vec<Vec<f64>>> {
    passes
        .iter()
        .map(|pass| {
            let orbit = Orbit::adjusted(pass.station.clone(), change)?;
            pass.detections()
                .map(|(utc, hz)| Ok(hz - orbit.at(utc)?.predicted_hz))
                .collect()
        })
        .collect()
}

fn rms(values: &[f64], offset: f64) -> f64 {
    (values.iter().map(|v| (v - offset).powi(2)).sum::<f64>() / values.len() as f64).sqrt()
}

fn invert(mut a: Vec<Vec<f64>>) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    for (i, row) in a.iter_mut().enumerate() {
        row.extend((0..n).map(|j| f64::from(i == j)));
    }
    for i in 0..n {
        let pivot = a[i][i];
        if pivot.is_nan() || pivot <= 1e-12 {
            return None;
        }
        a[i].iter_mut().for_each(|v| *v /= pivot);
        let source = a[i].clone();
        for (j, row) in a.iter_mut().enumerate() {
            if i != j {
                let factor = row[i];
                row.iter_mut()
                    .zip(&source)
                    .for_each(|(v, s)| *v -= factor * s);
            }
        }
    }
    Some(a.into_iter().map(|row| row[n..].to_vec()).collect())
}

fn solve(passes: &[Observation], elements: &[Element], mode: Offset) -> Result<Fit> {
    let slots = match mode {
        Offset::Shared => 1,
        Offset::PerPass => passes.len(),
    };
    let slot = |pass: usize| if slots == 1 { 0 } else { pass };
    let size = elements.len() + slots;
    let pair = |x: &[f64]| -> Vec<_> { elements.iter().copied().zip(x.iter().copied()).collect() };
    let errors = |x: &[f64]| -> Result<Vec<f64>> {
        Ok(residuals(passes, &pair(x))?
            .into_iter()
            .enumerate()
            .flat_map(|(i, pass)| {
                let offset = x[elements.len() + slot(i)];
                pass.into_iter().map(move |v| v - offset)
            })
            .collect())
    };
    let cost = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();

    let mut x = vec![0.; size];
    let mut r = errors(&x)?;
    ensure!(
        r.len() > size,
        "Too few detections to fit {size} parameters"
    );
    for _ in 0..MAX_STEPS {
        let mut columns = Vec::with_capacity(size);
        for i in 0..size {
            let h = elements.get(i).map_or(1., |e| e.step());
            let (mut low, mut high) = (x.clone(), x.clone());
            low[i] -= h;
            high[i] += h;
            let (low, high) = (errors(&low)?, errors(&high)?);
            let column: Vec<_> = low
                .iter()
                .zip(high)
                .map(|(a, b)| (a - b) / (2. * h))
                .collect();
            columns.push(column);
        }
        let scale: Vec<_> = columns.iter().map(|c| cost(c).sqrt()).collect();
        ensure!(
            scale.iter().all(|s| *s > 0.),
            "The passes do not constrain the orbit"
        );
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(p, q)| p * q).sum::<f64>();
        let normal = (0..size)
            .map(|i| {
                (0..size)
                    .map(|j| dot(&columns[i], &columns[j]) / scale[i] / scale[j])
                    .collect()
            })
            .collect();
        let inverse = invert(normal).context("The passes do not constrain the orbit")?;
        for (i, row) in inverse.iter().enumerate() {
            ensure!(
                row[i] < MAX_INFLATION,
                "The passes do not constrain the orbit (inflation {:.1e}). Add passes or free fewer elements",
                row[i]
            );
        }
        let gradient: Vec<_> = (0..size).map(|i| dot(&columns[i], &r) / scale[i]).collect();
        let step: Vec<_> = (0..size)
            .map(|i| dot(&inverse[i], &gradient) / scale[i])
            .collect();
        let before = cost(&r);
        let mut factor = 1.;
        let next = loop {
            let trial: Vec<_> = x.iter().zip(&step).map(|(a, b)| a + factor * b).collect();
            if let Ok(e) = errors(&trial) {
                if cost(&e) <= before {
                    break Some((trial, e));
                }
            }
            factor /= 2.;
            if factor < 1e-6 {
                break None;
            }
        };
        let change = next.as_ref().map_or(0., |(_, e)| before - cost(e));
        if let Some((trial, e)) = next {
            (x, r) = (trial, e);
        }
        if change <= 1e-9 * before {
            let variance = cost(&r) / (r.len() - size) as f64;
            let tle = Orbit::adjusted(passes[0].station.clone(), &pair(&x))?.tle()?;
            return Ok(Fit {
                tle,
                offsets: (0..passes.len())
                    .map(|i| x[elements.len() + slot(i)])
                    .collect(),
                errors: (0..elements.len())
                    .map(|i| (variance * inverse[i][i]).sqrt() / scale[i])
                    .collect(),
                changes: x[..elements.len()].to_vec(),
            });
        }
    }
    anyhow::bail!("The fit did not converge")
}

pub fn run(options: Options) -> Result<()> {
    let passes: Vec<Observation> = options
        .reports
        .iter()
        .map(|p| Observation::load(p))
        .collect::<Result<_>>()?;
    for (pass, path) in passes.iter().zip(&options.reports) {
        ensure!(
            pass.station.tle == passes[0].station.tle,
            "Different initial elements in {}",
            path.display()
        );
        ensure!(
            pass.station.carrier_hz == passes[0].station.carrier_hz,
            "Different carrier in {}",
            path.display()
        );
        ensure!(
            pass.detections().next().is_some(),
            "No detected carrier in {}",
            path.display()
        );
    }
    let mut elements = options.elements;
    elements.sort();
    elements.dedup();
    if elements.contains(&Element::MeanMotion) {
        let times = || passes.iter().flat_map(|p| p.detections().map(|d| d.0));
        let span =
            times().max().context("No detections")? - times().min().context("No detections")?;
        let orbits = Orbit::new(passes[0].station.clone())?.revolutions(span);
        ensure!(
            orbits > 1.,
            "The passes do not constrain the orbit. Mean motion needs detections more than one orbit apart"
        );
    }
    let fit = solve(&passes, &elements, options.offset)?;

    for ((element, change), error) in elements.iter().zip(&fit.changes).zip(&fit.errors) {
        eprintln!(
            "{}: change {change:+.8}, standard error {error:.8}",
            element.name()
        );
    }
    let old = residuals(&passes, &[])?;
    for (((pass, path), old), offset) in passes
        .iter()
        .zip(&options.reports)
        .zip(old)
        .zip(&fit.offsets)
    {
        let station = orbit::Station {
            tle: fit.tle.clone(),
            ..pass.station.clone()
        };
        let orbit = Orbit::new(station)?;
        let new = pass
            .detections()
            .map(|(utc, hz)| Ok(hz - orbit.at(utc)?.predicted_hz))
            .collect::<Result<Vec<_>>>()?;
        eprintln!(
            "{}: {} detections, offset {offset:.3} Hz, RMS {:.3} Hz before and {:.3} Hz after",
            path.display(),
            new.len(),
            rms(&old, *offset),
            rms(&new, *offset)
        );
    }
    println!("{}\n{}", fit.tle[0], fit.tle[1]);
    Ok(())
}

#[test]
fn inverse_rejects_a_singular_matrix() {
    let a = invert(vec![vec![4., 2.], vec![2., 3.]]).unwrap();
    assert!((a[0][0] - 0.375).abs() < 1e-12 && (a[0][1] + 0.25).abs() < 1e-12);
    assert!(invert(vec![vec![1., 1.], vec![1., 1.]]).is_none());
}
