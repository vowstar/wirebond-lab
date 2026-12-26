mod fonts;
mod theme;
use egui::{Align, Color32, Frame, Layout, RichText, ScrollArea, Slider, Ui, vec2};
use theme::{ACCENT_TEXT, AMBER, TEXT_MUTED, section, separator};
use wirebond_core::{Geometry, Metal, Model, Reading};
use wirebond_render::{Camera, Trace};

#[derive(Clone, Copy)]
struct Lang(bool);
impl Lang {
    fn pick(self, zh: &'static str, en: &'static str) -> &'static str {
        if self.0 { zh } else { en }
    }
    fn system() -> Self {
        #[cfg(target_arch = "wasm32")]
        let locale = web_sys::window().and_then(|w| w.navigator().language());
        #[cfg(not(target_arch = "wasm32"))]
        let locale = ["WIREBOND_LANG", "LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(|k| std::env::var(k).ok().filter(|s| !s.is_empty()));
        Self(locale.is_some_and(|s| s.to_lowercase().starts_with("zh")))
    }
}

#[derive(Default)]
pub struct WireBondLabApp {
    geometry: Geometry,
    camera: Camera,
    lang: Option<Lang>,
    trace: Trace,
    ghz: f64,
    cache: Option<(Model, Vec<Reading>)>,
    copied_until: f64,
}

fn title(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).size(17.).strong());
}
fn hint(ui: &mut Ui, s: impl Into<String>) {
    ui.label(RichText::new(s).size(13.).color(TEXT_MUTED));
}
fn datum(ui: &mut Ui, s: impl Into<String>) {
    ui.add(egui::Label::new(RichText::new(s).size(13.).color(TEXT_MUTED)).extend());
}
fn field_name(ui: &mut Ui, name: &str) {
    ui.allocate_ui_with_layout(vec2(95., 30.), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(95.);
        ui.label(name);
    });
}
fn param(ui: &mut Ui, name: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, unit: &str) {
    ui.horizontal(|ui| {
        field_name(ui, name);
        ui.spacing_mut().slider_width = (ui.available_width() - 94.).max(46.);
        ui.add(
            Slider::new(v, range)
                .suffix(unit)
                .step_by(if unit.is_empty() { 0.1 } else { 1. })
                .max_decimals(if unit.is_empty() { 1 } else { 0 }),
        );
    });
}
fn value(ui: &mut Ui, s: &str, v: String, unit: &str, accent: bool) {
    hint(ui, s);
    ui.horizontal(|ui| {
        let size = if ui.available_width() > 163. {
            25.
        } else if v.len() > 7 {
            16.
        } else {
            20.
        };
        ui.spacing_mut().item_spacing.x = 4.;
        ui.label(
            RichText::new(v)
                .size(size)
                .color(if accent { ACCENT_TEXT } else { theme::TEXT }),
        );
        hint(ui, unit);
    });
}
impl WireBondLabApp {
    pub fn new(ctx: &eframe::CreationContext<'_>) -> Self {
        fonts::install(&ctx.egui_ctx);
        theme::install(&ctx.egui_ctx);
        Self {
            ghz: 1.,
            lang: Some(Lang::system()),
            ..Self::default()
        }
    }
    fn settings(&mut self, ui: &mut Ui, l: Lang) {
        section(ui, 12, |ui| {
            ui.set_width(ui.available_width());
            let g = &mut self.geometry;
            title(ui, l.pick("键合线", "Bond wires"));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding.x = 10.;
                for (m, s) in [
                    (Metal::Gold, l.pick("金 Au", "Gold")),
                    (Metal::Copper, l.pick("铜 Cu", "Copper")),
                    (Metal::Aluminium, l.pick("铝 Al", "Aluminium")),
                ] {
                    ui.selectable_value(&mut g.metal, m, s);
                }
            });
            separator(ui);
            ui.horizontal(|ui| {
                field_name(ui, l.pick("并联根数", "Wires"));
                ui.spacing_mut().slider_width = (ui.available_width() - 94.).max(46.);
                ui.add(Slider::new(&mut g.count, 1..=6));
            });
            param(
                ui,
                l.pick("线径", "Diameter"),
                &mut g.diameter,
                10.0..=75.0,
                " µm",
            );
            ui.add_enabled_ui(g.count > 1, |ui| {
                param(
                    ui,
                    l.pick("中心距", "Pitch"),
                    &mut g.pitch,
                    10.0..=1000.0,
                    " µm",
                );
            });
            separator(ui);
            title(ui, l.pick("弧线与回流", "Loop & return"));
            param(
                ui,
                l.pick("水平跨距", "Span"),
                &mut g.span,
                200.0..=5000.0,
                " µm",
            );
            param(ui, l.pick("弧高", "Rise"), &mut g.rise, 0.0..=800.0, " µm");
            param(
                ui,
                l.pick("焊点高差", "Pad step"),
                &mut g.step,
                0.0..=500.0,
                " µm",
            );
            param(
                ui,
                l.pick("低端离地", "Lead height"),
                &mut g.clearance,
                10.0..=1000.0,
                " µm",
            );
            param(
                ui,
                l.pick("相对介电常数", "Dielectric εr"),
                &mut g.er,
                1.0..=12.0,
                "",
            );
            hint(ui,l.pick("弧高从高端线心起算。低端离地为引脚端线心到回流地的距离。","Rise is above the higher wire end. Lead height is from the lower wire centre to ground."));
            ui.checkbox(
                &mut g.vertical_ports,
                l.pick("计入两端垂直馈线的电感", "Include vertical port inductance"),
            );
            separator(ui);
            title(ui, l.pick("工作频率", "Frequency"));
            ui.spacing_mut().slider_width = (ui.available_width() - 108.).max(60.);
            ui.add(
                Slider::new(&mut self.ghz, 0.001..=100.)
                    .logarithmic(true)
                    .suffix(" GHz")
                    .max_decimals(5),
            );
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding.x = 7.;
                for f in [0.01, 0.1, 1., 5., 10.] {
                    if ui
                        .add(egui::Button::new(format!("{f}")).min_size(vec2(38., 28.)))
                        .clicked()
                    {
                        self.ghz = f;
                    }
                }
            });
            separator(ui);
            ui.collapsing(l.pick("模型假设","Model assumptions"),|ui|{
                hint(ui,l.pick("理想无限回流地，均匀介质，室温圆线。芯片端为球焊点，引脚端为楔形焊点。未计入焊点、焊盘、引脚、邻近效应、地损耗、介质损耗与辐射。","Infinite perfect return plane. Uniform dielectric. Round wires at room temperature. The die ball bond, lead stitch bond, pads and leads are visual guides. Proximity, ground loss, dielectric loss and radiation are omitted."));
                hint(ui,l.pick("可选馈线按同线径理想导体计入磁耦合，不加电阻和电容。","Optional vertical paths use the wire radius for magnetic coupling. They add no loss or capacitance."));
                hint(ui,l.pick("分段细线积分与镜像法，圆线内部阻抗，均匀线电荷电容，50 Ω 双端口 π 型网络。","Segment integrals and images, round-wire internal impedance, uniform line charge and a 50 Ω two-port π network."));
            });
        });
    }
    fn header(&mut self, ui: &mut Ui, l: Lang) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(32., 32.), egui::Sense::hover());
            let p = ui.painter();
            p.rect_filled(r, 6., theme::TEXT);
            let a = r.min + vec2(6., 19.);
            let b = a + vec2(20., 0.);
            let gold = Color32::from_rgb(255, 202, 82);
            p.add(egui::epaint::CubicBezierShape::from_points_stroke(
                [a, a - vec2(0., 17.), b - vec2(9., 13.), b],
                false,
                Color32::TRANSPARENT,
                (2., gold),
            ));
            for q in [a, b] {
                p.circle_filled(q, 2.3, gold);
            }
            p.line_segment([a + vec2(-2., 5.), b + vec2(2., 5.)], (1.5, Color32::WHITE));
            ui.label(RichText::new("WireBondLab").size(20.).strong());
            if ui.available_width() > 540. {
                separator(ui);
                hint(
                    ui,
                    l.pick(
                        "芯片键合线寄生参数分析 · 本地计算",
                        "3D Bond Wire Parasitic Calculator · Local computation",
                    ),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().button_padding.x = 8.;
                if ui.button(l.pick("EN", "中文")).clicked() {
                    self.lang = Some(Lang(!l.0));
                    #[cfg(target_arch = "wasm32")]
                    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                        doc.set_title(Lang(!l.0).pick(
                            "WireBondLab 键合线分析",
                            "WireBondLab - 3D Bond Wire Parasitic Calculator",
                        ));
                        if let Some(root) = doc.document_element() {
                            let _ = root.set_attribute("lang", l.pick("en", "zh-CN"));
                        }
                    }
                    ui.ctx().request_repaint();
                }
                if ui.button(l.pick("重置", "Reset")).clicked() {
                    *self = Self {
                        ghz: 1.,
                        lang: self.lang,
                        ..Self::default()
                    };
                }
            });
        });
    }

    fn refresh(&mut self) -> bool {
        if self
            .cache
            .as_ref()
            .is_some_and(|(m, _)| m.geometry() == self.geometry)
        {
            return true;
        }
        let Ok(m) = Model::new(self.geometry) else {
            return false;
        };
        let Ok(points) = (0..=160)
            .map(|i| m.at(10f64.powf(i as f64 / 32. - 3.)))
            .collect::<Result<Vec<_>, _>>()
        else {
            return false;
        };
        self.cache = Some((m, points));
        true
    }

    fn workspace(&mut self, ui: &mut Ui, l: Lang, narrow: bool, height: f32) {
        if !self.refresh() {
            ui.colored_label(
                theme::CORAL,
                l.pick(
                    "无法计算。中心距须大于线径，低端离地须大于半径。",
                    "Cannot solve. Pitch must exceed diameter and lead height must exceed radius.",
                ),
            );
            return;
        }
        let Some((m, points)) = &self.cache else {
            return;
        };
        let g = self.geometry;
        let Ok(r) = m.at(self.ghz) else { return };
        let limit = m.limit_ghz();
        let pair = g.count > 1;
        let width = ui.available_width();
        let compact = width < 640.;
        section(ui, 12, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                title(ui, l.pick("线弧模型", "Geometry"));
                if !compact {
                    hint(
                        ui,
                        l.pick(
                            "拖动旋转 · 理想回流地",
                            "Drag to rotate · Ideal return plane",
                        ),
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().button_padding.x = 8.;
                    if ui.button(l.pick("俯视", "Top")).clicked() {
                        self.camera = Camera {
                            yaw: 0.,
                            elevation: std::f32::consts::FRAC_PI_2,
                        };
                    }
                    if ui.button(l.pick("侧视", "Side")).clicked() {
                        self.camera = Camera {
                            yaw: 0.,
                            elevation: 0.,
                        };
                    }
                    if ui.button("3D").clicked() {
                        self.camera = Camera::default();
                    }
                });
            });
            wirebond_render::scene(
                ui,
                g,
                &mut self.camera,
                if narrow {
                    205.
                } else {
                    (height * 0.39 - 82.).clamp(190., 500.)
                },
            );
            ui.horizontal_wrapped(|ui| {
                datum(
                    ui,
                    format!(
                        "{}  {:.3} mm",
                        l.pick("单根弧长", "Wire length"),
                        m.length / 1000.
                    ),
                );
                separator(ui);
                datum(
                    ui,
                    format!("{}  {:.3} nH", l.pick("单线自感", "Self L"), r.single_l),
                );
                if pair {
                    let mutual = m.external[0][1];
                    if !compact {
                        separator(ui);
                    }
                    datum(
                        ui,
                        format!(
                            "{}  {:.3} nH     k = {:.3}",
                            l.pick("相邻互感", "Adjacent M"),
                            mutual,
                            mutual / r.single_l
                        ),
                    );
                }
            });
        });
        section(ui, 12, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                title(
                    ui,
                    if pair {
                        l.pick("并联等效", "Parallel equivalent")
                    } else {
                        l.pick("单线等效", "Single wire")
                    },
                );
                hint(
                    ui,
                    format!(
                        "{} GHz",
                        format!("{:.5}", r.ghz)
                            .trim_end_matches('0')
                            .trim_end_matches('.')
                    ),
                );
                if pair {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "{}  {:.1}%",
                                l.pick("比单线降低", "L reduction vs one wire"),
                                100. * (1. - r.l / r.single_l)
                            ))
                            .size(13.)
                            .color(ACCENT_TEXT),
                        )
                        .extend(),
                    );
                }
            });
            let data = [
                (
                    if g.vertical_ports {
                        l.pick("回路电感", "Loop L")
                    } else {
                        l.pick("线弧电感", "Wire L")
                    },
                    format!("{:.3}", r.l),
                    "nH",
                ),
                (
                    l.pick("对地电容", "C to ground"),
                    format!("{:.2}", m.c_total),
                    "fF",
                ),
                (
                    l.pick("交流电阻", "AC resistance"),
                    format!("{:.2}", r.r * 1000.),
                    "mΩ",
                ),
                (
                    l.pick("直流电阻", "DC resistance"),
                    format!("{:.2}", m.dc * 1000.),
                    "mΩ",
                ),
            ];
            for chunk in data.chunks(if compact { 2 } else { 4 }) {
                ui.columns(chunk.len(), |cols| {
                    for (col, (s, v, u)) in cols.iter_mut().zip(chunk) {
                        value(col, s, v.clone(), u, *u == "nH");
                    }
                });
            }
            if self.ghz > limit {
                ui.colored_label(
                    AMBER,
                    l.pick(
                        "超出集总近似建议范围，请用全波求解器复核。",
                        "Beyond the lumped range. Check with a full-wave solver.",
                    ),
                );
            }
            if (pair && g.pitch < 3. * g.diameter)
                || g.clearance < g.diameter * 1.5
                || g.span < g.diameter * 10.
            {
                ui.colored_label(AMBER,l.pick("间隙小或导线粗，细线近似误差可能较大，未计算邻近效应。","Tight spacing or thick wire. Thin-wire errors may be large. Proximity effect omitted."));
            }
        });
        section(ui, 12, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                title(ui, l.pick("扫频", "Sweep"));
                ui.spacing_mut().button_padding.x = 8.;
                for (t, s) in [
                    (Trace::Inductance, "L"),
                    (Trace::Resistance, "R"),
                    (Trace::S11, "S11"),
                    (Trace::S21, "S21"),
                ] {
                    ui.selectable_value(&mut self.trace, t, s);
                }
                ui.colored_label(
                    ACCENT_TEXT,
                    format!("{:.4} {}", self.trace.value(&r), self.trace.unit()),
                );
            });
            wirebond_render::sweep(
                ui,
                points,
                self.trace,
                limit,
                &mut self.ghz,
                if narrow {
                    164.
                } else {
                    (height * 0.23 - 54.).clamp(125., 350.)
                },
            );
            ui.horizontal_wrapped(|ui| {
                hint(
                    ui,
                    l.pick("点击曲线区域选频 · Hz", "Click plot to tune · Hz"),
                );
                if limit < 100. {
                    ui.colored_label(
                        AMBER,
                        format!(
                            "{} {:.2} GHz",
                            l.pick("虚线超出建议上限", "Dashed beyond"),
                            limit
                        ),
                    );
                }
                if matches!(self.trace, Trace::S11 | Trace::S21) {
                    hint(ui, "Z0 = 50 Ω");
                }
            });
        });
        section(ui, 6, |ui| {
            ui.set_width(ui.available_width());
            ui.collapsing(l.pick("矩阵与导出", "Matrices & export"), |ui| {
                hint(ui, format!(
                    "{} {:.3} µm    S11 {:.3} dB    S21 {:.4} dB",
                    l.pick("趋肤深度", "Skin depth"), r.skin,
                    Reading::db(r.s11), Reading::db(r.s21)
                ));
                hint(ui, l.pick(
                    "矩阵和 SPICE 取当前频率。S2P 仅含建议范围内的扫频点。L 含内部电感，线间电容取 Maxwell 矩阵非对角元的相反数。",
                    "Matrix and SPICE use the current frequency. S2P omits extrapolation. L includes internal inductance. Pair C is the negative off-diagonal of the Maxwell matrix."
                ));
                ui.horizontal_wrapped(|ui| {
                    for (index, name) in [
                        l.pick("复制矩阵 CSV", "Copy matrix CSV"),
                        l.pick("复制 SPICE", "Copy SPICE"),
                        l.pick("复制 S2P", "Copy S2P")
                    ].iter().enumerate() {
                        if ui.button(*name).clicked() {
                            ui.ctx().copy_text(match index {
                                0 => m.csv(&r),
                                1 => m.spice(&r),
                                _ => m.touchstone(points),
                            });
                            self.copied_until = ui.input(|i| i.time) + 2.;
                        }
                    }
                    if self.copied_until > ui.input(|i| i.time) {
                        hint(ui, l.pick("已请求复制", "Copy requested"));
                        ui.ctx().request_repaint_after(std::time::Duration::from_secs(2));
                    }
                });
                ScrollArea::horizontal().show(ui, |ui| {
                    egui::Grid::new("matrix").striped(true).spacing([17.,5.]).show(ui, |ui| {
                        for s in ["i", "j", "R (mΩ)", "L (nH)", "C (fF)"] {ui.strong(s);}
                        ui.end_row();
                        for (i,row) in m.external.iter().enumerate() {
                            for (j,&mutual) in row.iter().enumerate() {
                                let (res,ind)=if i==j {(r.single_r,r.single_l)} else {(0.,mutual)};
                                ui.monospace((i+1).to_string());
                                ui.monospace((j+1).to_string());
                                ui.monospace(format!("{:.3}", res*1000.));
                                ui.monospace(format!("{ind:.4}"));
                                ui.monospace(format!("{:.3}",m.capacitance[i][j]));
                                ui.end_row();
                            }
                        }
                    });
                });
            });
        });
    }
}
impl eframe::App for WireBondLabApp {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let lang = self.lang.unwrap_or_else(Lang::system);
        egui::Panel::top("toolbar")
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(theme::SURFACE)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| self.header(ui, lang));
        let narrow = ui.available_width() < 880.;
        if !narrow {
            egui::Panel::left("inputs")
                .resizable(false)
                .exact_size(348.)
                .show_separator_line(false)
                .frame(Frame::new().fill(theme::CANVAS).inner_margin(10))
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("inputs")
                        .show(ui, |ui| self.settings(ui, lang));
                });
        }
        egui::CentralPanel::default()
            .frame(Frame::new().fill(theme::CANVAS).inner_margin(10))
            .show(ui, |ui| {
                let height = ui.available_height();
                ScrollArea::vertical().id_salt("results").show(ui, |ui| {
                    if narrow {
                        egui::CollapsingHeader::new(
                            lang.pick("调整几何、材料与频率", "Geometry, material & frequency"),
                        )
                        .id_salt("settings")
                        .show(ui, |ui| self.settings(ui, lang));
                    }
                    self.workspace(ui, lang, narrow, height);
                });
            });
    }
}
