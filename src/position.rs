//! Longitude utilisée pour l'heure LMST : celle de l'horloge officielle de la
//! mission, ou la position actuelle du rover (saisie, ou publiée par le JPL).

use std::sync::Mutex;
use std::time::Duration;

/// Longitude choisie pour le calcul.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum LonMode {
    /// Site visé à l'atterrissage : heure officielle de la mission.
    #[default]
    Landing,
    /// Position actuelle du rover.
    Current,
}

/// Position actuelle d'un rover.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Position {
    /// Longitude Est planétocentrique (degrés).
    pub lon: f64,
    /// Sol de la position publiée par le JPL ; `None` si elle a été saisie.
    pub sol: Option<i64>,
}

/// Positions de Curiosity et de Perseverance (ordre de `RoverId::ALL`).
pub type Positions = [Position; 2];

/// Positions publiées le 22 décembre 2026, en attendant une mise à jour.
pub const LAST_KNOWN: Positions = [
    Position { lon: 137.389_694, sol: Some(5109) },
    Position { lon: 77.232_744, sol: Some(2072) },
];

/// Dernières positions publiées (cartes de suivi des missions, NASA/JPL).
const URLS: [&str; 2] = [
    "https://mars.nasa.gov/mmgis-maps/MSL/Layers/json/MSL_waypoints_current.json",
    "https://mars.nasa.gov/mmgis-maps/M20/Layers/json/M20_waypoints_current.json",
];

/// Intervalle entre deux mises à jour automatiques.
pub const REFRESH_EVERY: Duration = Duration::from_secs(24 * 3600);

pub struct Fetched {
    pub positions: [Result<Position, String>; 2],
    /// Demande de l'utilisateur : remplace aussi les longitudes saisies.
    pub requested: bool,
}

struct Task {
    running: bool,
    result: Option<Fetched>,
}

static TASK: Mutex<Task> = Mutex::new(Task { running: false, result: None });

pub fn is_running() -> bool {
    TASK.lock().is_ok_and(|t| t.running)
}

/// Résultat de la dernière lecture, une seule fois.
pub fn take_result() -> Option<Fetched> {
    TASK.lock().ok()?.result.take()
}

/// Lit les positions en tâche de fond.
pub fn fetch(requested: bool, on_result: impl Fn() + Send + 'static) {
    let Ok(mut task) = TASK.lock() else { return };
    if std::mem::replace(&mut task.running, true) {
        return;
    }
    drop(task);
    std::thread::spawn(move || {
        let landing = [crate::CURIOSITY.lon_east, crate::PERSEVERANCE.lon_east];
        let positions = [0, 1].map(|i| {
            let body = crate::update::agent()
                .get(URLS[i])
                .header("User-Agent", crate::update::USER_AGENT)
                .call()
                .and_then(|mut r| r.body_mut().read_to_string())
                .map_err(|e| e.to_string())?;
            parse(&body, landing[i])
        });
        if let Ok(mut task) = TASK.lock() {
            *task = Task { running: false, result: Some(Fetched { positions, requested }) };
        }
        on_result();
    });
}

/// Extrait la position du GeoJSON ; refuse une valeur loin du site d'atterrissage.
fn parse(json: &str, landing_lon: f64) -> Result<Position, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let p = v["features"]
        .as_array()
        .and_then(|f| f.last())
        .map(|f| &f["properties"])
        .ok_or("no position")?;
    let (Some(lon), Some(sol)) = (p["lon"].as_f64(), p["sol"].as_i64()) else {
        return Err("no position".into());
    };
    if offset(lon, landing_lon).abs() > 5.0 {
        return Err(format!("longitude {lon}"));
    }
    Ok(Position { lon, sol: Some(sol) })
}

/// Écart de longitude `lon - reference`, ramené entre −180° et 180°.
pub fn offset(lon: f64, reference: f64) -> f64 {
    (lon - reference + 180.0).rem_euclid(360.0) - 180.0
}

/// Longitude saisie : virgule ou point décimal, « ° » et « E » facultatifs.
pub fn parse_longitude(s: &str) -> Option<f64> {
    let s = s.trim().trim_end_matches(['E', 'e', '°', ' ']).replace(',', ".");
    s.parse().ok().filter(|v: &f64| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_jpl_position() {
        let json = r#"{"type":"FeatureCollection","features":[{"type":"Feature",
            "properties":{"RMC":"127_1740","sol":5109,"lon":137.3896942,"lat":-4.82914945}}]}"#;
        let p = parse(json, 137.42).unwrap();
        assert_eq!(p, Position { lon: 137.3896942, sol: Some(5109) });
        assert!(parse(json, 77.43).is_err()); // autre rover
        assert!(parse(r#"{"features":[]}"#, 137.42).is_err());
        assert!(parse("<html>", 137.42).is_err());
    }

    #[test]
    fn typed_longitudes() {
        assert_eq!(parse_longitude("137,3897"), Some(137.3897));
        assert_eq!(parse_longitude(" 77.23° E"), Some(77.23));
        assert_eq!(parse_longitude("abc"), None);
        assert!((offset(-282.58, 77.42)).abs() < 1e-9);
        assert!((offset(359.0, 1.0) + 2.0).abs() < 1e-9);
    }
}
