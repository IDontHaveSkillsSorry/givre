//! Reglages, et reprise de ceux de NZXT CAM (lecture des fichiers de l'utilisateur, jamais modifies).
use crate::curve::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
pub type Rgb = [u8; 3];

/// Courbe « Performance » relevee dans les reglages appliques par CAM.
pub const PERF_PUMP: Curve = [70, 70, 70, 70, 80, 85, 90, 95, 100];
pub const PERF_FAN: Curve = [50, 50, 55, 60, 70, 80, 90, 100, 100];
pub const QUIET_PUMP: Curve = [60, 60, 60, 65, 70, 80, 90, 95, 100];
pub const QUIET_FAN: Curve = [30, 30, 35, 40, 50, 65, 80, 95, 100];

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source { Cpu, Gpu, Liquid, Pump, Fan, Clock, Text, Line }
/// Forme d'une jauge : anneau complet ou moitie d'ecran.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shape { Full, Left, Right, Bar }
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum View { Custom, Native }

/// Un element de l'ecran : (x, y) est son centre, `size` la hauteur de police ou le diametre de la jauge.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item { pub source: Source, pub gauge: bool, pub shape: Shape, pub thick: f32, pub unit: bool, pub x: f32, pub y: f32, pub size: f32, pub color: Rgb, pub text: String }
impl Default for Item { fn default() -> Self { Item { source: Source::Cpu, gauge: false, shape: Shape::Full, thick: 5.0, unit: true, x: 120.0, y: 120.0, size: 100.0, color: [255; 3], text: String::new() } } }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Screen { pub view: View, pub items: Vec<Item>, pub background: Rgb, pub brightness: u8, pub rotation: u8 }
impl Default for Screen {
    fn default() -> Self { Screen { view: View::Custom, items: bars(Source::Cpu, Source::Gpu, [[120, 214, 235], [255, 176, 92]], [255; 3]), background: [0; 3], brightness: 60, rotation: 0 } }
}
fn name(s: Source) -> &'static str { match s { Source::Cpu => "CPU", Source::Gpu => "GPU", Source::Liquid => "LIQ", Source::Pump => "POMPE", Source::Fan => "VENT", _ => "" } }
/// Presentation par defaut : une mesure en haut, une en bas, leurs barres au milieu. Occupe toute la dalle carree.
pub fn bars(a: Source, b: Source, colors: [Rgb; 2], text: Rgb) -> Vec<Item> {
    let mut v = vec![];
    for (s, color, bar, y, label, deg) in [(a, colors[0], 109.0, 48.0, 86.0, 24.0), (b, colors[1], 131.0, 192.0, 154.0, 168.0)] {
        v.push(Item { source: s, gauge: true, shape: Shape::Bar, y: bar, size: 238.0, thick: 16.0, color, ..Default::default() });
        v.push(Item { source: s, unit: false, x: 141.0, y, size: 128.0, color: text, ..Default::default() });
        v.push(Item { source: Source::Text, x: 226.0, y: deg, size: 60.0, color: text, text: "°".into(), ..Default::default() });
        v.push(Item { source: Source::Text, x: 32.0, y: label, size: 31.0, color: text, text: name(s).into(), ..Default::default() });
    }
    v
}
/// Deux mesures cote a cote, une jauge par moitie d'ecran.
pub fn duo(a: Source, b: Source, colors: [Rgb; 2], text: Rgb) -> Vec<Item> {
    let dim = |k: f32| text.map(|v| (v as f32 * k) as u8);
    let mut v = vec![Item { source: Source::Line, size: 74.0, y: 121.0, thick: 2.0, color: dim(0.14), ..Default::default() }];
    for (s, color, shape, x) in [(a, colors[0], Shape::Left, 68.0), (b, colors[1], Shape::Right, 172.0)] {
        v.push(Item { source: s, gauge: true, shape, size: 228.0, thick: 12.0, color, ..Default::default() });
        v.push(Item { source: s, x: x + 4.0, y: 112.7, size: 60.0, color: text, ..Default::default() });
        v.push(Item { source: Source::Text, x, y: 155.0, size: 20.0, color: dim(0.7), text: name(s).into(), ..Default::default() });
    }
    v
}
/// Deux mesures l'une sur l'autre, sans rien d'autre que leur nom : les plus grands chiffres possibles.
pub fn big(a: Source, b: Source, text: Rgb) -> Vec<Item> {
    [(a, 59.5, 104.0), (b, 180.5, 136.0)].into_iter().flat_map(|(s, y, ly)| [
        Item { source: s, unit: false, x: 147.0, y, size: 160.0, color: text, ..Default::default() },
        Item { source: Source::Text, x: 28.0, y: ly, size: 27.0, color: text, text: name(s).into(), ..Default::default() },
    ]).collect()
}
pub fn single(a: Source, color: Rgb, text: Rgb) -> Vec<Item> {
    vec![
        Item { source: a, unit: false, y: 86.0, size: 224.0, color: text, ..Default::default() },
        Item { source: a, gauge: true, shape: Shape::Bar, y: 190.0, size: 238.0, thick: 18.0, color, ..Default::default() },
        Item { source: Source::Text, y: 221.0, size: 34.0, color: text, text: name(a).into(), ..Default::default() },
    ]
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config { pub accepted: bool, pub pump: Curve, pub fan: Curve, pub screen: Screen }
impl Default for Config { fn default() -> Self { Config { accepted: false, pump: PERF_PUMP, fan: PERF_FAN, screen: Screen::default() } } }

impl Config {
    pub fn sane(mut self) -> Self {
        self.pump = safe(Channel::Pump, self.pump);
        self.fan = safe(Channel::Fan, self.fan);
        self.screen.brightness = self.screen.brightness.min(100);
        self.screen.rotation %= 4;
        self.screen.items.truncate(24);
        for i in &mut self.screen.items {
            let fix = |v: f32, lo: f32, hi: f32, or: f32| if v.is_finite() { v.clamp(lo, hi) } else { or };
            i.thick = fix(i.thick, 1.0, 60.0, 5.0);
            (i.x, i.y, i.size) = (fix(i.x, 0.0, 240.0, 120.0), fix(i.y, 0.0, 240.0, 120.0), fix(i.size, 8.0, 400.0, 60.0));
            i.text = i.text.chars().filter(|c| !c.is_control()).take(24).collect();
        }
        self
    }
}

fn active<'a>(v: &'a Value, wanted: Option<&str>) -> Option<&'a Value> {
    let id = wanted.or_else(|| v["activeProfileId"].as_str())?;
    v["profiles"].as_array()?.iter().find(|p| p["id"] == id)
}
fn channel<'a>(p: &'a Value, name: &str) -> Option<&'a Value> { p["channelSettings"].as_array()?.iter().find(|c| c["channelName"] == name) }
fn color(v: &Value) -> Option<Rgb> {
    let n = u32::from_str_radix(v.as_str()?.trim_start_matches('#').get(..6)?, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
fn source(v: &Value) -> Option<Source> {
    match v["monitoringKey"].as_str()? { "CPUTemp" => Some(Source::Cpu), "GPUTemp" => Some(Source::Gpu), "LiquidTemp" => Some(Source::Liquid), _ => None }
}

/// Reprend une courbe de CAM. Ce qui ne peut pas l'etre est remplace par « Performance » et signale.
fn cam_curve(ch: Channel, m: &Value, notes: &mut Vec<String>) -> Curve {
    let (what, perf, quiet) = match ch { Channel::Pump => ("Pompe", PERF_PUMP, QUIET_PUMP), Channel::Fan => ("Ventilateurs", PERF_FAN, QUIET_FAN) };
    let kind = m["type"].as_str().unwrap_or("");
    if kind != "Fixed" && m["temperatureOption"].as_str().is_some_and(|s| s != "Liquid") {
        notes.push(format!("{what} : la courbe suivait le processeur ou la carte graphique. Givre suit le liquide ; le réglage Performance est utilisé."));
        return perf;
    }
    let raw: Option<Curve> = match kind {
        "Performance" => return perf,
        "Silent" => return quiet,
        "Fixed" => m["fixedFanPercentage"].as_f64().map(|v| [v.clamp(0.0, 100.0) as u8; 9]),
        "Custom" => (|| {
            let mut pts: Vec<(f64, f64)> = m["customThresholds"].as_array()?.iter().filter_map(|p| Some((p["temperature"].as_f64()?, p["fanPercentage"].as_f64()?))).collect();
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (first, last) = (*pts.first()?, *pts.last()?);
            Some(STEPS.map(|t| {
                let t = t as f64;
                if t <= first.0 { return first.1.clamp(0.0, 100.0) as u8; }
                let v = pts.windows(2).find(|w| t <= w[1].0).map_or(last.1, |w| w[0].1 + (w[1].1 - w[0].1) * (t - w[0].0) / (w[1].0 - w[0].0).max(0.01));
                v.clamp(0.0, 100.0).ceil() as u8
            }))
        })(),
        _ => None,
    };
    let Some(raw) = raw else { notes.push(format!("{what} : réglage non reconnu, Performance est utilisé.")); return perf; };
    let c = safe(ch, raw);
    if c != raw { notes.push(format!("{what} : vitesse relevée pour respecter les minimums de sécurité.")); }
    c
}

pub fn from_cam(cooling: &Value, lighting: &Value, master: &Value) -> Result<(Config, Vec<String>), String> {
    let m = active(master, None);
    let id = |k: &str| m.and_then(|m| m[k].as_str());
    // Un profil par defaut de CAM ne contient pas de canaux : on prend alors celui qui en a.
    let has = |p: &&Value| p["channelSettings"].as_array().is_some_and(|a| !a.is_empty());
    let pick = |v, k| -> Option<&Value> { active(v, id(k)).filter(has).or_else(|| active(v, None).filter(has)).or_else(|| v["profiles"].as_array()?.iter().find(has)) };
    let prof = pick(cooling, "coolingProfileId").ok_or("Aucun réglage de refroidissement trouvé dans NZXT CAM.")?;
    let mut notes = vec![];
    let mut c = Config::default();
    for (ch, name) in [(Channel::Pump, "cooler_pump"), (Channel::Fan, "cooler_fan_1")] {
        let v = cam_curve(ch, channel(prof, name).map_or(&Value::Null, |x| &x["mode"]), &mut notes);
        match ch { Channel::Pump => c.pump = v, Channel::Fan => c.fan = v }
    }
    if let Some(l) = pick(lighting, "lightingProfileId").and_then(|p| channel(p, "LCD Display")) {
        let (m, s) = (&l["mode"], &mut c.screen);
        s.brightness = (l["brightness"].as_f64().unwrap_or(0.6) * 100.0).round().clamp(0.0, 100.0) as u8;
        let turn = channel(lighting, "LCD Display").and_then(|x| x["rotation"].as_i64()).unwrap_or(0);
        s.rotation = (turn.rem_euclid(360) / 90) as u8;
        let first = source(&m["reading1"]);
        let colors: [Rgb; 2] = std::array::from_fn(|i| color(&m["visualizationColors"][i]).unwrap_or([120, 214, 235]));
        let text = color(&m["reading1"]["reading"]["color"]).unwrap_or([255; 3]);
        match (m["infographicMode"].as_str(), first) {
            (Some("DualInfographic"), Some(a)) => s.items = bars(a, source(&m["reading2"]).unwrap_or(Source::Liquid), colors, text),
            (Some("InfographicLCD"), Some(a)) => s.items = single(a, colors[0], text),
            _ => { s.view = View::Native; notes.push("Écran : les images et GIF ne sont pas repris, l'affichage d'origine du liquide est utilisé.".into()); }
        }
        if let Some(v) = color(&m["backgroundColor"]) { s.background = v; }
    } else { notes.push("Écran : réglage introuvable, affichage par défaut.".into()); }
    Ok((c.sane(), notes))
}

/// Lit les fichiers de reglage de CAM, sans jamais y ecrire.
pub fn read_cam() -> Result<(Config, Vec<String>), String> {
    let dir = std::path::PathBuf::from(std::env::var_os("APPDATA").ok_or("Dossier utilisateur introuvable.")?).join(r"NZXT CAM\DataStorage\latest\user");
    let get = |f: &str| std::fs::read(dir.join(f)).ok().and_then(|b| serde_json::from_str(&String::from_utf8_lossy(&b)).ok()).unwrap_or(Value::Null);
    from_cam(&get("coolingController.json"), &get("lightingController.json"), &get("masterProfileController.json"))
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn chan(name: &str, mode: Value) -> Value { json!({"deviceIdentifier": {"kind": "uniqueId", "uniqueId": "KrakenBase-1"}, "channelName": name, "mode": mode}) }
    fn cooling(pump: Value, fan: Value) -> Value {
        json!({"activeProfileId": "Silent", "profiles": [{"id": "Silent", "channelSettings": []}, {"id": "DEFAULT", "channelSettings": [chan("cooler_pump", pump), chan("cooler_fan_1", fan)]}]})
    }
    fn mode(kind: &str, source: &str) -> Value {
        let v = [63, 63, 63, 63, 63, 79, 88, 96, 100, 100, 100];
        let t: Vec<Value> = v.iter().enumerate().map(|(i, p)| json!({"temperature": 20 + i * 5, "fanPercentage": p})).collect();
        json!({"type": kind, "fixedFanPercentage": 40, "customThresholds": t, "temperatureOption": source})
    }
    fn lighting() -> Value {
        json!({"activeProfileId": "DEFAULT", "profiles": [{"id": "DEFAULT", "channelSettings": [{"channelName": "LCD Display", "brightness": 0.8, "mode": {
            "infographicMode": "DualInfographic", "visualizationColors": ["6B00DE", "D600BF", "818181"], "backgroundColor": "000000",
            "reading1": {"monitoringKey": "CPUTemp", "reading": {"color": "FFFFFF"}}, "reading2": {"monitoringKey": "GPUTemp"}}}]}],
            "channelSettings": [{"channelName": "LCD Display", "rotation": -270}]})
    }
    fn master() -> Value { json!({"activeProfileId": "DEFAULT", "profiles": [{"id": "DEFAULT", "coolingProfileId": "DEFAULT", "lightingProfileId": "DEFAULT"}]}) }

    #[test]
    fn cam_settings_are_taken_over() {
        let (c, notes) = from_cam(&cooling(mode("Performance", "Liquid"), mode("Custom", "Liquid")), &lighting(), &master()).unwrap();
        assert_eq!(c.pump, PERF_PUMP);
        assert_eq!(c.fan, [63, 63, 63, 63, 63, 79, 88, 96, 100]);
        assert_eq!(c.screen.items, bars(Source::Cpu, Source::Gpu, [[0x6B, 0, 0xDE], [0xD6, 0, 0xBF]], [255; 3]));
        assert_eq!((c.screen.brightness, c.screen.rotation), (80, 1));
        assert!(!c.accepted, "l'avertissement doit rester a accepter");
        assert_eq!(notes, Vec::<String>::new());
    }
    #[test]
    fn curve_following_the_processor_is_replaced_and_announced() {
        let (c, notes) = from_cam(&cooling(mode("Performance", "Liquid"), mode("Custom", "CPU")), &lighting(), &master()).unwrap();
        assert_eq!(c.fan, PERF_FAN);
        assert_eq!(notes.len(), 1);
    }
    #[test]
    fn fixed_speed_is_raised_to_the_safe_minimum_and_announced() {
        let (c, notes) = from_cam(&cooling(mode("Fixed", "Liquid"), mode("Silent", "Liquid")), &lighting(), &master()).unwrap();
        assert_eq!(c.pump[0], 60);
        assert_eq!(c.pump[8], 100);
        assert_eq!(c.fan, QUIET_FAN);
        assert_eq!(notes.len(), 1);
    }
    #[test]
    fn missing_or_strange_files_never_panic() {
        assert!(from_cam(&Value::Null, &Value::Null, &Value::Null).is_err());
        let (c, notes) = from_cam(&cooling(mode("Nouveau", "Liquid"), json!({})), &Value::Null, &Value::Null).unwrap();
        assert_eq!((c.pump, c.fan), (PERF_PUMP, PERF_FAN));
        assert!(notes.len() >= 2);
    }
    #[test]
    fn image_on_the_screen_falls_back_to_the_built_in_view() {
        let mut l = lighting();
        l["profiles"][0]["channelSettings"][0]["mode"] = json!({"name": "Gif", "mediaPath": "x.gif"});
        let (c, notes) = from_cam(&cooling(mode("Performance", "Liquid"), mode("Custom", "Liquid")), &l, &master()).unwrap();
        assert_eq!(c.screen.view, View::Native);
        assert_eq!(notes.len(), 1);
    }
    #[test]
    fn hand_edited_config_is_made_safe() {
        let c: Config = serde_json::from_str(r#"{"pump":[0,0,0,0,0,0,0,0,0],"screen":{"brightness":255,"rotation":9,"items":[{"source":"text","x":-50,"size":99999,"text":"abcdefghijklmnopqrstuvwxyz0123"}]}}"#).unwrap();
        let c = c.sane();
        assert_eq!((c.pump[0], c.pump[8], c.screen.brightness), (60, 100, 100));
        assert!(c.screen.rotation < 4);
        let i = &c.screen.items[0];
        assert_eq!((i.x, i.size, i.text.len()), (0.0, 400.0, 24));
    }
}
#[cfg(test)] #[test] #[ignore] fn my_cam() { let (c, n) = read_cam().unwrap(); println!("{c:?}\n{n:?}"); }
