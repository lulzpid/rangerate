use anyhow::{ensure, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sgp4::{Constants, Elements};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Station {
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    pub height_m: f64,
    pub carrier_hz: f64,
    pub tle: [String; 2],
    pub receiver_bias_hz: Option<f64>,
    pub drift_hz_per_s: Option<f64>,
}
pub struct Orbit {
    pub station: Station,
    elements: Elements,
    constants: Constants,
}
#[derive(Serialize)]
pub struct Prediction {
    pub utc: DateTime<Utc>,
    pub range_km: f64,
    pub rate_km_s: f64,
    pub elevation_deg: f64,
    pub azimuth_deg: f64,
    pub predicted_hz: f64,
    pub age_days: f64,
}
fn shift(hz: f64, rate: f64) -> f64 {
    -hz * rate / 299792.458
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
impl Orbit {
    pub fn new(station: Station) -> Result<Self> {
        ensure!(
            station.latitude_deg.abs() <= 90.
                && station.longitude_deg.abs() <= 180.
                && station.carrier_hz > 0.,
            "Invalid station coordinates or carrier"
        );
        let elements =
            Elements::from_tle(None, station.tle[0].as_bytes(), station.tle[1].as_bytes())?;
        let constants = Constants::from_elements_afspc_compatibility_mode(&elements)?;
        Ok(Self {
            station,
            elements,
            constants,
        })
    }
    pub fn at(&self, utc: DateTime<Utc>) -> Result<Prediction> {
        let t = utc.naive_utc();
        let dt = self.elements.datetime_to_minutes_since_epoch(&t)?;
        let state = self.constants.propagate_afspc_compatibility_mode(dt)?;
        let s = &self.station;
        let theta = sgp4::iau_epoch_to_sidereal_time(sgp4::julian_years_since_j2000(&t));
        let (sl, cl) = (theta + s.longitude_deg.to_radians()).sin_cos();
        let (sp, cp) = s.latitude_deg.to_radians().sin_cos();
        let e2 = 0.00669437999014;
        let n = 6378.137 / (1. - e2 * sp * sp).sqrt();
        let h = s.height_m / 1000.;
        let x = (n + h) * cp * cl;
        let y = (n + h) * cp * sl;
        let z = (n * (1. - e2) + h) * sp;
        let [a, b, c] = state.position;
        let r = [a - x, b - y, c - z];
        let range_km = dot(r, r).sqrt();
        let [u, v, w] = state.velocity;
        let omega = 7.292115e-5;
        let rate_km_s = dot(r, [u + omega * y, v - omega * x, w]) / range_km;
        let east = dot(r, [-sl, cl, 0.]);
        let north = dot(r, [-sp * cl, -sp * sl, cp]);
        let up = dot(r, [cp * cl, cp * sl, sp]);
        let elevation_deg = up.atan2(east.hypot(north)).to_degrees();
        ensure!(
            rate_km_s.is_finite() && elevation_deg.is_finite(),
            "Invalid orbit"
        );
        Ok(Prediction {
            utc,
            range_km,
            rate_km_s,
            elevation_deg,
            azimuth_deg: east.atan2(north).to_degrees().rem_euclid(360.),
            predicted_hz: shift(s.carrier_hz, rate_km_s),
            age_days: dt.0 / 1440.,
        })
    }
}
#[test]
fn receding() {
    assert!((shift(437e6, 5.) + 7288.375).abs() < 0.01);
    assert!(shift(437e6, -5.) > 0.);
}
