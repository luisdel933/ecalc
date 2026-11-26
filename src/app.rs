//! Interfaz principal de eCalc (egui/eframe).
use crate::model::*;
use crate::{analysis, calc, io, symbols, tools, units};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Key, Modifiers, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::collections::HashSet;

const MANUAL: &str = include_str!("../MANUAL.md");

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Place(Kind),
    Wire,
}

#[derive(Clone, Copy)]
enum Act {
    New,
    Open,
    Close,
    Save,
    SaveAs,
    Exit,
    Copy,
    Cut,
    Paste,
    Delete,
    SelectAll,
    SelectNone,
    SelectInvert,
    Rotate,
    Analyze,
    ExportNet,
    ExportResults,
    Awg,
    Calc,
    Manual,
    About,
}

struct Doc {
    name: String,
    path: Option<String>,
    proj: Project,
    modified: bool,
    sel: HashSet<u32>,
    sel_wire: Option<usize>,
    wire_start: Option<Term>,
    drag_accum: Vec2,
    dragging: bool,
    box_start: Option<Pos2>,
}

impl Doc {
    fn new(name: String, path: Option<String>, proj: Project) -> Self {
        Doc {
            name,
            path,
            proj,
            modified: false,
            sel: HashSet::new(),
            sel_wire: None,
            wire_start: None,
            drag_accum: Vec2::ZERO,
            dragging: false,
            box_start: None,
        }
    }
}

struct EditState {
    doc: usize,
    id: u32,
    kind: Kind,
    name: String,
    value: String,
    freq: String,
    error: Option<String>,
    first: bool,
}

impl EditState {
    fn new(doc: usize, c: &Comp) -> Self {
        EditState {
            doc,
            id: c.id,
            kind: c.kind,
            name: c.name.clone(),
            value: units::fmt_input(c.value),
            freq: units::fmt_input(c.freq),
            error: None,
            first: true,
        }
    }
}

struct Clip {
    comps: Vec<Comp>,
    wires: Vec<Wire>,
    n: u32,
}

struct ReportView {
    name: String,
    report: String,
    netlist: String,
    json: String,
}

struct AwgState {
    length: f64,
    current: f64,
    density: f64,
    voltage: f64,
}

struct CalcState {
    input: String,
    history: Vec<String>,
    ans: f64,
}

pub struct App {
    docs: Vec<Doc>,
    cur: usize,
    untitled: u32,
    tool: Tool,
    clipboard: Option<Clip>,
    edit: Option<EditState>,
    report: Option<ReportView>,
    report_tab: u8,
    show_awg: bool,
    show_calc: bool,
    show_manual: bool,
    show_about: bool,
    awg: AwgState,
    calc: CalcState,
    confirm_close: Option<usize>,
    web_open: Option<String>,
    status: String,
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

fn file_stem(p: &str) -> String {
    let base = p.rsplit(['/', '\\']).next().unwrap_or(p);
    match base.rsplit_once('.') {
        Some((s, _)) if !s.is_empty() => s.to_string(),
        _ => base.to_string(),
    }
}

fn value_label(k: Kind) -> &'static str {
    match k {
        Kind::Resistor => "Resistencia (Ω):",
        Kind::Capacitor => "Capacitancia (F):",
        Kind::Inductor => "Inductancia (H):",
        Kind::AcSource => "Tensión RMS (V):",
        Kind::DcSource => "Tensión (V):",
    }
}

fn comp_label(c: &Comp) -> String {
    match c.kind {
        Kind::AcSource => format!("{} / {}", units::fmt_eng(c.value, "V"), units::fmt_eng(c.freq, "Hz")),
        k => units::fmt_eng(c.value, k.unit()),
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        App {
            docs: Vec::new(),
            cur: 0,
            untitled: 0,
            tool: Tool::Select,
            clipboard: None,
            edit: None,
            report: None,
            report_tab: 0,
            show_awg: false,
            show_calc: false,
            show_manual: false,
            show_about: false,
            awg: AwgState { length: 10.0, current: 5.0, density: 4.0, voltage: 12.0 },
            calc: CalcState { input: String::new(), history: Vec::new(), ans: 0.0 },
            confirm_close: None,
            web_open: None,
            status: "Listo. Usa Archivo > Nuevo (Ctrl+N) para crear un circuito.".into(),
        }
    }

    // ---------------------------------------------------------------- acciones
    fn new_doc(&mut self) {
        self.untitled += 1;
        let name = format!("Circuito {}", self.untitled);
        self.docs.push(Doc::new(name, None, Project::default()));
        self.cur = self.docs.len() - 1;
        self.tool = Tool::Select;
        self.status = "Nuevo cuadro de edición creado.".into();
    }

    fn open_file(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some((path, text)) = io::pick_open() {
                self.open_from_text(Some(path), &text);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.web_open = Some(String::new());
        }
    }

    fn open_from_text(&mut self, path: Option<String>, text: &str) {
        match serde_json::from_str::<Project>(text) {
            Ok(proj) => {
                let name = path.as_deref().map(file_stem).unwrap_or_else(|| "Importado".into());
                self.docs.push(Doc::new(name.clone(), path, proj));
                self.cur = self.docs.len() - 1;
                self.tool = Tool::Select;
                self.status = format!("Abierto: {name}");
            }
            Err(e) => self.status = format!("Archivo de proyecto inválido: {e}"),
        }
    }

    fn save(&mut self, as_new: bool) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let json = match serde_json::to_string_pretty(&d.proj) {
            Ok(j) => j,
            Err(e) => {
                self.status = format!("Error: {e}");
                return;
            }
        };
        let target = if as_new { None } else { d.path.clone() };
        let res: Result<Option<String>, String> = match target {
            Some(p) => io::write_path(&p, &json).map(|_| Some(p)),
            None => io::save_dialog(&format!("{}.ecalc", sanitize(&d.name)), "ecalc", "Proyecto eCalc", &json),
        };
        match res {
            Ok(Some(p)) => {
                d.name = file_stem(&p);
                d.path = Some(p.clone());
                d.modified = false;
                self.status = format!("Guardado: {p}");
            }
            Ok(None) => {}
            Err(e) => self.status = format!("Error al guardar: {e}"),
        }
    }

    fn request_close(&mut self, idx: usize) {
        if idx >= self.docs.len() {
            return;
        }
        if self.docs[idx].modified {
            self.confirm_close = Some(idx);
        } else {
            self.close_now(idx);
        }
    }

    fn close_now(&mut self, idx: usize) {
        if idx < self.docs.len() {
            self.docs.remove(idx);
            self.edit = None;
            if self.cur >= self.docs.len() && self.cur > 0 {
                self.cur = self.docs.len() - 1;
            }
        }
    }

    fn copy_sel(&mut self, cut: bool) {
        if let Some(d) = self.docs.get_mut(self.cur) {
            if d.sel.is_empty() {
                return;
            }
            let (comps, wires) = d.proj.extract(&d.sel);
            self.clipboard = Some(Clip { comps, wires, n: 1 });
            if cut {
                let ids = std::mem::take(&mut d.sel);
                d.proj.remove_comps(&ids);
                d.sel_wire = None;
                d.modified = true;
            }
            self.status = if cut { "Cortado.".into() } else { "Copiado.".into() };
        }
    }

    fn paste(&mut self) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        if let Some(clip) = self.clipboard.as_mut() {
            let off = 40.0 * clip.n as f32;
            clip.n += 1;
            let ids = d.proj.paste(&clip.comps, &clip.wires, off, off);
            d.sel = ids.into_iter().collect();
            d.sel_wire = None;
            d.modified = true;
            self.status = "Pegado.".into();
        }
    }

    fn delete_sel(&mut self) {
        if let Some(d) = self.docs.get_mut(self.cur) {
            if let Some(wi) = d.sel_wire.take() {
                if wi < d.proj.wires.len() {
                    d.proj.wires.remove(wi);
                    d.modified = true;
                }
            }
            if !d.sel.is_empty() {
                let ids = std::mem::take(&mut d.sel);
                d.proj.remove_comps(&ids);
                d.modified = true;
            }
        }
    }

    fn rotate_sel(&mut self) {
        if let Some(d) = self.docs.get_mut(self.cur) {
            let ids = d.sel.clone();
            for c in d.proj.comps.iter_mut() {
                if ids.contains(&c.id) {
                    c.rot = (c.rot + 1) % 4;
                    d.modified = true;
                }
            }
        }
    }

    fn run_analysis(&mut self) {
        let Some(d) = self.docs.get(self.cur) else { return };
        let name = d.name.clone();
        let netlist = analysis::netlist_text(&d.proj, &name);
        match analysis::analyze(&d.proj, &name) {
            Ok(a) => {
                let report = analysis::report_text(&a);
                let json = serde_json::to_string_pretty(&a).unwrap_or_default();
                self.report = Some(ReportView { name, report, netlist, json });
                self.status = "Análisis completado.".into();
            }
            Err(e) => {
                self.report = Some(ReportView {
                    name,
                    report: format!("No se pudo analizar el circuito:\n\n{e}"),
                    netlist,
                    json: String::new(),
                });
                self.status = format!("Error de análisis: {e}");
            }
        }
        self.report_tab = 0;
    }

    /// what: 0 = nodos, 1 = resultados, 2 = json
    fn export(&mut self, what: u8) {
        let Some(r) = &self.report else { return };
        let (content, ext, desc) = match what {
            0 => (r.netlist.clone(), "net", "Archivo de nodos"),
            1 => (r.report.clone(), "txt", "Resultados"),
            _ => (r.json.clone(), "json", "Resultados JSON"),
        };
        let fname = format!("{}.{}", sanitize(&r.name), ext);
        match io::save_dialog(&fname, ext, desc, &content) {
            Ok(Some(p)) => self.status = format!("Guardado: {p}"),
            Ok(None) => {}
            Err(e) => self.status = format!("Error al guardar: {e}"),
        }
    }

    fn do_act(&mut self, ctx: &egui::Context, a: Act) {
        let has_doc = !self.docs.is_empty();
        match a {
            Act::New => self.new_doc(),
            Act::Open => self.open_file(),
            Act::Close => {
                if has_doc {
                    self.request_close(self.cur)
                }
            }
            Act::Save => self.save(false),
            Act::SaveAs => self.save(true),
            Act::Exit => {
                #[cfg(not(target_arch = "wasm32"))]
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                #[cfg(target_arch = "wasm32")]
                {
                    let _ = ctx;
                    self.status = "En la versión web, cierra la pestaña del navegador.".into();
                }
            }
            Act::Copy => self.copy_sel(false),
            Act::Cut => self.copy_sel(true),
            Act::Paste => self.paste(),
            Act::Delete => self.delete_sel(),
            Act::SelectAll => {
                if let Some(d) = self.docs.get_mut(self.cur) {
                    d.sel = d.proj.comps.iter().map(|c| c.id).collect();
                    d.sel_wire = None;
                }
            }
            Act::SelectNone => {
                if let Some(d) = self.docs.get_mut(self.cur) {
                    d.sel.clear();
                    d.sel_wire = None;
                }
            }
            Act::SelectInvert => {
                if let Some(d) = self.docs.get_mut(self.cur) {
                    d.sel = d.proj.comps.iter().map(|c| c.id).filter(|id| !d.sel.contains(id)).collect();
                }
            }
            Act::Rotate => self.rotate_sel(),
            Act::Analyze => self.run_analysis(),
            Act::ExportNet => {
                self.run_analysis();
                self.export(0);
            }
            Act::ExportResults => {
                self.run_analysis();
                self.export(1);
            }
            Act::Awg => self.show_awg = true,
            Act::Calc => self.show_calc = true,
            Act::Manual => self.show_manual = true,
            Act::About => self.show_about = true,
        }
    }

    // ---------------------------------------------------------------- atajos
    fn shortcuts(&mut self, ctx: &egui::Context) {
        let typing = ctx.wants_keyboard_input();
        let mut acts: Vec<Act> = Vec::new();
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND, Key::N) {
                acts.push(Act::New);
            }
            if i.consume_key(Modifiers::COMMAND, Key::O) {
                acts.push(Act::Open);
            }
            if i.consume_key(Modifiers::COMMAND, Key::S) {
                acts.push(Act::Save);
            }
            if i.consume_key(Modifiers::COMMAND, Key::W) {
                acts.push(Act::Close);
            }
            if i.consume_key(Modifiers::NONE, Key::F5) {
                acts.push(Act::Analyze);
            }
            if !typing {
                for e in &i.events {
                    match e {
                        egui::Event::Copy => acts.push(Act::Copy),
                        egui::Event::Cut => acts.push(Act::Cut),
                        egui::Event::Paste(_) => acts.push(Act::Paste),
                        _ => {}
                    }
                }
                if i.consume_key(Modifiers::COMMAND, Key::A) {
                    acts.push(Act::SelectAll);
                }
                if i.consume_key(Modifiers::NONE, Key::Delete) || i.consume_key(Modifiers::NONE, Key::Backspace) {
                    acts.push(Act::Delete);
                }
                if i.consume_key(Modifiers::NONE, Key::R) {
                    acts.push(Act::Rotate);
                }
            }
        });
        if !typing && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.tool = Tool::Select;
            if let Some(d) = self.docs.get_mut(self.cur) {
                d.wire_start = None;
            }
        }
        for a in acts {
            self.do_act(ctx, a);
        }
    }

    // ---------------------------------------------------------------- menús
    fn menu_bar(&mut self, ctx: &egui::Context) {
        let has_doc = !self.docs.is_empty();
        let mut act: Option<Act> = None;
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                let mut item = |ui: &mut egui::Ui, label: &str, sc: &str, enabled: bool, a: Act| {
                    if ui.add_enabled(enabled, egui::Button::new(label).shortcut_text(sc)).clicked() {
                        act = Some(a);
                        ui.close_menu();
                    }
                };
                ui.menu_button("Archivo", |ui| {
                    item(ui, "Nuevo", "Ctrl+N", true, Act::New);
                    item(ui, "Abrir…", "Ctrl+O", true, Act::Open);
                    item(ui, "Cerrar", "Ctrl+W", has_doc, Act::Close);
                    ui.separator();
                    item(ui, "Guardar", "Ctrl+S", has_doc, Act::Save);
                    item(ui, "Guardar como…", "", has_doc, Act::SaveAs);
                    ui.separator();
                    item(ui, "Salir", "", true, Act::Exit);
                });
                ui.menu_button("Edición", |ui| {
                    item(ui, "Copiar", "Ctrl+C", has_doc, Act::Copy);
                    item(ui, "Cortar", "Ctrl+X", has_doc, Act::Cut);
                    item(ui, "Pegar", "Ctrl+V", has_doc, Act::Paste);
                    item(ui, "Eliminar", "Supr", has_doc, Act::Delete);
                    ui.separator();
                    item(ui, "Rotar 90°", "R", has_doc, Act::Rotate);
                    ui.menu_button("Selección", |ui| {
                        item(ui, "Seleccionar todo", "Ctrl+A", has_doc, Act::SelectAll);
                        item(ui, "Deseleccionar", "", has_doc, Act::SelectNone);
                        item(ui, "Invertir selección", "", has_doc, Act::SelectInvert);
                    });
                });
                ui.menu_button("Circuito", |ui| {
                    item(ui, "Analizar circuito", "F5", has_doc, Act::Analyze);
                    item(ui, "Exportar archivo de nodos (.net)…", "", has_doc, Act::ExportNet);
                    item(ui, "Exportar resultados (.txt)…", "", has_doc, Act::ExportResults);
                });
                ui.menu_button("Herramientas", |ui| {
                    item(ui, "AWG", "", true, Act::Awg);
                    item(ui, "Calculadora", "", true, Act::Calc);
                });
                ui.menu_button("Ayuda", |ui| {
                    item(ui, "Manual de usuario", "", true, Act::Manual);
                    item(ui, "Acerca de (About)", "", true, Act::About);
                });
            });
        });
        if let Some(a) = act {
            self.do_act(ctx, a);
        }
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        let hint = match self.tool {
            Tool::Select => "Clic: seleccionar · Arrastrar: mover o selección múltiple · Doble clic: editar valor · R: rotar · Supr: borrar".to_string(),
            Tool::Place(k) => format!("Clic en el lienzo para colocar: {} · Clic derecho o Esc: terminar", k.label()),
            Tool::Wire => "Clic en un terminal y luego en otro para unirlos · Clic derecho o Esc: cancelar".to_string(),
        };
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                ui.separator();
                ui.weak(hint);
            });
        });
    }

    fn tool_panel(&mut self, ctx: &egui::Context) {
        let mut analyze = false;
        let mut rotate = false;
        egui::SidePanel::left("tools").resizable(false).exact_width(96.0).show(ctx, |ui| {
            ui.add_space(4.0);
            ui.strong("Componentes");
            ui.add_space(4.0);
            ui.selectable_value(&mut self.tool, Tool::Select, "Seleccionar");
            ui.selectable_value(&mut self.tool, Tool::Wire, "Cable");
            ui.separator();
            for k in Kind::ALL {
                let sel = self.tool == Tool::Place(k);
                if icon_button(ui, sel, k).clicked() {
                    self.tool = Tool::Place(k);
                }
            }
            ui.separator();
            if ui.button("Rotar (R)").clicked() {
                rotate = true;
            }
            if ui.button("Analizar (F5)").clicked() {
                analyze = true;
            }
        });
        if rotate {
            self.rotate_sel();
        }
        if analyze {
            self.run_analysis();
        }
    }

    // ---------------------------------------------------------------- central
    fn central(&mut self, ui: &mut egui::Ui) {
        if self.docs.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.3);
                ui.heading("eCalc");
                ui.label("Editor y calculadora de circuitos eléctricos");
                ui.add_space(12.0);
                if ui.button("Nuevo circuito").clicked() {
                    self.new_doc();
                }
                if ui.button("Abrir…").clicked() {
                    self.open_file();
                }
            });
            return;
        }
        let names: Vec<String> = self
            .docs
            .iter()
            .map(|d| if d.modified { format!("{}*", d.name) } else { d.name.clone() })
            .collect();
        let mut switch = None;
        let mut close = None;
        ui.horizontal(|ui| {
            for (i, n) in names.iter().enumerate() {
                if ui.selectable_label(i == self.cur, n).clicked() {
                    switch = Some(i);
                }
                if ui.small_button("x").clicked() {
                    close = Some(i);
                }
                ui.add_space(6.0);
            }
        });
        if let Some(i) = switch {
            self.cur = i;
        }
        if let Some(i) = close {
            self.request_close(i);
            if self.docs.is_empty() {
                return;
            }
        }
        ui.separator();
        self.canvas(ui);
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let cur = self.cur;
        let doc = &mut self.docs[cur];
        let tool = &mut self.tool;
        let edit = &mut self.edit;

        let size = ui.available_size();
        let (resp, painter) = ui.allocate_painter(size, Sense::click_and_drag());
        let rect = resp.rect;
        let origin = rect.min;
        let to_scr = |x: f32, y: f32| pos2(origin.x + x, origin.y + y);
        let to_loc = |p: Pos2| pos2(p.x - origin.x, p.y - origin.y);
        let snap = |v: f32| (v / GRID).round() * GRID;
        let shift = ui.input(|i| i.modifiers.shift);
        let hover_loc = resp.hover_pos().map(to_loc);
        let press_loc = ui.input(|i| i.pointer.press_origin()).map(to_loc);
        let ptr_loc = resp.interact_pointer_pos().map(to_loc).or(hover_loc);

        // ---- fondo y rejilla
        painter.rect_filled(rect, 0.0, Color32::from_rgb(252, 252, 248));
        let gcol = Color32::from_gray(200);
        let mut gx = 0.0;
        while gx < rect.width() {
            let mut gy = 0.0;
            while gy < rect.height() {
                painter.rect_filled(Rect::from_center_size(to_scr(gx, gy), vec2(2.0, 2.0)), 0.0, gcol);
                gy += GRID;
            }
            gx += GRID;
        }

        // ---- interacción
        match *tool {
            Tool::Select => {
                if resp.drag_started() {
                    if let Some(p) = press_loc {
                        if let Some(id) = doc.proj.hit_comp(p.x, p.y) {
                            if !doc.sel.contains(&id) {
                                if !shift {
                                    doc.sel.clear();
                                }
                                doc.sel.insert(id);
                            }
                            doc.sel_wire = None;
                            doc.dragging = true;
                            doc.drag_accum = Vec2::ZERO;
                        } else {
                            doc.box_start = Some(p);
                            if !shift {
                                doc.sel.clear();
                            }
                            doc.sel_wire = None;
                        }
                    }
                }
                if resp.dragged() && doc.dragging {
                    doc.drag_accum += resp.drag_delta();
                    let sx = (doc.drag_accum.x / GRID).trunc();
                    let sy = (doc.drag_accum.y / GRID).trunc();
                    if sx != 0.0 || sy != 0.0 {
                        doc.drag_accum.x -= sx * GRID;
                        doc.drag_accum.y -= sy * GRID;
                        for c in doc.proj.comps.iter_mut() {
                            if doc.sel.contains(&c.id) {
                                c.x += sx * GRID;
                                c.y += sy * GRID;
                            }
                        }
                        doc.modified = true;
                    }
                }
                if resp.drag_stopped() {
                    if let Some(b) = doc.box_start.take() {
                        if let Some(e) = ptr_loc {
                            let r = Rect::from_two_pos(b, e);
                            for c in &doc.proj.comps {
                                if r.contains(pos2(c.x, c.y)) {
                                    doc.sel.insert(c.id);
                                }
                            }
                        }
                    }
                    doc.dragging = false;
                }
                if resp.clicked() {
                    if let Some(p) = ptr_loc {
                        if let Some(id) = doc.proj.hit_comp(p.x, p.y) {
                            if shift {
                                if !doc.sel.remove(&id) {
                                    doc.sel.insert(id);
                                }
                            } else {
                                doc.sel.clear();
                                doc.sel.insert(id);
                            }
                            doc.sel_wire = None;
                        } else if let Some(wi) = doc.proj.hit_wire(p.x, p.y) {
                            doc.sel.clear();
                            doc.sel_wire = Some(wi);
                        } else {
                            doc.sel.clear();
                            doc.sel_wire = None;
                        }
                    }
                }
                if resp.double_clicked() {
                    if let Some(p) = ptr_loc {
                        if let Some(id) = doc.proj.hit_comp(p.x, p.y) {
                            if let Some(c) = doc.proj.comp(id) {
                                *edit = Some(EditState::new(cur, c));
                            }
                        }
                    }
                }
            }
            Tool::Place(kind) => {
                if resp.clicked() {
                    if let Some(p) = ptr_loc {
                        let id = doc.proj.add(kind, snap(p.x), snap(p.y));
                        doc.sel.clear();
                        doc.sel.insert(id);
                        doc.modified = true;
                    }
                }
                if resp.secondary_clicked() {
                    *tool = Tool::Select;
                }
            }
            Tool::Wire => {
                if resp.clicked() {
                    if let Some(p) = ptr_loc {
                        let ws = doc.wire_start;
                        match doc.proj.hit_term(p.x, p.y, 10.0) {
                            Some(t) => match ws {
                                None => doc.wire_start = Some(t),
                                Some(s) => {
                                    if doc.proj.add_wire(s, t) {
                                        doc.modified = true;
                                    }
                                    doc.wire_start = None;
                                }
                            },
                            None => doc.wire_start = None,
                        }
                    }
                }
                if resp.secondary_clicked() {
                    if doc.wire_start.is_some() {
                        doc.wire_start = None;
                    } else {
                        *tool = Tool::Select;
                    }
                }
            }
        }

        // ---- dibujo: cables
        let wire_col = Color32::from_rgb(20, 100, 50);
        let sel_col = Color32::from_rgb(230, 110, 0);
        for (i, w) in doc.proj.wires.iter().enumerate() {
            if let (Some(a), Some(b)) = (doc.proj.comp(w.a.comp), doc.proj.comp(w.b.comp)) {
                let pts: Vec<Pos2> = wire_points(a.term_pos(w.a.t), b.term_pos(w.b.t))
                    .into_iter()
                    .map(|(x, y)| to_scr(x, y))
                    .collect();
                let col = if doc.sel_wire == Some(i) { sel_col } else { wire_col };
                painter.add(Shape::line(pts, Stroke::new(2.0, col)));
            }
        }

        // ---- dibujo: componentes
        let base = Color32::from_rgb(25, 35, 90);
        let text_col = Color32::from_gray(50);
        for c in &doc.proj.comps {
            let selected = doc.sel.contains(&c.id);
            let col = if selected { sel_col } else { base };
            let ctr = to_scr(c.x, c.y);
            if selected {
                let (hw, hh) = if c.rot % 2 == 0 { (34.0, 20.0) } else { (20.0, 34.0) };
                painter.rect_stroke(
                    Rect::from_center_size(ctr, vec2(hw * 2.0, hh * 2.0)),
                    3.0,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(230, 110, 0, 140)),
                );
            }
            symbols::draw_symbol(&painter, c.kind, ctr, c.rot, 1.0, Stroke::new(2.0, col));
            let (np, vp, al) = if c.rot % 2 == 0 {
                (ctr + vec2(0.0, -26.0), ctr + vec2(0.0, 26.0), Align2::CENTER_CENTER)
            } else {
                (ctr + vec2(24.0, -9.0), ctr + vec2(24.0, 9.0), Align2::LEFT_CENTER)
            };
            painter.text(np, al, &c.name, FontId::proportional(12.0), text_col);
            painter.text(vp, al, comp_label(c), FontId::proportional(12.0), Color32::from_rgb(0, 80, 140));
        }

        // ---- dibujo: terminales
        let mut conn: HashSet<Term> = HashSet::new();
        for w in &doc.proj.wires {
            conn.insert(w.a);
            conn.insert(w.b);
        }
        for c in &doc.proj.comps {
            for t in 0..2u8 {
                let (x, y) = c.term_pos(t);
                let p = to_scr(x, y);
                if conn.contains(&Term { comp: c.id, t }) {
                    painter.circle_filled(p, 3.5, wire_col);
                } else {
                    painter.circle_stroke(p, 4.0, Stroke::new(1.5, Color32::from_rgb(200, 40, 40)));
                }
            }
        }

        // ---- overlays
        match *tool {
            Tool::Place(kind) => {
                if let Some(h) = hover_loc {
                    symbols::draw_symbol(
                        &painter,
                        kind,
                        to_scr(snap(h.x), snap(h.y)),
                        0,
                        1.0,
                        Stroke::new(2.0, Color32::from_rgba_unmultiplied(25, 35, 90, 110)),
                    );
                }
            }
            Tool::Wire => {
                let green = Color32::from_rgb(0, 170, 60);
                if let Some(h) = hover_loc {
                    if let Some(t) = doc.proj.hit_term(h.x, h.y, 10.0) {
                        if let Some(c) = doc.proj.comp(t.comp) {
                            let (x, y) = c.term_pos(t.t);
                            painter.circle_stroke(to_scr(x, y), 8.0, Stroke::new(2.0, green));
                        }
                    }
                }
                if let Some(s) = doc.wire_start {
                    if let Some(c) = doc.proj.comp(s.comp) {
                        let (x, y) = c.term_pos(s.t);
                        painter.circle_stroke(to_scr(x, y), 8.0, Stroke::new(2.0, sel_col));
                        if let Some(h) = hover_loc {
                            let pts: Vec<Pos2> = wire_points((x, y), (h.x, h.y))
                                .into_iter()
                                .map(|(x, y)| to_scr(x, y))
                                .collect();
                            painter.add(Shape::line(pts, Stroke::new(1.5, sel_col)));
                        }
                    }
                }
            }
            Tool::Select => {
                if let (Some(b), Some(e)) = (doc.box_start, ptr_loc) {
                    let r = Rect::from_two_pos(to_scr(b.x, b.y), to_scr(e.x, e.y));
                    painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(60, 120, 220, 30));
                    painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_rgb(60, 120, 220)));
                }
            }
        }
        if resp.hovered() && matches!(*tool, Tool::Place(_) | Tool::Wire) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
    }

    // ---------------------------------------------------------------- ventanas
    fn apply_edit(&mut self, ed: &EditState) -> Result<(), String> {
        let v = units::parse_value(&ed.value)?;
        if ed.kind != Kind::DcSource && v < 0.0 {
            return Err("El valor no puede ser negativo.".into());
        }
        if matches!(ed.kind, Kind::Resistor | Kind::Capacitor | Kind::Inductor) && v <= 0.0 {
            return Err("El valor debe ser mayor que 0.".into());
        }
        let f = if ed.kind == Kind::AcSource {
            let f = units::parse_value(&ed.freq)?;
            if f <= 0.0 {
                return Err("La frecuencia debe ser mayor que 0.".into());
            }
            f
        } else {
            0.0
        };
        let name = ed.name.trim().to_string();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err("El nombre no puede estar vacío ni tener espacios.".into());
        }
        let doc = self.docs.get_mut(ed.doc).ok_or("Documento no encontrado")?;
        if doc.proj.comps.iter().any(|c| c.id != ed.id && c.name == name) {
            return Err("Ya existe un componente con ese nombre.".into());
        }
        let c = doc.proj.comp_mut(ed.id).ok_or("Componente no encontrado")?;
        c.value = v;
        c.name = name;
        if ed.kind == Kind::AcSource {
            c.freq = f;
        }
        doc.modified = true;
        Ok(())
    }

    fn windows(&mut self, ctx: &egui::Context) {
        // ---- edición de valor
        let mut ed_opt = self.edit.take();
        let mut close_edit = false;
        if let Some(ed) = ed_opt.as_mut() {
            let mut ok = false;
            let mut cancel = false;
            egui::Window::new(format!("Propiedades - {}", ed.kind.label()))
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    egui::Grid::new("edit_grid").num_columns(2).show(ui, |ui| {
                        ui.label("Nombre:");
                        ui.add(egui::TextEdit::singleline(&mut ed.name).desired_width(140.0));
                        ui.end_row();
                        ui.label(value_label(ed.kind));
                        let r = ui.add(egui::TextEdit::singleline(&mut ed.value).desired_width(140.0));
                        if ed.first {
                            r.request_focus();
                            ed.first = false;
                        }
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            ok = true;
                        }
                        ui.end_row();
                        if ed.kind == Kind::AcSource {
                            ui.label("Frecuencia (Hz):");
                            ui.add(egui::TextEdit::singleline(&mut ed.freq).desired_width(140.0));
                            ui.end_row();
                        }
                    });
                    ui.weak("Sufijos: k = x1000, m = x1.000.000, u, n, p. Ej.: 4.7k");
                    if let Some(e) = &ed.error {
                        ui.colored_label(Color32::from_rgb(200, 30, 30), e);
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Aceptar").clicked() {
                            ok = true;
                        }
                        if ui.button("Cancelar").clicked() {
                            cancel = true;
                        }
                    });
                });
            if cancel {
                close_edit = true;
            } else if ok {
                match self.apply_edit(ed) {
                    Ok(()) => close_edit = true,
                    Err(e) => ed.error = Some(e),
                }
            }
        }
        self.edit = if close_edit { None } else { ed_opt };

        // ---- resultados
        let mut open = self.report.is_some();
        let mut export: Option<u8> = None;
        if let Some(r) = &self.report {
            let tab = &mut self.report_tab;
            egui::Window::new(format!("Resultados - {}", r.name))
                .open(&mut open)
                .default_size([660.0, 520.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(tab, 0, "Resultados");
                        ui.selectable_value(tab, 1, "Archivo de nodos");
                        ui.selectable_value(tab, 2, "JSON");
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Guardar nodos (.net)").clicked() {
                            export = Some(0);
                        }
                        if ui.button("Guardar resultados (.txt)").clicked() {
                            export = Some(1);
                        }
                        if ui.button("Guardar JSON").clicked() {
                            export = Some(2);
                        }
                    });
                    ui.separator();
                    let text = match *tab {
                        0 => &r.report,
                        1 => &r.netlist,
                        _ => &r.json,
                    };
                    egui::ScrollArea::both().show(ui, |ui| {
                        ui.label(egui::RichText::new(text.as_str()).monospace());
                    });
                });
        }
        if !open {
            self.report = None;
        }
        if let Some(w) = export {
            self.export(w);
        }

        // ---- AWG
        let mut open = self.show_awg;
        let awg = &mut self.awg;
        egui::Window::new("AWG - calibres de cobre").open(&mut open).default_size([620.0, 520.0]).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Longitud (un sentido):");
                ui.add(egui::DragValue::new(&mut awg.length).speed(0.5).suffix(" m").range(0.0..=100000.0));
                ui.label("Corriente:");
                ui.add(egui::DragValue::new(&mut awg.current).speed(0.1).suffix(" A").range(0.0..=100000.0));
                ui.label("Tensión:");
                ui.add(egui::DragValue::new(&mut awg.voltage).speed(0.5).suffix(" V").range(0.0..=100000.0));
                ui.label("Densidad:");
                ui.add(egui::DragValue::new(&mut awg.density).speed(0.1).suffix(" A/mm²").range(0.1..=100.0));
            });
            ui.weak("Cobre a 20 °C (ρ = 1.724e-8 Ω·m). I máx = densidad x área (estimación). Caída calculada ida y vuelta.");
            ui.separator();
            let mut recommended: Option<i32> = None;
            for n in (-3..=40).rev() {
                let r = tools::awg_row(n);
                if awg.current <= awg.density * r.area_mm2 {
                    recommended = Some(n);
                    break;
                }
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("awg_grid").striped(true).num_columns(7).show(ui, |ui| {
                    for h in ["AWG", "Ø mm", "Área mm²", "Ω/km", "I máx A", "Caída V", ""] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for n in -3..=40 {
                        let r = tools::awg_row(n);
                        let imax = awg.density * r.area_mm2;
                        let drop = 2.0 * awg.length * r.ohm_per_km / 1000.0 * awg.current;
                        ui.label(&r.label);
                        ui.label(units::trim_num(r.d_mm, 3));
                        ui.label(units::trim_num(r.area_mm2, 4));
                        ui.label(units::trim_num(r.ohm_per_km, 3));
                        ui.label(units::trim_num(imax, 2));
                        if awg.voltage > 0.0 {
                            ui.label(format!("{} ({}%)", units::trim_num(drop, 3), units::trim_num(100.0 * drop / awg.voltage, 2)));
                        } else {
                            ui.label(units::trim_num(drop, 3));
                        }
                        if recommended == Some(n) {
                            ui.colored_label(Color32::from_rgb(0, 130, 50), "mínimo por corriente");
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
            });
        });
        self.show_awg = open;

        // ---- calculadora
        let mut open = self.show_calc;
        let calc = &mut self.calc;
        egui::Window::new("Calculadora").open(&mut open).default_size([420.0, 360.0]).show(ctx, |ui| {
            ui.weak("+ - * / ^ ( )   sqrt sin cos tan ln log exp abs par(a,b,..) pi e ans   sufijos k M G u n p");
            let r = ui.add(
                egui::TextEdit::singleline(&mut calc.input)
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace),
            );
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.horizontal(|ui| {
                for t in ["par(", "sqrt(", "pi", "ans", "^", "(", ")"] {
                    if ui.small_button(t).clicked() {
                        calc.input.push_str(t);
                    }
                }
            });
            let mut go = enter;
            ui.horizontal(|ui| {
                if ui.button("=").clicked() {
                    go = true;
                }
                if ui.button("Borrar historial").clicked() {
                    calc.history.clear();
                }
            });
            if go && !calc.input.trim().is_empty() {
                match calc::eval(&calc.input, calc.ans) {
                    Ok(v) => {
                        let mut s = format!("{} = {}", calc.input.trim(), v);
                        if v.abs() >= 1000.0 || (v != 0.0 && v.abs() < 0.01) {
                            s.push_str(&format!("   ({})", units::fmt_eng(v, "")));
                        }
                        calc.history.push(s);
                        calc.ans = v;
                        calc.input.clear();
                    }
                    Err(e) => calc.history.push(format!("{} -> Error: {}", calc.input.trim(), e)),
                }
                r.request_focus();
            }
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                for h in calc.history.iter().rev() {
                    ui.label(egui::RichText::new(h.as_str()).monospace());
                }
            });
        });
        self.show_calc = open;

        // ---- manual y acerca de
        let mut open = self.show_manual;
        egui::Window::new("Manual de usuario").open(&mut open).default_size([620.0, 520.0]).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.label(MANUAL);
            });
        });
        self.show_manual = open;

        let mut open = self.show_about;
        egui::Window::new("Acerca de eCalc").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.heading("eCalc 0.1");
            ui.label("Editor y analizador de circuitos eléctricos.");
            ui.label("Rust + egui · Windows, Linux y web.");
            ui.label("Análisis nodal modificado (DC y AC en régimen permanente).");
        });
        self.show_about = open;

        // ---- confirmar cierre
        if let Some(idx) = self.confirm_close {
            match self.docs.get(idx).map(|d| d.name.clone()) {
                None => self.confirm_close = None,
                Some(name) => {
                    let mut choice = 0;
                    egui::Window::new("Cambios sin guardar")
                        .collapsible(false)
                        .resizable(false)
                        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            ui.label(format!("«{name}» tiene cambios sin guardar."));
                            ui.horizontal(|ui| {
                                if ui.button("Guardar").clicked() {
                                    choice = 1;
                                }
                                if ui.button("Descartar").clicked() {
                                    choice = 2;
                                }
                                if ui.button("Cancelar").clicked() {
                                    choice = 3;
                                }
                            });
                        });
                    match choice {
                        1 => {
                            self.cur = idx;
                            self.save(false);
                            if !self.docs[idx].modified {
                                self.close_now(idx);
                            }
                            self.confirm_close = None;
                        }
                        2 => {
                            self.close_now(idx);
                            self.confirm_close = None;
                        }
                        3 => self.confirm_close = None,
                        _ => {}
                    }
                }
            }
        }

        // ---- abrir (web): pegar contenido
        if self.web_open.is_some() {
            let mut text = self.web_open.take().unwrap_or_default();
            let mut action = 0;
            egui::Window::new("Abrir proyecto")
                .collapsible(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("Pega aquí el contenido de un archivo .ecalc:");
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        ui.add(egui::TextEdit::multiline(&mut text).desired_width(460.0).desired_rows(12));
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Abrir").clicked() {
                            action = 1;
                        }
                        if ui.button("Cancelar").clicked() {
                            action = 2;
                        }
                    });
                });
            match action {
                1 => self.open_from_text(None, &text),
                2 => {}
                _ => self.web_open = Some(text),
            }
        }
    }
}

fn icon_button(ui: &mut egui::Ui, selected: bool, kind: Kind) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(76.0, 48.0), Sense::click());
    let v = ui.style().interact_selectable(&resp, selected);
    ui.painter().rect(rect, 4.0, v.weak_bg_fill, v.bg_stroke);
    symbols::draw_symbol(
        ui.painter(),
        kind,
        pos2(rect.center().x, rect.min.y + 18.0),
        0,
        0.7,
        Stroke::new(1.6, v.fg_stroke.color),
    );
    ui.painter().text(
        pos2(rect.center().x, rect.max.y - 9.0),
        Align2::CENTER_CENTER,
        kind.label(),
        FontId::proportional(10.5),
        v.fg_stroke.color,
    );
    resp.on_hover_text(kind.label())
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.shortcuts(ctx);
        self.menu_bar(ctx);
        self.status_bar(ctx);
        if !self.docs.is_empty() {
            self.tool_panel(ctx);
        }
        egui::CentralPanel::default().show(ctx, |ui| self.central(ui));
        self.windows(ctx);
    }
}
