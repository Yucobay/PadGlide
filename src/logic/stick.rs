const MAX_DT: f32 = 0.05;

pub fn curve(x: f32, y: f32, dead_zone: f32) -> (f32, f32) {
    if !x.is_finite() || !y.is_finite() || !dead_zone.is_finite() {
        return (0.0, 0.0);
    }
    let dz = dead_zone.max(0.0);
    if dz >= 1.0 {
        return (0.0, 0.0);
    }
    let mag = x.hypot(y);
    if mag <= dz || mag == 0.0 {
        return (0.0, 0.0);
    }
    let scaled = ((mag - dz) / (1.0 - dz)).min(1.0);
    let curved = scaled * scaled;
    (x / mag * curved, y / mag * curved)
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Accumulator {
    rem_x: f32,
    rem_y: f32,
}

impl Accumulator {
    pub fn clear(&mut self) {
        self.rem_x = 0.0;
        self.rem_y = 0.0;
    }

    pub fn add(&mut self, vx: f32, vy: f32, dt: f32) -> (i32, i32) {
        if !vx.is_finite() || !vy.is_finite() {
            return (0, 0);
        }
        let dt = if dt.is_finite() {
            dt.clamp(0.0, MAX_DT)
        } else {
            0.0
        };
        self.rem_x += vx * dt;
        self.rem_y += vy * dt;
        let ix = self.rem_x.trunc() as i32;
        let iy = self.rem_y.trunc() as i32;
        self.rem_x -= ix as f32;
        self.rem_y -= iy as f32;
        (ix, iy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inside_dead_zone_is_zero() {
        let (x, y) = curve(0.1, 0.1, 0.15);
        assert!(x.abs() < 1e-6);
        assert!(y.abs() < 1e-6);
    }

    #[test]
    fn full_tilt_is_one() {
        let (x, y) = curve(1.0, 0.0, 0.15);
        assert!((x - 1.0).abs() < 1e-6);
        assert!(y.abs() < 1e-6);
    }

    #[test]
    fn diagonal_is_not_faster() {
        let (x, y) = curve(1.0, 1.0, 0.15);
        let mag = x.hypot(y);
        assert!(mag <= 1.0001);
        assert!((mag - 1.0).abs() < 1e-5);
    }

    #[test]
    fn small_tilt_is_slow() {
        let (x, y) = curve(0.5, 0.0, 0.15);
        assert!(x > 0.0 && x < 0.25);
        assert!(y.abs() < 1e-6);
    }

    #[test]
    fn fractions_are_kept() {
        let mut acc = Accumulator::default();
        let mut total = 0;
        for _ in 0..100 {
            let (dx, dy) = acc.add(10.0, 0.0, 0.01);
            total += dx;
            assert_eq!(dy, 0);
        }
        assert!(total == 9 || total == 10);
    }

    #[test]
    fn long_pause_does_not_jump() {
        let mut acc = Accumulator::default();
        let (dx, dy) = acc.add(1600.0, 0.0, 30.0);
        assert!((79..=81).contains(&dx));
        assert_eq!(dy, 0);
    }
}
