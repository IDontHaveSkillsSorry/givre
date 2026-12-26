//! Courbes de vitesse et securites. Aucune entree-sortie ici : tout est verifiable par les tests.
//! Protocole etabli d'apres liquidctl (GPL-3.0-or-later, Tom Frey, Jonas Malaco, Shady Nawara et contributeurs).

pub const STEPS: [u8; 9] = [20, 25, 30, 35, 40, 45, 50, 55, 60];
pub type Curve = [u8; 9];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Channel { Pump, Fan }
#[derive(Clone, Copy, PartialEq, Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status { pub liquid: Option<f32>, pub pump_rpm: u16, pub pump_duty: u8, pub fan_rpm: u16, pub fan_duty: u8 }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alarm { TooHot, PumpStopped, Sensor, FanStopped, Disobeys }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action { Nothing, Reapply, Full, Resume }

impl Channel {
    /// Vitesse minimale, quelle que soit la courbe demandee.
    pub fn floor(self) -> u8 { match self { Channel::Pump => 60, Channel::Fan => 30 } }
    fn header(self) -> [u8; 4] { match self { Channel::Pump => [0x72, 1, 1, 0], Channel::Fan => [0x72, 2, 1, 1] } }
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
pub fn packet(ch: Channel, c: &Curve) -> [u8; 64] {
    let c = safe(ch, *c);
    let mut p = [0u8; 64];
    p[..4].copy_from_slice(&ch.header());
    for i in 0..40 { p[4 + i] = at(&c, 20.0 + i as f32); }
    p[43] = 100;
    p
}
impl Status {
    pub fn parse(m: &[u8]) -> Option<Self> {
        if m.len() < 26 || m[0] != 0x75 { return None; }
        let t = m[15] as f32 + m[16] as f32 / 10.0;
        let liquid = (m[16] < 10 && (1.0..100.0).contains(&t)).then_some(t);
        let rpm = |i: usize| u16::from_le_bytes([m[i], m[i + 1]]);
        Some(Status { liquid, pump_rpm: rpm(17), pump_duty: m[19], fan_rpm: rpm(23), fan_duty: m[25] })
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
            self.weak = count(self.weak, s.pump_duty < 95 || s.fan_duty < 95);
            return if self.weak > 0 && self.weak % 3 == 0 { Action::Full } else { Action::Nothing };
        }
        if self.full { self.full = false; self.weak = 0; self.alarm = None; return Action::Resume; }
        let Some(t) = s.liquid else { return Action::Nothing };
        self.fan_seen |= s.fan_rpm > 0;
        self.fan_still = count(self.fan_still, s.fan_rpm == 0);
        let low = |c: &Curve, duty: u8| duty + 5 < at(c, t - 1.0);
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
    fn st(liquid: f32) -> Status { Status { liquid: Some(liquid), pump_rpm: 2000, pump_duty: at(&PUMP, liquid), fan_rpm: 1200, fan_duty: at(&FAN, liquid) } }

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
    #[test]
    fn packet_holds_one_duty_per_degree() {
        let p = packet(Channel::Pump, &PUMP);
        assert_eq!(p[..4], [0x72, 1, 1, 0]);
        assert_eq!(p[4], 70);
        assert_eq!(p[4 + 20], 80);
        assert_eq!(p[4 + 39], 100); // 59 degres et plus : toujours a fond
        assert_eq!(p[44..], [0; 20]);
        assert_eq!(packet(Channel::Fan, &FAN)[..4], [0x72, 2, 1, 1]);
    }
    #[test]
    fn packet_is_safe_even_with_a_dangerous_curve() {
        let p = packet(Channel::Pump, &[0; 9]);
        assert!(p[4..44].iter().all(|d| (60..=100).contains(d)));
        assert_eq!(p[43], 100);
    }
    fn raw() -> [u8; 64] {
        let mut m = [0u8; 64];
        m[0] = 0x75; m[1] = 1; m[15] = 31; m[16] = 4; m[17] = 0xD0; m[18] = 7; m[19] = 70; m[23] = 0xB0; m[24] = 4; m[25] = 63;
        m
    }
    #[test]
    fn status_is_decoded() {
        assert_eq!(Status::parse(&raw()), Some(Status { liquid: Some(31.4), pump_rpm: 2000, pump_duty: 70, fan_rpm: 1200, fan_duty: 63 }));
    }
    #[test]
    fn unreadable_temperature_is_not_a_number() {
        let mut m = raw(); m[15] = 0xFF; m[16] = 0xFF;
        assert_eq!(Status::parse(&m).unwrap().liquid, None);
        m[15] = 0; m[16] = 0;
        assert_eq!(Status::parse(&m).unwrap().liquid, None);
    }
    #[test]
    fn other_messages_are_ignored() {
        let mut m = raw(); m[0] = 0x31;
        assert_eq!(Status::parse(&m), None);
        assert_eq!(Status::parse(&raw()[..20]), None);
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
        let hot = |t| Status { pump_duty: 100, fan_duty: 100, ..st(t) };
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
        let weak = Status { pump_duty: 70, ..st(59.0) };
        let n = (0..10).filter(|_| g.check(&weak, &PUMP, &FAN) == Action::Full).count();
        assert!(n >= 1);
    }
    #[test]
    fn ignored_curve_is_sent_again_then_reported() {
        let mut g = Guard::default();
        let slow = Status { pump_duty: 40, ..st(32.0) };
        let n = (0..40).filter(|_| g.check(&slow, &PUMP, &FAN) == Action::Reapply).count();
        assert!(n >= 3, "{n}");
        assert_eq!(g.alarm, Some(Alarm::Disobeys));
        for _ in 0..3 { g.check(&st(32.0), &PUMP, &FAN); }
        assert_eq!(g.alarm, None);
    }
    #[test]
    fn faster_than_asked_is_fine() {
        let mut g = Guard::default();
        let fast = Status { pump_duty: 100, fan_duty: 100, ..st(32.0) };
        for _ in 0..40 { assert_eq!(g.check(&fast, &PUMP, &FAN), Action::Nothing); }
    }
    #[test]
    fn missing_fan_is_not_an_alarm_but_a_stopped_one_is() {
        let still = Status { fan_rpm: 0, ..st(32.0) };
        let mut g = Guard::default();
        for _ in 0..40 { g.check(&still, &PUMP, &FAN); }
        assert_eq!(g.alarm, None);
        g.check(&st(32.0), &PUMP, &FAN);
        for _ in 0..12 { g.check(&still, &PUMP, &FAN); }
        assert_eq!(g.alarm, Some(Alarm::FanStopped));
    }
}
