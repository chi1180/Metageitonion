use gtk4 as gtk;
use std::cell::RefCell;
use std::sync::OnceLock;

use crate::session::{EvalPoint, EvalValue};
use gtk::graphene;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{Snapshot, gdk, glib, gsk};
use libadwaita as adw;

use super::piece_draw::color_from_hex;

#[derive(Default)]
pub(crate) struct GraphState {
    points: Vec<EvalPoint>,
    blunders: Vec<i64>,
    current_ply: Option<i64>,
}

glib::wrapper! {
    pub struct EvalGraph(ObjectSubclass<imp::EvalGraph>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for EvalGraph {
    fn default() -> Self {
        glib::Object::new()
    }
}

impl EvalGraph {
    pub fn set_data(&self, points: &[EvalPoint], blunders: &[i64], current_ply: Option<i64>) {
        let mut state = self.imp().state.borrow_mut();
        state.points = points.to_vec();
        state.blunders = blunders.to_vec();
        state.current_ply = current_ply;
        drop(state);
        self.queue_draw();
    }

    pub fn connect_ply_activated<F: Fn(&Self, i64) + 'static>(
        &self,
        f: F,
    ) -> glib::SignalHandlerId {
        self.connect_local("ply-activated", false, move |values| {
            let obj = values[0].get::<EvalGraph>().unwrap_or_default();
            let ply = values[1].get::<i64>().unwrap_or(0);
            f(&obj, ply);
            None
        })
    }

    fn plot_bounds(&self) -> (f32, f32, f32, f32) {
        let w = self.width() as f32;
        let h = self.height() as f32;
        let pad = 14.0;
        (pad, pad, (w - pad * 2.0).max(1.0), (h - pad * 2.0).max(1.0))
    }

    fn value_to_y(value: f32, top: f32, height: f32) -> f32 {
        top + height * (0.5 - value.clamp(-1.0, 1.0) * 0.45)
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct EvalGraph {
        pub(crate) state: RefCell<GraphState>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for EvalGraph {
        const NAME: &'static str = "EvalGraph";
        type Type = super::EvalGraph;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for EvalGraph {
        fn signals() -> &'static [glib::subclass::Signal] {
            static SIGNALS: OnceLock<Vec<glib::subclass::Signal>> = OnceLock::new();
            SIGNALS
                .get_or_init(|| {
                    vec![
                        glib::subclass::Signal::builder("ply-activated")
                            .param_types([i64::static_type()])
                            .build(),
                    ]
                })
                .as_slice()
        }

        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.set_hexpand(true);
            let click = gtk::GestureClick::new();
            click.set_button(gdk::BUTTON_PRIMARY);
            click.connect_pressed(glib::clone!(
                #[weak(rename_to = widget)]
                obj,
                move |_gesture, _n, x, _y| {
                    let state = widget.imp().state.borrow();
                    let Some(last) = state.points.last() else {
                        return;
                    };
                    let (left, _top, width, _height) = widget.plot_bounds();
                    let max_ply = last.ply.max(1);
                    let ratio = ((x as f32 - left) / width).clamp(0.0, 1.0);
                    let target = (ratio * max_ply as f32).round() as i64;
                    let nearest = state
                        .points
                        .iter()
                        .min_by_key(|p| (p.ply - target).abs())
                        .map(|p| p.ply)
                        .unwrap_or(1);
                    drop(state);
                    widget.emit_by_name::<()>("ply-activated", &[&nearest]);
                }
            ));
            obj.add_controller(click);
            obj.set_cursor_from_name(Some("pointer"));

            let motion = gtk::EventControllerMotion::new();
            let weak = obj.downgrade();
            motion.connect_motion(move |_ctrl, x, _y| {
                let Some(widget) = weak.upgrade() else {
                    return;
                };
                let state = widget.imp().state.borrow();
                if state.points.is_empty() {
                    widget.set_tooltip_text(None);
                    return;
                }
                let (left, _top, width, _height) = widget.plot_bounds();
                let max_ply = state.points.last().map(|p| p.ply).unwrap_or(1).max(1);
                let ratio = ((x as f32 - left) / width).clamp(0.0, 1.0);
                let target = (ratio * max_ply as f32).round() as i64;
                if let Some(point) = state.points.iter().min_by_key(|p| (p.ply - target).abs()) {
                    let eval = match point.value {
                        EvalValue::Cp(v) => format!("{:+}", v),
                        EvalValue::Mate(v) if v > 0 => format!("mate in {v}"),
                        EvalValue::Mate(v) => format!("mated in {}", -v),
                    };
                    widget.set_tooltip_text(Some(&format!("Ply {} · {eval}", point.ply)));
                }
            });
            obj.add_controller(motion);

            let style_manager = adw::StyleManager::default();
            let weak = obj.downgrade();
            style_manager.connect_dark_notify(move |_| {
                if let Some(widget) = weak.upgrade() {
                    widget.queue_draw();
                }
            });
        }
    }

    impl WidgetImpl for EvalGraph {
        fn measure(&self, _orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            (200, 320, -1, -1)
        }

        fn snapshot(&self, snapshot: &Snapshot) {
            let obj = self.obj();
            let state = self.state.borrow();
            let (left, top, width, height) = obj.plot_bounds();
            let dark = adw::StyleManager::default().is_dark();
            let bg = color_from_hex(if dark { "#1d1d1d" } else { "#f6f5f4" });
            let grid_color = color_from_hex(if dark { "#5e5e5e" } else { "#b0aea8" });
            let line_color = color_from_hex(if dark { "#78aeff" } else { "#1c71d8" });
            let blunder_color = color_from_hex(if dark { "#ff7b72" } else { "#e01b24" });
            let mate_color = color_from_hex(if dark { "#ffa348" } else { "#c64600" });
            let current_color = color_from_hex(if dark { "#57e389" } else { "#26a269" });
            snapshot.append_color(
                &bg,
                &graphene::Rect::new(0.0, 0.0, obj.width() as f32, obj.height() as f32),
            );

            let mid_y = top + height * 0.5;
            let builder = gsk::PathBuilder::new();
            builder.move_to(left, mid_y);
            builder.line_to(left + width, mid_y);
            let grid = builder.to_path();
            snapshot.append_stroke(&grid, &gsk::Stroke::new(1.0), &grid_color);

            if state.points.is_empty() {
                return;
            }
            let max_ply = state.points.last().map(|p| p.ply).unwrap_or(1).max(1);
            let x_of = |ply: i64| left + width * (ply as f32 / max_ply as f32);
            let line = gsk::PathBuilder::new();
            for (i, point) in state.points.iter().enumerate() {
                let y = super::EvalGraph::value_to_y(point.value.normalized(), top, height);
                let x = x_of(point.ply);
                if i == 0 {
                    line.move_to(x, y);
                } else {
                    line.line_to(x, y);
                }
            }
            let line_path = line.to_path();
            snapshot.append_stroke(&line_path, &gsk::Stroke::new(2.2), &line_color);

            for point in &state.points {
                if state.blunders.contains(&point.ply) {
                    let x = x_of(point.ply);
                    let y = super::EvalGraph::value_to_y(point.value.normalized(), top, height);
                    let builder = gsk::PathBuilder::new();
                    builder.add_circle(&graphene::Point::new(x, y), 5.0);
                    let path = builder.to_path();
                    snapshot.append_fill(&path, gsk::FillRule::Winding, &blunder_color);
                }
                if matches!(point.value, EvalValue::Mate(_)) {
                    let x = x_of(point.ply);
                    let y = super::EvalGraph::value_to_y(point.value.normalized(), top, height);
                    let builder = gsk::PathBuilder::new();
                    builder.add_circle(&graphene::Point::new(x, y), 3.5);
                    let path = builder.to_path();
                    snapshot.append_fill(&path, gsk::FillRule::Winding, &mate_color);
                }
            }
            if let Some(ply) = state.current_ply {
                let x = x_of(ply);
                let builder = gsk::PathBuilder::new();
                builder.move_to(x, top);
                builder.line_to(x, top + height);
                let marker = builder.to_path();
                snapshot.append_stroke(&marker, &gsk::Stroke::new(1.5), &current_color);
            }
        }
    }
}
