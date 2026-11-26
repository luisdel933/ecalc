//! Dibujo de los símbolos eléctricos.
use crate::model::{rot_vec, Kind};
use eframe::egui::{pos2, Align2, FontId, Painter, Pos2, Shape, Stroke};

/// Dibuja el símbolo centrado en `c`. Terminales en x = ±40 (local) * escala.
pub fn draw_symbol(p: &Painter, kind: Kind, c: Pos2, rot: u8, s: f32, stroke: Stroke) {
    let t = |x: f32, y: f32| -> Pos2 {
        let (rx, ry) = rot_vec(rot, x, y);
        pos2(c.x + rx * s, c.y + ry * s)
    };
    let line = |pts: &[(f32, f32)], st: Stroke| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| t(x, y)).collect();
        p.add(Shape::line(v, st));
    };
    let plus = |x: f32, y: f32| {
        if s >= 0.8 {
            p.text(
                t(x, y),
                Align2::CENTER_CENTER,
                "+",
                FontId::proportional(13.0 * s),
                stroke.color,
            );
        }
    };
    match kind {
        Kind::Resistor => {
            line(&[(-40.0, 0.0), (-24.0, 0.0)], stroke);
            line(
                &[
                    (-24.0, 0.0),
                    (-20.0, -8.0),
                    (-12.0, 8.0),
                    (-4.0, -8.0),
                    (4.0, 8.0),
                    (12.0, -8.0),
                    (20.0, 8.0),
                    (24.0, 0.0),
                ],
                stroke,
            );
            line(&[(24.0, 0.0), (40.0, 0.0)], stroke);
        }
        Kind::Capacitor => {
            line(&[(-40.0, 0.0), (-5.0, 0.0)], stroke);
            line(&[(5.0, 0.0), (40.0, 0.0)], stroke);
            line(&[(-5.0, -14.0), (-5.0, 14.0)], stroke);
            line(&[(5.0, -14.0), (5.0, 14.0)], stroke);
        }
        Kind::Inductor => {
            line(&[(-40.0, 0.0), (-24.0, 0.0)], stroke);
            line(&[(24.0, 0.0), (40.0, 0.0)], stroke);
            for k in 0..4 {
                let cx = -18.0 + 12.0 * k as f32;
                let arc: Vec<(f32, f32)> = (0..=10)
                    .map(|i| {
                        let th = std::f32::consts::PI * i as f32 / 10.0;
                        (cx - 6.0 * th.cos(), -7.0 * th.sin())
                    })
                    .collect();
                line(&arc, stroke);
            }
        }
        Kind::AcSource => {
            line(&[(-40.0, 0.0), (-14.0, 0.0)], stroke);
            line(&[(14.0, 0.0), (40.0, 0.0)], stroke);
            p.circle_stroke(c, 14.0 * s, stroke);
            let wave: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let u = i as f32 / 16.0;
                    (-9.0 + 18.0 * u, -6.0 * (2.0 * std::f32::consts::PI * u).sin())
                })
                .collect();
            line(&wave, stroke);
            plus(-26.0, -9.0);
        }
        Kind::DcSource => {
            let thick = Stroke::new(stroke.width * 2.0, stroke.color);
            line(&[(-40.0, 0.0), (-4.0, 0.0)], stroke);
            line(&[(4.0, 0.0), (40.0, 0.0)], stroke);
            line(&[(-4.0, -14.0), (-4.0, 14.0)], stroke);
            line(&[(4.0, -7.0), (4.0, 7.0)], thick);
            plus(-16.0, -11.0);
        }
    }
}
