mod fonts;
mod theme;
use egui::{Align, Frame, Layout, RichText, ScrollArea, Slider, Ui, vec2};
use theme::{ACCENT_TEXT, AMBER, TEXT_MUTED, section, separator};
use wirebond_core::{Error, Geometry, Metal, Model, Reading};
use wirebond_render::{Camera, Trace};

pub const APP_ICON: &[u8] = include_bytes!("../../../assets/icon.png");
const LANGUAGE: &str = "wirebondlab.language";

#[derive(Clone, Copy, PartialEq)]
struct Lang(bool);
impl Lang {
    fn pick(self, zh: &'static str, en: &'static str) -> &'static str {
        if self.0 { zh } else { en }
    }
    fn sync_document(self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            doc.set_title(self.pick(
                "WireBondLab 键合线分析",
                "WireBondLab - 3D Bond Wire Parasitic Calculator",
            ));
            if let Some(root) = doc.document_element() {
                let _ = root.set_attribute("lang", self.pick("zh-CN", "en"));
            }
            if let Some(canvas) = doc.get_element_by_id("wirebond_canvas") {
                let _ = canvas.set_attribute(
                    "aria-label",
                    self.pick("WireBondLab 键合线分析工作区", "WireBondLab workspace"),
                );
            }
            if let Some(help) = doc.get_element_by_id("canvas_instructions") {
                help.set_text_content(Some(self.pick(
                    "用 Tab 和 Shift+Tab 切换控件，按 Enter 或空格激活，左右方向键调整滑块。",
                    "Use Tab and Shift+Tab to move between controls, Enter or Space to activate them, and the arrow keys to adjust sliders."
                )));
            }
        }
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
    copy_format: &'static str,
    copied_until: f64,
    logo: Option<egui::TextureHandle>,
    before_reset: Option<(Geometry, Camera, Trace, f64)>,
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
fn field_name(ui: &mut Ui, name: &str) -> egui::Id {
    ui.allocate_ui_with_layout(vec2(95., 30.), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(95.);
        ui.label(name).id
    })
    .inner
}
fn param(ui: &mut Ui, name: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, unit: &str) {
    ui.horizontal(|ui| {
        let label = field_name(ui, name);
        ui.spacing_mut().slider_width = (ui.available_width() - 94.).max(46.);
        ui.add(
            Slider::new(v, range)
                .suffix(unit)
                .step_by(if unit.is_empty() { 0.1 } else { 1. })
                .max_decimals(if unit.is_empty() { 1 } else { 0 }),
        )
        .labelled_by(label);
    });
}
fn fix_dimension(ui: &mut Ui, l: Lang, name: &str, value: &mut f64, bound: f64) {
    let minimum = bound.floor() + 1.;
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(
            theme::CORAL,
            if l.0 {
                format!("{name}为 {value} µm，须大于 {bound} µm。")
            } else {
                format!("{name} is {value} µm. It must exceed {bound} µm.")
            },
        );
        let action = l.pick("设为", "Set to");
        if ui.button(format!("{action} {minimum} µm")).clicked() {
            *value = minimum;
            ui.ctx().request_repaint();
        }
    });
}

fn choice(ui: &mut Ui, selected: bool, label: &str) -> egui::Response {
    let text = if selected {
        RichText::new(label).color(egui::Color32::WHITE).strong()
    } else {
        RichText::new(label)
    };
    let button = egui::Button::new(text)
        .selected(selected)
        .min_size(vec2(32., 32.));
    ui.add(if selected {
        button.fill(ACCENT_TEXT)
    } else {
        button
    })
}

fn frequency(ghz: f64) -> String {
    let (number, unit) = if ghz < 1. {
        (ghz * 1000., "MHz")
    } else {
        (ghz, "GHz")
    };
    let digits = format!("{number:.5}");
    format!(
        "{} {unit}",
        digits.trim_end_matches('0').trim_end_matches('.')
    )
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
        let lang = match ctx.storage.and_then(|s| s.get_string(LANGUAGE)).as_deref() {
            Some("zh") => Lang(true),
            Some("en") => Lang(false),
            _ => Lang::system(),
        };
        #[cfg(not(target_arch = "wasm32"))]
        let lang = if std::env::var_os("WIREBOND_LANG").is_some() {
            Lang::system()
        } else {
            lang
        };
        lang.sync_document();
        let logo = image::load_from_memory(APP_ICON).ok().map(|icon| {
            let rgba = icon.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            ctx.egui_ctx.load_texture(
                "wirebond",
                egui::ColorImage::from_rgba_unmultiplied(size, &rgba),
                egui::TextureOptions::LINEAR,
            )
        });
        Self {
            logo,
            ghz: 1.,
            lang: Some(lang),
            ..Self::default()
        }
    }
    fn settings(&mut self, ui: &mut Ui, l: Lang) {
        section(ui, 12, |ui| {
            ui.set_width(ui.available_width());
            let g = &mut self.geometry;
            ui.horizontal_wrapped(|ui| {
                title(ui, l.pick("键合线", "Bond wires"));
                hint(ui, l.pick("点数值可直接输入", "Click a value to type"));
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding.x = 10.;
                for (m, s) in [
                    (Metal::Gold, l.pick("金 Au", "Gold")),
                    (Metal::Copper, l.pick("铜 Cu", "Copper")),
                    (Metal::Aluminium, l.pick("铝 Al", "Aluminium")),
                ] {
                    if choice(ui, g.metal == m, s).clicked() {
                        g.metal = m;
                    }
                }
            });
            separator(ui);
            ui.horizontal(|ui| {
                let label = field_name(ui, l.pick("并联根数", "Wires"));
                ui.spacing_mut().slider_width = (ui.available_width() - 94.).max(46.);
                ui.add(Slider::new(&mut g.count, 1..=6)).labelled_by(label);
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
            if g.count > 1 && g.pitch <= g.diameter {
                ui.colored_label(
                    theme::CORAL,
                    l.pick(
                        "中心距必须大于线径。",
                        "Pitch must exceed the wire diameter.",
                    ),
                );
            }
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
            if g.clearance <= g.diameter / 2. {
                ui.colored_label(
                    theme::CORAL,
                    l.pick(
                        "低端离地必须大于线半径。",
                        "Lead height must exceed the wire radius.",
                    ),
                );
            }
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
            let freq_label = ui
                .label(
                    RichText::new(l.pick("工作频率", "Frequency"))
                        .size(17.)
                        .strong(),
                )
                .id;
            ui.spacing_mut().slider_width = (ui.available_width() - 108.).max(60.);
            ui.add(
                Slider::new(&mut self.ghz, 0.001..=100.)
                    .logarithmic(true)
                    .suffix(" GHz")
                    .max_decimals(5),
            )
            .labelled_by(freq_label);
            ui.horizontal_wrapped(|ui| {
                let compact = ui.available_width() < 290.;
                ui.spacing_mut().button_padding.x = if compact { 3. } else { 5. };
                ui.spacing_mut().item_spacing.x = 4.;
                if compact {
                    hint(ui, "GHz");
                }
                for f in [0.01, 0.1, 1., 5., 10.] {
                    let caption = if compact {
                        format!("{f}")
                    } else {
                        frequency(f)
                    };
                    if choice(ui, (self.ghz - f).abs() < 1e-10, &caption).clicked() {
                        self.ghz = f;
                    }
                }
            });
            separator(ui);
            egui::CollapsingHeader::new(l.pick("模型假设","Model assumptions")).id_salt("assumptions").show(ui, |ui|{
                hint(ui,l.pick("理想无限回流地，均匀介质，室温圆线。芯片端为球焊点，引脚端为楔形焊点。未计入焊点、焊盘、引脚、邻近效应、地损耗、介质损耗与辐射。","Infinite perfect return plane. Uniform dielectric. Round wires at room temperature. The die ball bond, lead stitch bond, pads and leads are visual guides. Proximity, ground loss, dielectric loss and radiation are omitted."));
                hint(ui,l.pick("可选馈线按同线径理想导体计入磁耦合，不加电阻和电容。","Optional vertical paths use the wire radius for magnetic coupling. They add no loss or capacitance."));
                hint(ui,l.pick("分段细线积分与镜像法，圆线内部阻抗，均匀线电荷电容，50 Ω 双端口 π 型网络。","Segment integrals and images, round-wire internal impedance, uniform line charge and a 50 Ω two-port π network."));
            });
        });
    }
    fn reset_or_restore(&mut self) {
        if let Some((geometry, camera, trace, ghz)) = self.before_reset.take() {
            self.geometry = geometry;
            self.camera = camera;
            self.trace = trace;
            self.ghz = ghz;
        } else if !self.at_defaults() {
            self.before_reset = Some((self.geometry, self.camera, self.trace, self.ghz));
            self.geometry = Geometry::default();
            self.camera = Camera::default();
            self.trace = Trace::default();
            self.ghz = 1.;
        }
        self.copied_until = 0.;
    }

    fn at_defaults(&self) -> bool {
        self.geometry == Geometry::default()
            && self.camera == Camera::default()
            && self.trace == Trace::default()
            && self.ghz == 1.
    }

    fn header(&mut self, ui: &mut Ui, l: Lang, frame: &mut eframe::Frame) {
        ui.horizontal(|ui| {
            if let Some(icon) = &self.logo {
                ui.image((icon.id(), vec2(32., 32.)));
            }
            let brand_size = if ui.available_width() < 285. {
                16.
            } else {
                20.
            };
            ui.label(RichText::new("WireBondLab").size(brand_size).strong());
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
                    let next = Lang(!l.0);
                    self.lang = Some(next);
                    next.sync_document();
                    if let Some(store) = frame.storage_mut() {
                        store.set_string(LANGUAGE, next.pick("zh", "en").to_owned());
                        store.flush();
                    }
                    ui.ctx().request_repaint();
                }
                let undo = self.before_reset.is_some();
                let label = if undo {
                    l.pick("撤销重置", "Undo reset")
                } else {
                    l.pick("重置", "Reset")
                };
                if ui.button(label).clicked() {
                    self.reset_or_restore();
                }
            });
        });
    }

    fn refresh(&mut self) -> Result<(), Error> {
        if self
            .cache
            .as_ref()
            .is_some_and(|(m, _)| m.geometry() == self.geometry)
        {
            return Ok(());
        }
        let m = Model::new(self.geometry)?;
        let points = (0..=160)
            .map(|i| m.at(10f64.powf(i as f64 / 32. - 3.)))
            .collect::<Result<Vec<_>, _>>()?;
        self.cache = Some((m, points));
        Ok(())
    }

    fn workspace(&mut self, ui: &mut Ui, l: Lang, narrow: bool, height: f32) {
        if let Err(error) = self.refresh() {
            section(ui, 12, |ui| {
                title(ui, l.pick("暂时无法计算", "No result"));
                if error == Error::Overlap {
                    let g = &mut self.geometry;
                    let d = g.diameter;
                    if g.count > 1 && g.pitch <= d {
                        fix_dimension(ui, l, l.pick("中心距", "Pitch"), &mut g.pitch, d);
                    }
                    if g.clearance <= d / 2. {
                        fix_dimension(
                            ui,
                            l,
                            l.pick("低端离地", "Lead height"),
                            &mut g.clearance,
                            d / 2.,
                        );
                    }
                } else {
                    ui.colored_label(
                        theme::CORAL,
                        l.pick(
                            "无法求解当前模型，请检查尺寸或重置。",
                            "The model could not be solved. Check dimensions or reset.",
                        ),
                    );
                }
            });
            return;
        }
        let Some((m, points)) = &self.cache else {
            return;
        };
        let g = self.geometry;
        let Ok(r) = m.at(self.ghz) else {
            ui.colored_label(
                theme::CORAL,
                l.pick(
                    "当前频点无法求解，请调整频率。",
                    "Cannot solve at this frequency. Choose another frequency.",
                ),
            );
            return;
        };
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
                    let top = Camera {
                        yaw: 0.,
                        elevation: std::f32::consts::FRAC_PI_2,
                    };
                    let side = Camera {
                        yaw: 0.,
                        elevation: 0.,
                    };
                    for (camera, name, selected) in [
                        (top, l.pick("俯视", "Top"), self.camera == top),
                        (side, l.pick("侧视", "Side"), self.camera == side),
                        (
                            Camera::default(),
                            "3D",
                            self.camera != side && self.camera != top,
                        ),
                    ] {
                        if choice(ui, selected, name).clicked() {
                            self.camera = camera;
                        }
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
                    format!(
                        "{}  {:.3} nH",
                        if g.vertical_ports {
                            l.pick("单线回路", "Single loop L")
                        } else {
                            l.pick("单线自感", "Self L")
                        },
                        r.single_l
                    ),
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
                if r.ghz > limit {
                    ui.colored_label(
                        AMBER,
                        format!(
                            "{} · {}",
                            frequency(r.ghz),
                            l.pick("外推值", "Extrapolated")
                        ),
                    );
                } else {
                    hint(ui, frequency(r.ghz));
                }
                if pair {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "{}  {:.1}%",
                                l.pick("电感比单线降低", "L reduction vs one wire"),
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
                    if choice(ui, self.trace == t, s).clicked() {
                        self.trace = t;
                    }
                }
                ui.colored_label(
                    ACCENT_TEXT,
                    format!("{:.4} {}", self.trace.value(&r), self.trace.unit()),
                );
            });
            if let Some(selected) = wirebond_render::sweep(
                ui,
                points,
                self.trace,
                limit,
                &r,
                if narrow {
                    164.
                } else {
                    (height * 0.23 - 54.).clamp(125., 350.)
                },
            ) {
                self.ghz = selected;
                ui.ctx().request_repaint();
            }
            ui.horizontal_wrapped(|ui| {
                hint(
                    ui,
                    if compact {
                        l.pick("点图选频 · Hz", "Tap plot · Hz")
                    } else {
                        l.pick("点图选频", "Click plot to tune")
                    },
                );
                if limit < 100. {
                    let note = if r.ghz > limit {
                        l.pick(
                            "外推值，请用全波求解器复核。建议上限",
                            "Extrapolated. Check with a full-wave solver. Limit",
                        )
                    } else {
                        l.pick("虚线为外推，建议上限", "Dashed beyond")
                    };
                    let message = format!("{note} {limit:.2}\u{a0}GHz");
                    ui.colored_label(AMBER, message);
                }
                if matches!(self.trace, Trace::S11 | Trace::S21) {
                    datum(ui, "Z0 = 50 Ω");
                }
            });
        });
        section(ui, 6, |ui| {
            ui.set_width(ui.available_width());
            egui::CollapsingHeader::new(l.pick("矩阵与导出", "Matrices & export")).id_salt("exports").show(ui, |ui| {
                hint(ui, format!(
                    "{} {:.3} µm    S11 {:.3} dB    S21 {:.4} dB",
                    l.pick("趋肤深度", "Skin depth"), r.skin,
                    Reading::db(r.s11), Reading::db(r.s21)
                ));
                if r.ghz > limit {
                    ui.colored_label(AMBER, l.pick("CSV 和 SPICE 将使用外推值。", "CSV and SPICE will use extrapolated values."));
                }
                hint(ui, l.pick(
                    "CSV 电阻用 Ω。矩阵和 SPICE 取当前频率。S2P 仅含建议范围内的扫频点。L 含内部电感，线间电容取 Maxwell 矩阵非对角元的相反数。",
                    "CSV uses Ω for R. Matrix and SPICE use the current frequency. S2P omits extrapolation. L includes internal inductance. Pair C is the negative off-diagonal of the Maxwell matrix."
                ));
                ui.horizontal_wrapped(|ui| {
                    for (index, name) in [
                        l.pick("复制矩阵 CSV", "Copy matrix CSV"),
                        l.pick("复制 SPICE", "Copy SPICE"),
                        l.pick("复制 S2P", "Copy S2P")
                    ].iter().enumerate() {
                        if ui.button(*name).clicked() {
                            self.copy_format = ["CSV", "SPICE", "S2P"][index];
                            ui.ctx().copy_text(match index {
                                0 => m.csv(&r),
                                1 => m.spice(&r),
                                _ => m.touchstone(points),
                            });
                            self.copied_until = ui.input(|i| i.time) + 2.;
                        }
                    }
                    if self.copied_until > ui.input(|i| i.time) {
                        hint(ui, format!("{} · {}", self.copy_format, l.pick("已请求复制", "Copy requested")));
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
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let lang = self.lang.unwrap_or_else(Lang::system);
        egui::Panel::top("toolbar")
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(theme::SURFACE)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| self.header(ui, lang, frame));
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
                // egui chooses the drag target from the previous frame.
                // Register scrolling before the first touch reaches the plot.
                let mut results = ScrollArea::vertical().id_salt("results");
                if narrow {
                    results = results.scroll_source(egui::scroll_area::ScrollSource::ALL);
                }
                results.show(ui, |ui| {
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
        if self.before_reset.is_some() && !self.at_defaults() {
            self.before_reset = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> WireBondLabApp {
        WireBondLabApp {
            ghz: 1.,
            ..Default::default()
        }
    }

    #[test]
    fn reset_is_reversible_without_changing_language() {
        let mut app = app();
        app.geometry.metal = Metal::Copper;
        app.geometry.vertical_ports = true;
        app.ghz = 0.01;
        app.trace = Trace::S21;
        app.camera.yaw = -0.42;
        let original = app.geometry;
        app.reset_or_restore();
        assert!(app.at_defaults());
        app.lang = Some(Lang(true));
        app.reset_or_restore();
        assert_eq!(app.geometry, original);
        assert_eq!(app.ghz, 0.01);
        assert_eq!(app.camera.yaw, -0.42);
        assert!(app.lang == Some(Lang(true)));
        assert!(app.trace == Trace::S21);
        assert!(app.before_reset.is_none());
    }

    #[test]
    fn invalid_geometry_reports_overlap_and_recovers() {
        let mut app = app();
        assert!(app.refresh().is_ok());
        app.geometry.pitch = app.geometry.diameter;
        assert_eq!(app.refresh(), Err(Error::Overlap));
        app.geometry.count = 1;
        assert!(app.refresh().is_ok());
        app.geometry.clearance = app.geometry.diameter / 2.;
        assert_eq!(app.refresh(), Err(Error::Overlap));
        app.geometry.clearance = 13.;
        assert!(app.refresh().is_ok());
    }

    #[test]
    fn labels_keep_frequency_units_and_significant_digits() {
        assert_eq!(frequency(0.001), "1 MHz");
        assert_eq!(frequency(0.12345), "123.45 MHz");
        assert_eq!(frequency(1.), "1 GHz");
        assert_eq!(frequency(10.001), "10.001 GHz");
        assert_eq!(frequency(100.), "100 GHz");
    }

    #[test]
    fn bundled_icon_is_a_square_png() {
        let icon = image::load_from_memory(APP_ICON).expect("valid icon");
        assert_eq!((icon.width(), icon.height()), (128, 128));
    }
}
