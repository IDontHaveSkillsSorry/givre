//! Courbes de vitesse et securites. Aucune entree-sortie ici : tout est verifiable par les tests.
//! Protocole etabli d'apres liquidctl (GPL-3.0-or-later, Tom Frey, Jonas Malaco, Shady Nawara et contributeurs).

pub const STEPS: [u8; 9] = [20, 25, 30, 35, 40, 45, 50, 55, 60];
pub type Curve = [u8; 9];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Channel { Pump, Fan }
#[derive(Clone, Copy, PartialEq, Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status { pub liquid: Option<f32>, pub pump_rpm: u16, pub pump_duty: Option<u8>, pub fan_rpm: Option<u16>, pub fan_duty: Option<u8> }
/// Generations de Kraken. Une valeur que l'appareil ne donne pas vaut `None` dans `Status`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Family {
    /// X42, X52, X62, X72 : mesures envoyees d'office, sans la vitesse demandee.
    X2,
    /// X53, X63, X73 : pompe seulement, les ventilateurs sont sur la carte mere.
    X3,
    /// Z53, Z63, Z73.
    Z3,
    /// Kraken 2023 et 2024.
    K23,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alarm { TooHot, PumpStopped, Sensor, FanStopped, Disobeys }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action { Nothing, Reapply, Full, Resume }

impl Channel {
    /// Vitesse minimale, quelle que soit la courbe demandee.
    pub fn floor(self) -> u8 { match self { Channel::Pump => 60, Channel::Fan => 30 } }
}
impl Family {
    pub fn has_fan(self) -> bool { self != Family::X3 }
    pub fn has_screen(self) -> bool { matches!(self, Family::Z3 | Family::K23) }
    /// Toutes les commandes a envoyer pour que l'appareil applique seul ces courbes.
    pub fn commands(self, pump: &Curve, fan: &Curve) -> Vec<Vec<u8>> {
        match self {
            Family::X2 => x2_points(Channel::Fan, fan).chain(x2_points(Channel::Pump, pump)).collect(),
            Family::X3 => vec![packet([0x72, 1, 0, 0], Channel::Pump, pump)],
            Family::Z3 => vec![packet([0x72, 1, 0, 0], Channel::Pump, pump), packet([0x72, 2, 0, 0], Channel::Fan, fan)],
            Family::K23 => vec![packet([0x72, 1, 1, 0], Channel::Pump, pump), packet([0x72, 2, 1, 1], Channel::Fan, fan)],
        }
    }
}
/// Rend une courbe sure : plancher, jamais de baisse quand ca chauffe, a fond a 60 degres.
pub fn safe(ch: Channel, mut c: Curve) -> Curve {
    c[7] = c[7].max(80);
    c[8] = 100;
    let mut low = ch.floor();
    for v in &mut c { low = (*v).clamp(low, 100); *v = low; }
    c
}
/// Vitesse a une temperature donnee, arrondie vers le haut.
pub fn at(c: &Curve, t: f32) -> u8 {
    let x = ((t - 20.0) / 5.0).clamp(0.0, 8.0);
    let i = (x as usize).min(7);
    let v = c[i] as f32 + (c[i + 1] as f32 - c[i] as f32) * (x - i as f32);
    (v - 0.001).ceil() as u8
}
/// Table de 20 a 59 degres enregistree dans l'appareil : il l'applique seul, meme si Givre ou Windows s'arrete.
fn packet(head: [u8; 4], ch: Channel, c: &Curve) -> Vec<u8> {
    let c = safe(ch, *c);
    let mut p = head.to_vec();
    p.extend((20..59).map(|t| at(&c, t as f32)));
    p.push(100);
    p
}
/// Kraken X2 : une commande par point. Les memes temperatures doivent servir aux deux canaux.
fn x2_points(ch: Channel, c: &Curve) -> impl Iterator<Item = Vec<u8>> {
    let (c, base) = (safe(ch, *c), if ch == Channel::Pump { 0xC0 } else { 0x80 });
    (20..50).chain((50..60).step_by(2)).chain([60]).enumerate().map(move |(i, t)| vec![2, 0x4D, base + i as u8, t, if t >= 58 { 100 } else { at(&c, t as f32) }])
}
impl Status {
    pub fn parse(f: Family, m: &[u8]) -> Option<Self> {
        let deg = |a: u8, b: u8| { let t = a as f32 + b as f32 / 10.0; (b < 10 && (1.0..100.0).contains(&t)).then_some(t) };
        if f == Family::X2 {
            if m.len() < 7 || m[0] != 4 { return None; }
            let rpm = |i: usize| u16::from_be_bytes([m[i], m[i + 1]]);
            return Some(Status { liquid: deg(m[1], m[2]), pump_rpm: rpm(5), pump_duty: None, fan_rpm: Some(rpm(3)), fan_duty: None });
        }
        if m.len() < 26 || m[0] != 0x75 { return None; }
        let rpm = |i: usize| u16::from_le_bytes([m[i], m[i + 1]]);
        let fan = f.has_fan();
        Some(Status { liquid: deg(m[15], m[16]), pump_rpm: rpm(17), pump_duty: Some(m[19]), fan_rpm: fan.then(|| rpm(23)), fan_duty: fan.then_some(m[25]) })
    }
}
/// Surveille l'appareil a chaque lecture et decide s'il faut intervenir.
#[derive(Default)]
pub struct Guard { pub alarm: Option<Alarm>, hot: bool, full: bool, stalled: u32, blind: u32, weak: u32, retries: u32, fan_seen: bool, fan_still: u32 }
impl Guard {
    pub const HOT: f32 = 59.0;
    const COOL: f32 = 50.0;
    const STALL_RPM: u16 = 500;
    /// Vrai tant que la pompe et les ventilateurs sont forces a fond.
    pub fn is_full(&self) -> bool { self.full }
    pub fn check(&mut self, s: &Status, pump: &Curve, fan: &Curve) -> Action {
        let count = |n: u32, bad: bool| if bad { n + 1 } else { 0 };
        self.blind = count(self.blind, s.liquid.is_none());
        self.stalled = count(self.stalled, s.pump_rpm < Self::STALL_RPM);
        if let Some(t) = s.liquid { self.hot = t >= Self::HOT || (self.hot && t >= Self::COOL); }
        let danger = if self.hot { Some(Alarm::TooHot) } else if self.stalled >= 3 { Some(Alarm::PumpStopped) } else if self.blind >= 3 { Some(Alarm::Sensor) } else { None };
        if danger.is_some() {
            self.alarm = danger;
            if !self.full { self.full = true; self.weak = 0; return Action::Full; }
            self.weak = count(self.weak, s.pump_duty.is_some_and(|d| d < 95) || s.fan_duty.is_some_and(|d| d < 95));
            return if self.weak > 0 && self.weak % 3 == 0 { Action::Full } else { Action::Nothing };
        }
        if self.full { self.full = false; self.weak = 0; self.alarm = None; return Action::Resume; }
        let Some(t) = s.liquid else { return Action::Nothing };
        self.fan_seen |= s.fan_rpm.is_some_and(|r| r > 0);
        self.fan_still = count(self.fan_still, s.fan_rpm == Some(0));
        let low = |c: &Curve, duty: Option<u8>| duty.is_some_and(|d| d.saturating_add(5) < at(c, t - 1.0));
        self.weak = count(self.weak, low(pump, s.pump_duty) || low(fan, s.fan_duty));
        if self.weak == 0 { self.retries = 0; }
        let again = self.weak > 0 && self.weak % 5 == 0;
        if again { self.retries += 1; }
        self.alarm = if self.retries >= 3 { Some(Alarm::Disobeys) } else if self.fan_seen && self.fan_still >= 10 { Some(Alarm::FanStopped) } else { None };
        if again { Action::Reapply } else { Action::Nothing }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    const PUMP: Curve = [70, 70, 70, 70, 80, 85, 90, 95, 100];
    const FAN: Curve = [63, 63, 63, 63, 63, 79, 88, 96, 100];
    fn st(liquid: f32) -> Status { Status { liquid: Some(liquid), pump_rpm: 2000, pump_duty: Some(at(&PUMP, liquid)), fan_rpm: Some(1200), fan_duty: Some(at(&FAN, liquid)) } }

    #[test]
    fn pump_never_goes_below_its_floor() {
        assert_eq!(safe(Channel::Pump, [0; 9])[0], 60);
        assert_eq!(safe(Channel::Fan, [0; 9])[0], 30);
    }
    #[test]
    fn every_curve_ends_at_full_speed() {
        for ch in [Channel::Pump, Channel::Fan] {
            let c = safe(ch, [0; 9]);
            assert_eq!(c[8], 100);
            assert!(c[7] >= 80);
        }
    }
    #[test]
    fn speed_never_drops_when_it_gets_hotter() {
        let c = safe(Channel::Fan, [90, 40, 40, 40, 40, 40, 40, 40, 40]);
        assert!(c.windows(2).all(|w| w[0] <= w[1]));
    }
    #[test]
    fn values_above_100_are_capped() { assert_eq!(safe(Channel::Pump, [255; 9]), [100; 9]); }
    #[test]
    fn existing_cam_curves_are_kept_exactly() {
        assert_eq!(safe(Channel::Pump, PUMP), PUMP);
        assert_eq!(safe(Channel::Fan, FAN), FAN);
    }
    #[test]
    fn speed_between_two_points_is_rounded_up() {
        assert_eq!(at(&FAN, 40.0), 63);
        assert_eq!(at(&FAN, 42.5), 71);
        assert_eq!(at(&FAN, 41.0), 67); // 66,2 arrondi vers le haut
        assert_eq!(at(&FAN, 5.0), 63);
        assert_eq!(at(&FAN, 80.0), 100);
    }
    fn all() -> [Family; 4] { [Family::X2, Family::X3, Family::Z3, Family::K23] }
    #[test]
    fn packet_holds_one_duty_per_degree() {
        let p = &Family::K23.commands(&PUMP, &FAN);
        assert_eq!(p[0][..4], [0x72, 1, 1, 0]);
        assert_eq!((p[0][4], p[0][24], p[0][43], p[0].len()), (70, 80, 100, 44)); // 59 degres : toujours a fond
        assert_eq!(p[1][..4], [0x72, 2, 1, 1]);
    }
    #[test]
    fn older_screens_use_their_own_headers() {
        let p = Family::Z3.commands(&PUMP, &FAN);
        assert_eq!((&p[0][..4], &p[1][..4], p.len()), (&[0x72, 1, 0, 0][..], &[0x72, 2, 0, 0][..], 2));
    }
    #[test]
    fn x3_only_receives_a_pump_curve() {
        let p = Family::X3.commands(&PUMP, &FAN);
        assert_eq!((p.len(), &p[0][..5]), (1, &[0x72, 1, 0, 0, 70][..]));
    }
    #[test]
    fn x2_receives_the_same_temperatures_on_both_channels() {
        let p = Family::X2.commands(&PUMP, &FAN);
        assert_eq!(p.len(), 72);
        assert_eq!((&p[0][..], &p[36][..]), (&[2, 0x4D, 0x80, 20, 63][..], &[2, 0x4D, 0xC0, 20, 70][..]));
        assert_eq!((&p[35][..], &p[71][..]), (&[2, 0x4D, 0x80 + 35, 60, 100][..], &[2, 0x4D, 0xC0 + 35, 60, 100][..]));
        for i in 0..36 { assert_eq!(p[i][3], p[36 + i][3]); }
        assert_eq!(p[..36].iter().map(|c| c[3]).collect::<Vec<_>>()[28..], [48, 49, 50, 52, 54, 56, 58, 60]);
    }
    #[test]
    fn no_model_ever_receives_a_dangerous_speed() {
        for f in all() { for c in f.commands(&[0; 9], &[0; 9]) {
            let (pump, duties) = if f == Family::X2 { (c[2] >= 0xC0, &c[4..]) } else { (c[1] == 1, &c[4..]) };
            assert!(duties.iter().all(|d| (if pump { 60 } else { 30 }..=100).contains(d)), "{f:?} {c:?}");
        } }
    }
    /// Messages releves sur de vrais appareils par les auteurs de liquidctl.
    #[test]
    fn real_samples_of_other_models_are_decoded() {
        let hex = |s: &str| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect::<Vec<_>>();
        let mut x3 = hex("7502200036000B51535834353320012101A80635350000000000000000000000"); x3.resize(64, 0);
        assert_eq!(Status::parse(Family::X3, &x3), Some(Status { liquid: Some(33.1), pump_rpm: 1704, pump_duty: Some(53), fan_rpm: None, fan_duty: None }));
        let z3 = hex("75012E0018001051393434363731011803690314140102000000000000000000");
        assert_eq!(Status::parse(Family::Z3, &z3), Some(Status { liquid: Some(24.3), pump_rpm: 873, pump_duty: Some(20), fan_rpm: Some(0), fan_duty: Some(0) }));
        let faulty = hex("7502200036000B5153583435332001FFFFCC0A64640000000000000000000000");
        assert_eq!(Status::parse(Family::X3, &faulty).unwrap().liquid, None);
        let x2 = [4, 30, 9, 1246u16.to_be_bytes()[0], 1246u16.to_be_bytes()[1], 2664u16.to_be_bytes()[0], 2664u16.to_be_bytes()[1], 0];
        assert_eq!(Status::parse(Family::X2, &x2), Some(Status { liquid: Some(30.9), pump_rpm: 2664, pump_duty: None, fan_rpm: Some(1246), fan_duty: None }));
    }
    #[test]
    fn missing_readings_are_neither_alarms_nor_orders() {
        for s in [Status { fan_rpm: None, fan_duty: None, ..st(32.0) }, Status { pump_duty: None, fan_duty: None, ..st(32.0) }] {
            let mut g = Guard::default();
            for _ in 0..50 { assert_eq!(g.check(&s, &PUMP, &FAN), Action::Nothing); }
            assert_eq!(g.alarm, None);
            assert_eq!(g.check(&Status { liquid: Some(59.5), ..s }, &PUMP, &FAN), Action::Full);
        }
    }
    fn raw() -> [u8; 64] {
        let mut m = [0u8; 64];
        m[0] = 0x75; m[1] = 1; m[15] = 31; m[16] = 4; m[17] = 0xD0; m[18] = 7; m[19] = 70; m[23] = 0xB0; m[24] = 4; m[25] = 63;
        m
    }
    #[test]
    fn status_is_decoded() {
        assert_eq!(Status::parse(Family::K23, &raw()), Some(Status { liquid: Some(31.4), pump_rpm: 2000, pump_duty: Some(70), fan_rpm: Some(1200), fan_duty: Some(63) }));
    }
    #[test]
    fn unreadable_temperature_is_not_a_number() {
        let mut m = raw(); m[15] = 0xFF; m[16] = 0xFF;
        assert_eq!(Status::parse(Family::K23, &m).unwrap().liquid, None);
        m[15] = 0; m[16] = 0;
        assert_eq!(Status::parse(Family::K23, &m).unwrap().liquid, None);
    }
    #[test]
    fn other_messages_are_ignored() {
        let mut m = raw(); m[0] = 0x31;
        assert_eq!(Status::parse(Family::K23, &m), None);
        assert_eq!(Status::parse(Family::K23, &raw()[..20]), None);
    }
    #[test]
    fn normal_operation_does_nothing() {
        let mut g = Guard::default();
        for _ in 0..50 { assert_eq!(g.check(&st(32.0), &PUMP, &FAN), Action::Nothing); }
        assert_eq!(g.alarm, None);
    }
    #[test]
    fn overheating_forces_full_speed_then_resumes_once_cool() {
        let mut g = Guard::default();
        assert_eq!(g.check(&st(59.0), &PUMP, &FAN), Action::Full);
        assert_eq!(g.alarm, Some(Alarm::TooHot));
        let hot = |t| Status { pump_duty: Some(100), fan_duty: Some(100), ..st(t) };
        assert_eq!(g.check(&hot(55.0), &PUMP, &FAN), Action::Nothing);
        assert_eq!(g.alarm, Some(Alarm::TooHot));
        assert_eq!(g.check(&hot(49.0), &PUMP, &FAN), Action::Resume);
        assert_eq!(g.alarm, None);
    }
    #[test]
    fn stopped_pump_raises_the_alarm_after_three_readings() {
        let mut g = Guard::default();
        let s = Status { pump_rpm: 0, ..st(32.0) };
        assert_eq!(g.check(&s, &PUMP, &FAN), Action::Nothing);
        assert_eq!(g.check(&s, &PUMP, &FAN), Action::Nothing);
        assert_eq!(g.check(&s, &PUMP, &FAN), Action::Full);
        assert_eq!(g.alarm, Some(Alarm::PumpStopped));
    }
    #[test]
    fn lost_sensor_forces_full_speed() {
        let mut g = Guard::default();
        let s = Status { liquid: None, ..st(32.0) };
        let a: Vec<_> = (0..3).map(|_| g.check(&s, &PUMP, &FAN)).collect();
        assert_eq!(a, [Action::Nothing, Action::Nothing, Action::Full]);
        assert_eq!(g.alarm, Some(Alarm::Sensor));
    }
    #[test]
    fn full_speed_is_sent_again_if_not_applied() {
        let mut g = Guard::default();
        g.check(&st(59.0), &PUMP, &FAN);
        let weak = Status { pump_duty: Some(70), ..st(59.0) };
        let n = (0..10).filter(|_| g.check(&weak, &PUMP, &FAN) == Action::Full).count();
        assert!(n >= 1);
    }
    #[test]
    fn ignored_curve_is_sent_again_then_reported() {
        let mut g = Guard::default();
        let slow = Status { pump_duty: Some(40), ..st(32.0) };
        let n = (0..40).filter(|_| g.check(&slow, &PUMP, &FAN) == Action::Reapply).count();
        assert!(n >= 3, "{n}");
        assert_eq!(g.alarm, Some(Alarm::Disobeys));
        for _ in 0..3 { g.check(&st(32.0), &PUMP, &FAN); }
        assert_eq!(g.alarm, None);
    }
    #[test]
    fn faster_than_asked_is_fine() {
        let mut g = Guard::default();
        let fast = Status { pump_duty: Some(100), fan_duty: Some(100), ..st(32.0) };
        for _ in 0..40 { assert_eq!(g.check(&fast, &PUMP, &FAN), Action::Nothing); }
    }
    #[test]
    fn missing_fan_is_not_an_alarm_but_a_stopped_one_is() {
        let still = Status { fan_rpm: Some(0), ..st(32.0) };
        let mut g = Guard::default();
        for _ in 0..40 { g.check(&still, &PUMP, &FAN); }
        assert_eq!(g.alarm, None);
        g.check(&st(32.0), &PUMP, &FAN);
        for _ in 0..12 { g.check(&still, &PUMP, &FAN); }
        assert_eq!(g.alarm, Some(Alarm::FanStopped));
    }
}
