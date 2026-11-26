//! Extracción de nodos (archivo de nodos / netlist) y análisis nodal modificado (MNA).
//! DC: capacitor = abierto, inductor = corto. AC: fasores RMS a la frecuencia de la fuente.
use crate::complex::{solve, Cx};
use crate::model::{Kind, Project, Term};
use crate::units::fmt_eng;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

pub struct Nodes {
    /// Nodo de cada terminal: índice = comp_index*2 + t. El nodo 0 es tierra.
    pub term_node: Vec<usize>,
    /// Número de nodos incluyendo tierra.
    pub count: usize,
}

fn find(parent: &mut Vec<usize>, x: usize) -> usize {
    let mut r = x;
    while parent[r] != r {
        r = parent[r];
    }
    let mut c = x;
    while parent[c] != r {
        let nx = parent[c];
        parent[c] = r;
        c = nx;
    }
    r
}

/// Une los terminales conectados por cables. Tierra = terminal "-" de la primera fuente.
pub fn build_nodes(p: &Project) -> Nodes {
    let n = p.comps.len();
    let mut parent: Vec<usize> = (0..2 * n).collect();
    let idx: HashMap<u32, usize> = p.comps.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
    for w in &p.wires {
        if let (Some(&ia), Some(&ib)) = (idx.get(&w.a.comp), idx.get(&w.b.comp)) {
            let ra = find(&mut parent, ia * 2 + w.a.t as usize);
            let rb = find(&mut parent, ib * 2 + w.b.t as usize);
            if ra != rb {
                parent[ra] = rb;
            }
        }
    }
    let gterm = p
        .comps
        .iter()
        .position(|c| c.kind.is_source())
        .map(|i| i * 2 + 1)
        .or(if n > 0 { Some(1) } else { None });
    let mut label: HashMap<usize, usize> = HashMap::new();
    let mut count = 0usize;
    if let Some(g) = gterm {
        let r = find(&mut parent, g);
        label.insert(r, 0);
        count = 1;
    }
    let mut term_node = vec![0usize; 2 * n];
    for t in 0..2 * n {
        let r = find(&mut parent, t);
        let l = match label.get(&r) {
            Some(&l) => l,
            None => {
                let v = count;
                count += 1;
                label.insert(r, v);
                v
            }
        };
        term_node[t] = l;
    }
    Nodes { term_node, count }
}

fn term_name(t: usize) -> &'static str {
    if t == 0 {
        "a"
    } else {
        "b"
    }
}

/// Archivo de nodos en formato tipo SPICE, más tabla de conexiones por nodo.
pub fn netlist_text(p: &Project, name: &str) -> String {
    let nd = build_nodes(p);
    let mut s = String::new();
    s.push_str("* eCalc - archivo de nodos (netlist)\n");
    s.push_str(&format!("* Proyecto: {name}\n"));
    s.push_str("* Nodo 0 = tierra (terminal 'b' de la primera fuente)\n");
    s.push_str("* Terminal a = izquierdo/'+' (sin rotar), b = derecho/'-'\n");
    s.push_str("* Formato: nombre nodo_a nodo_b valor [tipo parametros]\n\n");
    for (i, c) in p.comps.iter().enumerate() {
        let (a, b) = (nd.term_node[i * 2], nd.term_node[i * 2 + 1]);
        match c.kind {
            Kind::AcSource => s.push_str(&format!(
                "{} {} {} AC {} {}   * V RMS, Hz\n",
                c.name, a, b, c.value, c.freq
            )),
            Kind::DcSource => s.push_str(&format!("{} {} {} DC {}   * V\n", c.name, a, b, c.value)),
            k => s.push_str(&format!(
                "{} {} {} {}   * {}\n",
                c.name,
                a,
                b,
                c.value,
                k.unit()
            )),
        }
    }
    s.push_str(&format!("\n* Nodos: {} (incluida tierra)\n", nd.count));
    for node in 0..nd.count {
        let mut v = Vec::new();
        for (i, c) in p.comps.iter().enumerate() {
            for t in 0..2 {
                if nd.term_node[i * 2 + t] == node {
                    v.push(format!("{}.{}", c.name, term_name(t)));
                }
            }
        }
        s.push_str(&format!("* Nodo {}: {}\n", node, v.join(", ")));
    }
    s.push_str(".end\n");
    s
}

#[derive(Serialize, Clone, Debug)]
pub struct NodeV {
    pub node: usize,
    pub v_mag: f64,
    pub v_phase_deg: f64,
}
#[derive(Serialize, Clone, Debug)]
pub struct CompRes {
    pub name: String,
    pub kind: String,
    pub value: f64,
    pub node_a: usize,
    pub node_b: usize,
    pub v_mag: f64,
    pub v_phase_deg: f64,
    pub i_mag: f64,
    pub i_phase_deg: f64,
    pub p_w: f64,
    pub q_var: f64,
    pub z_mag: Option<f64>,
    pub z_phase_deg: Option<f64>,
}
#[derive(Serialize, Clone, Debug)]
pub struct SrcRes {
    pub name: String,
    pub kind: String,
    pub node_plus: usize,
    pub node_minus: usize,
    pub e_mag: f64,
    pub i_mag: f64,
    pub i_phase_deg: f64,
    pub p_w: f64,
    pub q_var: f64,
    pub s_va: f64,
    pub power_factor: Option<f64>,
    pub zeq_mag: Option<f64>,
    pub zeq_phase_deg: Option<f64>,
}
#[derive(Serialize, Clone, Debug)]
pub struct ModeRes {
    pub mode: String,
    pub ac: bool,
    pub freq_hz: f64,
    pub nodes: Vec<NodeV>,
    pub components: Vec<CompRes>,
    pub sources: Vec<SrcRes>,
    pub p_delivered_w: f64,
    pub p_dissipated_w: f64,
    pub q_total_var: f64,
}
#[derive(Serialize, Clone, Debug)]
pub struct Analysis {
    pub project: String,
    pub topology: String,
    pub n_nodes: usize,
    pub n_components: usize,
    pub warnings: Vec<String>,
    pub modes: Vec<ModeRes>,
}

fn admittance(kind: Kind, value: f64, ac: bool, omega: f64) -> Cx {
    match kind {
        Kind::Resistor => Cx::new(1.0 / value.max(1e-9), 0.0),
        Kind::Inductor => {
            if ac {
                let x = omega * value;
                if x < 1e-12 {
                    Cx::new(1e9, 0.0)
                } else {
                    Cx::new(0.0, -1.0 / x)
                }
            } else {
                Cx::new(1e6, 0.0) // corto en DC
            }
        }
        Kind::Capacitor => {
            if ac {
                Cx::new(0.0, omega * value)
            } else {
                Cx::new(1e-12, 0.0) // abierto en DC
            }
        }
        _ => Cx::ZERO,
    }
}

fn stamp(a: &mut [Vec<Cx>], na: usize, nb: usize, y: Cx) {
    if na > 0 {
        a[na - 1][na - 1] += y;
    }
    if nb > 0 {
        a[nb - 1][nb - 1] += y;
    }
    if na > 0 && nb > 0 {
        a[na - 1][nb - 1] -= y;
        a[nb - 1][na - 1] -= y;
    }
}

fn pol(z: Cx, ac: bool) -> (f64, f64) {
    if ac {
        (z.abs(), z.arg_deg())
    } else {
        (z.re, 0.0)
    }
}

fn solve_mode(p: &Project, nd: &Nodes, ac: bool, freq: f64) -> Result<ModeRes, String> {
    let omega = if ac { 2.0 * std::f64::consts::PI * freq } else { 0.0 };
    let nn = nd.count - 1;
    let m = p.comps.iter().filter(|c| c.kind.is_source()).count();
    let dim = nn + m;
    let mut a = vec![vec![Cx::ZERO; dim]; dim];
    let mut b = vec![Cx::ZERO; dim];
    for i in 0..nn {
        a[i][i] += Cx::new(1e-12, 0.0); // evita nodos flotantes
    }
    let mut k = 0usize;
    for (ci, c) in p.comps.iter().enumerate() {
        let na = nd.term_node[ci * 2];
        let nb = nd.term_node[ci * 2 + 1];
        if c.kind.is_source() {
            let row = nn + k;
            k += 1;
            if na > 0 {
                a[na - 1][row] += Cx::new(1.0, 0.0);
                a[row][na - 1] += Cx::new(1.0, 0.0);
            }
            if nb > 0 {
                a[nb - 1][row] -= Cx::new(1.0, 0.0);
                a[row][nb - 1] -= Cx::new(1.0, 0.0);
            }
            let e = match c.kind {
                Kind::AcSource if ac => c.value,
                Kind::DcSource if !ac => c.value,
                _ => 0.0,
            };
            b[row] = Cx::new(e, 0.0);
        } else {
            stamp(&mut a, na, nb, admittance(c.kind, c.value, ac, omega));
        }
    }
    let x = solve(a, b).ok_or("Circuito singular: revisa fuentes en paralelo o lazos de fuentes.")?;
    if x.iter().any(|z| !z.re.is_finite() || !z.im.is_finite() || z.abs() > 1e11) {
        return Err("Circuito singular: revisa fuentes en paralelo o lazos de fuentes.".into());
    }
    let volt = |n: usize| if n == 0 { Cx::ZERO } else { x[n - 1] };
    let clean = |z: Cx| -> Cx {
        if !ac && z.abs() < 1e-11 {
            Cx::ZERO
        } else {
            z
        }
    };

    let nodes: Vec<NodeV> = (0..nd.count)
        .map(|n| {
            let (mag, ph) = pol(volt(n), ac);
            NodeV { node: n, v_mag: mag, v_phase_deg: ph }
        })
        .collect();

    let mut components = Vec::new();
    let mut sources = Vec::new();
    let (mut p_deliv, mut p_diss, mut q_tot) = (0.0, 0.0, 0.0);
    let mut k = 0usize;
    for (ci, c) in p.comps.iter().enumerate() {
        let na = nd.term_node[ci * 2];
        let nb = nd.term_node[ci * 2 + 1];
        let v = volt(na) - volt(nb);
        if c.kind.is_source() {
            let i_del = clean(-x[nn + k]);
            k += 1;
            let active = (c.kind == Kind::AcSource) == ac;
            if !active {
                continue; // fuente anulada (cortocircuito) en este modo
            }
            let s = v * i_del.conj();
            let (imag, iph) = pol(i_del, ac);
            let zeq = if i_del.abs() > 1e-15 { Some(v / i_del) } else { None };
            let sva = s.abs();
            p_deliv += s.re;
            q_tot += s.im;
            sources.push(SrcRes {
                name: c.name.clone(),
                kind: c.kind.label().into(),
                node_plus: na,
                node_minus: nb,
                e_mag: pol(v, ac).0,
                i_mag: imag,
                i_phase_deg: iph,
                p_w: s.re,
                q_var: s.im,
                s_va: sva,
                power_factor: if ac && sva > 1e-18 { Some(s.re / sva) } else { None },
                zeq_mag: zeq.map(|z| pol(z, ac).0),
                zeq_phase_deg: zeq.map(|z| if ac { z.arg_deg() } else { 0.0 }),
            });
        } else {
            let y = admittance(c.kind, c.value, ac, omega);
            let i = clean(v * y);
            let s = v * i.conj();
            let (vm, vp) = pol(v, ac);
            let (im, ip) = pol(i, ac);
            let z = if ac { Some(Cx::new(1.0, 0.0) / y) } else { None };
            p_diss += s.re;
            components.push(CompRes {
                name: c.name.clone(),
                kind: c.kind.label().into(),
                value: c.value,
                node_a: na,
                node_b: nb,
                v_mag: vm,
                v_phase_deg: vp,
                i_mag: im,
                i_phase_deg: ip,
                p_w: if ac { s.re } else { v.re * i.re },
                q_var: if ac { s.im } else { 0.0 },
                z_mag: z.map(|z| z.abs()),
                z_phase_deg: z.map(|z| z.arg_deg()),
            });
        }
    }
    Ok(ModeRes {
        mode: if ac { "AC".into() } else { "DC".into() },
        ac,
        freq_hz: if ac { freq } else { 0.0 },
        nodes,
        components,
        sources,
        p_delivered_w: p_deliv,
        p_dissipated_w: p_diss,
        q_total_var: q_tot,
    })
}

fn topology(p: &Project, nd: &Nodes) -> String {
    let k = p.comps.len();
    let mut deg = vec![0usize; nd.count];
    for &n in &nd.term_node {
        deg[n] += 1;
    }
    if nd.count == 2 && k >= 2 {
        "Paralelo (todos los elementos entre los mismos 2 nodos)".into()
    } else if k >= 3 && nd.count == k && deg.iter().all(|&d| d == 2) {
        "Serie (lazo único)".into()
    } else {
        "Mixto (serie-paralelo / general)".into()
    }
}

pub fn analyze(p: &Project, name: &str) -> Result<Analysis, String> {
    if p.comps.is_empty() {
        return Err("El circuito está vacío.".into());
    }
    let has_ac = p.comps.iter().any(|c| c.kind == Kind::AcSource);
    let has_dc = p.comps.iter().any(|c| c.kind == Kind::DcSource);
    if !has_ac && !has_dc {
        return Err("Agrega al menos una fuente (AC o DC).".into());
    }
    for c in &p.comps {
        match c.kind {
            Kind::Resistor | Kind::Capacitor | Kind::Inductor if c.value <= 0.0 => {
                return Err(format!("{}: el valor debe ser mayor que 0.", c.name))
            }
            _ => {}
        }
    }
    let nd = build_nodes(p);
    let mut warnings = Vec::new();
    let mut connected: HashSet<Term> = HashSet::new();
    for w in &p.wires {
        connected.insert(w.a);
        connected.insert(w.b);
    }
    for c in &p.comps {
        for t in 0..2u8 {
            if !connected.contains(&Term { comp: c.id, t }) {
                warnings.push(format!("{}.{} no tiene ningún cable conectado.", c.name, term_name(t as usize)));
            }
        }
    }
    let ac_freqs: Vec<f64> = p
        .comps
        .iter()
        .filter(|c| c.kind == Kind::AcSource)
        .map(|c| c.freq)
        .collect();
    let freq = ac_freqs.first().copied().unwrap_or(0.0);
    if has_ac {
        if freq <= 0.0 {
            return Err("La frecuencia de la fuente AC debe ser mayor que 0.".into());
        }
        if ac_freqs.iter().any(|&f| (f - freq).abs() > 1e-9) {
            warnings.push(format!(
                "Hay fuentes AC con distinta frecuencia: se analiza todo a {} Hz.",
                freq
            ));
        }
    }
    let mut modes = Vec::new();
    if has_dc {
        modes.push(solve_mode(p, &nd, false, 0.0)?);
    }
    if has_ac {
        modes.push(solve_mode(p, &nd, true, freq)?);
    }
    if has_ac && has_dc {
        warnings.push("Circuito con fuentes AC y DC: se muestran los análisis por separado (superposición).".into());
    }
    Ok(Analysis {
        project: name.to_string(),
        topology: topology(p, &nd),
        n_nodes: nd.count,
        n_components: p.comps.len(),
        warnings,
        modes,
    })
}

fn phasor(mag: f64, deg: f64, unit: &str, ac: bool) -> String {
    if ac {
        format!("{} <{:.2}°", fmt_eng(mag, unit), deg)
    } else {
        fmt_eng(mag, unit)
    }
}

pub fn report_text(a: &Analysis) -> String {
    let mut s = String::new();
    s.push_str("===== eCalc - Resultados del análisis =====\n");
    s.push_str(&format!("Proyecto  : {}\n", a.project));
    s.push_str(&format!("Topología : {}\n", a.topology));
    s.push_str(&format!(
        "Nodos     : {} (incluida tierra, nodo 0)\nComponentes: {}\n",
        a.n_nodes, a.n_components
    ));
    s.push_str("Convención: RMS; corriente en pasivos de terminal a -> b; fasores como magnitud <ángulo.\n");
    for w in &a.warnings {
        s.push_str(&format!("AVISO: {w}\n"));
    }
    for m in &a.modes {
        s.push_str("\n");
        if m.ac {
            s.push_str(&format!("---------- Análisis AC  (f = {} Hz) ----------\n", fmt_eng(m.freq_hz, "Hz")));
        } else {
            s.push_str("---------- Análisis DC ----------\n");
        }
        s.push_str("\nTensiones de nodo (respecto al nodo 0):\n");
        for n in &m.nodes {
            s.push_str(&format!("  Nodo {:>2}: {}\n", n.node, phasor(n.v_mag, n.v_phase_deg, "V", m.ac)));
        }
        s.push_str("\nComponentes pasivos:\n");
        for c in &m.components {
            s.push_str(&format!(
                "  {} [{} = {}]  nodos {}-{}\n",
                c.name,
                c.kind,
                fmt_eng(c.value, match c.kind.as_str() { "Resistencia" => "Ω", "Capacitor" => "F", _ => "H" }),
                c.node_a,
                c.node_b
            ));
            s.push_str(&format!("      V = {}\n", phasor(c.v_mag, c.v_phase_deg, "V", m.ac)));
            s.push_str(&format!("      I = {}\n", phasor(c.i_mag, c.i_phase_deg, "A", m.ac)));
            if m.ac {
                if let (Some(z), Some(zp)) = (c.z_mag, c.z_phase_deg) {
                    s.push_str(&format!("      Z = {}\n", phasor(z, zp, "Ω", true)));
                }
                s.push_str(&format!(
                    "      P = {}   Q = {}\n",
                    fmt_eng(c.p_w, "W"),
                    fmt_eng(c.q_var, "var")
                ));
            } else {
                s.push_str(&format!("      P = {}\n", fmt_eng(c.p_w, "W")));
            }
        }
        s.push_str("\nFuentes:\n");
        for r in &m.sources {
            s.push_str(&format!(
                "  {} [{}]  nodos {}(+) {}(-)\n",
                r.name, r.kind, r.node_plus, r.node_minus
            ));
            s.push_str(&format!("      E = {}\n", fmt_eng(r.e_mag, "V")));
            s.push_str(&format!("      I entregada = {}\n", phasor(r.i_mag, r.i_phase_deg, "A", m.ac)));
            match (r.zeq_mag, r.zeq_phase_deg) {
                (Some(z), Some(zp)) => s.push_str(&format!(
                    "      Impedancia vista E/I = {}\n",
                    phasor(z, zp, "Ω", m.ac)
                )),
                _ => s.push_str("      Impedancia vista E/I = infinita (circuito abierto)\n"),
            }
            s.push_str(&format!("      P entregada = {}\n", fmt_eng(r.p_w, "W")));
            if m.ac {
                s.push_str(&format!(
                    "      Q = {}   S = {}",
                    fmt_eng(r.q_var, "var"),
                    fmt_eng(r.s_va, "VA")
                ));
                if let Some(pf) = r.power_factor {
                    s.push_str(&format!("   factor de potencia = {:.4}", pf));
                }
                s.push('\n');
            }
        }
        s.push_str(&format!(
            "\nBalance: P entregada = {} ; P disipada = {}",
            fmt_eng(m.p_delivered_w, "W"),
            fmt_eng(m.p_dissipated_w, "W")
        ));
        if m.ac {
            s.push_str(&format!(" ; Q total = {}", fmt_eng(m.q_total_var, "var")));
        }
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Term;

    fn t(c: u32, t: u8) -> Term {
        Term { comp: c, t }
    }

    #[test]
    fn serie_dc() {
        let mut p = Project::default();
        let v = p.add(Kind::DcSource, 0.0, 0.0);
        let r1 = p.add(Kind::Resistor, 0.0, 0.0);
        let r2 = p.add(Kind::Resistor, 0.0, 0.0);
        p.comp_mut(r1).unwrap().value = 100.0;
        p.comp_mut(r2).unwrap().value = 100.0;
        p.add_wire(t(v, 0), t(r1, 0));
        p.add_wire(t(r1, 1), t(r2, 0));
        p.add_wire(t(r2, 1), t(v, 1));
        let a = analyze(&p, "t").unwrap();
        assert_eq!(a.topology, "Serie (lazo único)");
        let s = &a.modes[0].sources[0];
        assert!((s.i_mag - 0.05).abs() < 1e-9);
        assert!((s.zeq_mag.unwrap() - 200.0).abs() < 1e-6);
        assert!((s.p_w - 0.5).abs() < 1e-9);
    }

    #[test]
    fn paralelo_dc() {
        let mut p = Project::default();
        let v = p.add(Kind::DcSource, 0.0, 0.0);
        let r1 = p.add(Kind::Resistor, 0.0, 0.0);
        let r2 = p.add(Kind::Resistor, 0.0, 0.0);
        p.comp_mut(r1).unwrap().value = 100.0;
        p.comp_mut(r2).unwrap().value = 100.0;
        p.add_wire(t(v, 0), t(r1, 0));
        p.add_wire(t(r1, 0), t(r2, 0));
        p.add_wire(t(v, 1), t(r1, 1));
        p.add_wire(t(r1, 1), t(r2, 1));
        let a = analyze(&p, "t").unwrap();
        assert!(a.topology.starts_with("Paralelo"));
        assert!((a.modes[0].sources[0].zeq_mag.unwrap() - 50.0).abs() < 1e-6);
    }

    #[test]
    fn rl_ac() {
        let mut p = Project::default();
        let v = p.add(Kind::AcSource, 0.0, 0.0);
        let r = p.add(Kind::Resistor, 0.0, 0.0);
        let l = p.add(Kind::Inductor, 0.0, 0.0);
        p.comp_mut(v).unwrap().value = 120.0;
        p.comp_mut(r).unwrap().value = 100.0;
        p.comp_mut(l).unwrap().value = 0.1;
        p.add_wire(t(v, 0), t(r, 0));
        p.add_wire(t(r, 1), t(l, 0));
        p.add_wire(t(l, 1), t(v, 1));
        let a = analyze(&p, "t").unwrap();
        let xl = 2.0 * std::f64::consts::PI * 60.0 * 0.1;
        let z = (100.0f64.powi(2) + xl * xl).sqrt();
        let s = &a.modes[0].sources[0];
        assert!((s.zeq_mag.unwrap() - z).abs() < 1e-6);
        assert!((s.power_factor.unwrap() - 100.0 / z).abs() < 1e-9);
    }

    #[test]
    fn sin_fuente() {
        let mut p = Project::default();
        p.add(Kind::Resistor, 0.0, 0.0);
        assert!(analyze(&p, "t").is_err());
    }
}
