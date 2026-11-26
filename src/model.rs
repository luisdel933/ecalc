//! Modelo del circuito: componentes, cables y geometría del lienzo.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const GRID: f32 = 20.0;
/// Distancia del centro del componente a cada terminal.
pub const LEAD: f32 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Kind {
    Resistor,
    Capacitor,
    Inductor,
    AcSource,
    DcSource,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Resistor,
        Kind::Capacitor,
        Kind::Inductor,
        Kind::AcSource,
        Kind::DcSource,
    ];
    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Resistor => "R",
            Kind::Capacitor => "C",
            Kind::Inductor => "L",
            Kind::AcSource => "Vac",
            Kind::DcSource => "Vdc",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Resistor => "Resistencia",
            Kind::Capacitor => "Capacitor",
            Kind::Inductor => "Inductor",
            Kind::AcSource => "Fuente AC",
            Kind::DcSource => "Fuente DC",
        }
    }
    pub fn unit(self) -> &'static str {
        match self {
            Kind::Resistor => "Ω",
            Kind::Capacitor => "F",
            Kind::Inductor => "H",
            Kind::AcSource | Kind::DcSource => "V",
        }
    }
    pub fn default_value(self) -> f64 {
        match self {
            Kind::Resistor => 10.0,
            Kind::Capacitor => 10e-6,
            Kind::Inductor => 10e-3,
            Kind::AcSource | Kind::DcSource => 10.0,
        }
    }
    pub fn is_source(self) -> bool {
        matches!(self, Kind::AcSource | Kind::DcSource)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Comp {
    pub id: u32,
    pub kind: Kind,
    pub name: String,
    pub x: f32,
    pub y: f32,
    /// Giros de 90°.
    pub rot: u8,
    /// Ω, F, H o V (RMS para la fuente AC).
    pub value: f64,
    /// Frecuencia en Hz (solo fuente AC).
    pub freq: f64,
}

/// Terminal t (0 = "a" / "+", 1 = "b" / "-") del componente `comp`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Term {
    pub comp: u32,
    pub t: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Wire {
    pub a: Term,
    pub b: Term,
}

pub fn rot_vec(rot: u8, x: f32, y: f32) -> (f32, f32) {
    match rot % 4 {
        0 => (x, y),
        1 => (-y, x),
        2 => (-x, -y),
        _ => (y, -x),
    }
}

impl Comp {
    pub fn term_pos(&self, t: u8) -> (f32, f32) {
        let lx = if t == 0 { -LEAD } else { LEAD };
        let (dx, dy) = rot_vec(self.rot, lx, 0.0);
        (self.x + dx, self.y + dy)
    }
}

pub fn wire_points(a: (f32, f32), b: (f32, f32)) -> Vec<(f32, f32)> {
    if a.0 == b.0 || a.1 == b.1 {
        vec![a, b]
    } else {
        vec![a, (b.0, a.1), b]
    }
}

fn dist_seg(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0)
    };
    (p.0 - (a.0 + t * dx)).hypot(p.1 - (a.1 + t * dy))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Project {
    pub comps: Vec<Comp>,
    pub wires: Vec<Wire>,
    pub next_id: u32,
}

impl Project {
    pub fn comp(&self, id: u32) -> Option<&Comp> {
        self.comps.iter().find(|c| c.id == id)
    }
    pub fn comp_mut(&mut self, id: u32) -> Option<&mut Comp> {
        self.comps.iter_mut().find(|c| c.id == id)
    }
    fn unique_name(&self, kind: Kind) -> String {
        let mut n = 1;
        loop {
            let nm = format!("{}{}", kind.prefix(), n);
            if !self.comps.iter().any(|c| c.name == nm) {
                return nm;
            }
            n += 1;
        }
    }
    pub fn add(&mut self, kind: Kind, x: f32, y: f32) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let name = self.unique_name(kind);
        self.comps.push(Comp {
            id,
            kind,
            name,
            x,
            y,
            rot: 0,
            value: kind.default_value(),
            freq: 60.0,
        });
        id
    }
    pub fn add_wire(&mut self, a: Term, b: Term) -> bool {
        if a == b {
            return false;
        }
        if self
            .wires
            .iter()
            .any(|w| (w.a == a && w.b == b) || (w.a == b && w.b == a))
        {
            return false;
        }
        self.wires.push(Wire { a, b });
        true
    }
    pub fn remove_comps(&mut self, ids: &HashSet<u32>) {
        self.comps.retain(|c| !ids.contains(&c.id));
        self.wires
            .retain(|w| !ids.contains(&w.a.comp) && !ids.contains(&w.b.comp));
    }
    /// Copia los componentes indicados y los cables entre ellos.
    pub fn extract(&self, ids: &HashSet<u32>) -> (Vec<Comp>, Vec<Wire>) {
        let comps = self
            .comps
            .iter()
            .filter(|c| ids.contains(&c.id))
            .cloned()
            .collect();
        let wires = self
            .wires
            .iter()
            .filter(|w| ids.contains(&w.a.comp) && ids.contains(&w.b.comp))
            .cloned()
            .collect();
        (comps, wires)
    }
    pub fn paste(&mut self, comps: &[Comp], wires: &[Wire], dx: f32, dy: f32) -> Vec<u32> {
        let mut map: HashMap<u32, u32> = HashMap::new();
        let mut out = Vec::new();
        for c in comps {
            let mut n = c.clone();
            let id = self.next_id;
            self.next_id += 1;
            n.id = id;
            n.x += dx;
            n.y += dy;
            n.name = self.unique_name(c.kind);
            map.insert(c.id, id);
            self.comps.push(n);
            out.push(id);
        }
        for w in wires {
            if let (Some(&a), Some(&b)) = (map.get(&w.a.comp), map.get(&w.b.comp)) {
                self.wires.push(Wire {
                    a: Term { comp: a, t: w.a.t },
                    b: Term { comp: b, t: w.b.t },
                });
            }
        }
        out
    }

    pub fn hit_comp(&self, x: f32, y: f32) -> Option<u32> {
        self.comps
            .iter()
            .rev()
            .find(|c| {
                let (hw, hh) = if c.rot % 2 == 0 { (30.0, 16.0) } else { (16.0, 30.0) };
                (x - c.x).abs() <= hw && (y - c.y).abs() <= hh
            })
            .map(|c| c.id)
    }
    pub fn hit_term(&self, x: f32, y: f32, r: f32) -> Option<Term> {
        for c in self.comps.iter().rev() {
            for t in 0..2u8 {
                let (tx, ty) = c.term_pos(t);
                if (tx - x).hypot(ty - y) <= r {
                    return Some(Term { comp: c.id, t });
                }
            }
        }
        None
    }
    pub fn hit_wire(&self, x: f32, y: f32) -> Option<usize> {
        for (i, w) in self.wires.iter().enumerate() {
            if let (Some(a), Some(b)) = (self.comp(w.a.comp), self.comp(w.b.comp)) {
                let pts = wire_points(a.term_pos(w.a.t), b.term_pos(w.b.t));
                for s in pts.windows(2) {
                    if dist_seg((x, y), s[0], s[1]) <= 6.0 {
                        return Some(i);
                    }
                }
            }
        }
        None
    }
}
