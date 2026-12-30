use crate::db::MoveRecord;
use crate::engine::{Score, SearchInfo};
use crate::game::Color;
use crate::session::EvalPoint;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{CompositeTemplate, TemplateChild, glib};
use gtk4 as gtk;

use super::eval_graph::EvalGraph;

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/io/github/chihiro/Metageitonion/ui/analysis_panel.ui")]
    pub struct AnalysisPanel {
        #[template_child]
        pub turn_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub eval_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub depth_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub nps_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub pv_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub eval_graph: TemplateChild<EvalGraph>,
        #[template_child]
        pub engine_log: TemplateChild<gtk::TextView>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AnalysisPanel {
        const NAME: &'static str = "AnalysisPanel";
        type Type = super::AnalysisPanel;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            Self::bind_template(klass);
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AnalysisPanel {}
    impl WidgetImpl for AnalysisPanel {}
    impl BoxImpl for AnalysisPanel {}
}

glib::wrapper! {
    pub struct AnalysisPanel(ObjectSubclass<imp::AnalysisPanel>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl Default for AnalysisPanel {
    fn default() -> Self {
        glib::Object::new()
    }
}

impl AnalysisPanel {
    pub fn eval_graph(&self) -> &EvalGraph {
        &self.imp().eval_graph
    }

    pub fn set_turn_text(&self, text: &str) {
        self.imp().turn_label.set_label(text);
    }

    pub fn set_summary(&self, eval: &str, depth: &str, nps: &str, pv: &str) {
        let imp = self.imp();
        imp.eval_label.set_label(eval);
        imp.depth_label.set_label(depth);
        imp.nps_label.set_label(nps);
        imp.pv_label.set_label(pv);
    }

    pub fn show_search_info(
        &self,
        info: Option<&SearchInfo>,
        side_to_move: Color,
        pv_text: Option<&str>,
    ) {
        let Some(info) = info else {
            self.set_summary("Eval: —", "Depth: —", "NPS: —", "PV: —");
            return;
        };
        let eval = match info.score.map(|s| s.normalize_for_black(side_to_move)) {
            Some(Score::Cp(v)) => format!("Eval: {}", format_cp(v)),
            Some(Score::Mate(v)) if v > 0 => format!("Eval: mate in {v}"),
            Some(Score::Mate(v)) => format!("Eval: mated in {}", -v),
            None => "Eval: —".to_string(),
        };
        let depth = info
            .depth
            .map(|d| format!("Depth: {d}"))
            .unwrap_or_else(|| "Depth: —".to_string());
        let nps = info
            .nps
            .map(|n| format!("NPS: {}", format_grouped(n)))
            .unwrap_or_else(|| "NPS: —".to_string());
        let pv = match pv_text {
            Some(text) if !text.is_empty() => format!("PV: {text}"),
            _ => "PV: —".to_string(),
        };
        self.set_summary(&eval, &depth, &nps, &pv);
    }

    pub fn show_move_record(&self, record: Option<&MoveRecord>, pv_text: Option<&str>) {
        let Some(record) = record else {
            self.set_summary("Eval: —", "Depth: —", "NPS: —", "PV: —");
            return;
        };
        let eval = if let Some(cp) = record.eval_cp {
            format!("Eval: {}", format_cp(cp))
        } else if let Some(mate) = record.eval_mate {
            if mate > 0 {
                format!("Eval: mate in {mate}")
            } else {
                format!("Eval: mated in {}", -mate)
            }
        } else {
            "Eval: —".to_string()
        };
        let depth = record
            .depth
            .map(|d| format!("Depth: {d}"))
            .unwrap_or_else(|| "Depth: —".to_string());
        let pv = match pv_text {
            Some(text) if !text.is_empty() => format!("PV: {text}"),
            _ => "PV: —".to_string(),
        };
        self.set_summary(&eval, &depth, "NPS: —", &pv);
    }

    pub fn set_graph_data(&self, points: &[EvalPoint], blunders: &[i64], current_ply: Option<i64>) {
        self.imp()
            .eval_graph
            .set_data(points, blunders, current_ply);
    }

    pub fn append_log(&self, line: &str) {
        let buffer = self.imp().engine_log.buffer();
        if buffer.line_count() > 600 {
            // Trim the oldest 200 lines instead of wiping the whole buffer.
            let mut start = buffer.start_iter();
            let mut end = buffer.start_iter();
            end.forward_lines(200);
            buffer.delete(&mut start, &mut end);
        }
        let mut end = buffer.end_iter();
        buffer.insert(&mut end, &format!("{line}\n"));
        let end = buffer.end_iter();
        buffer.place_cursor(&end);
        let mark = buffer.get_insert();
        self.imp()
            .engine_log
            .scroll_to_mark(&mark, 0.0, true, 0.0, 0.0);
    }

    pub fn clear_log(&self) {
        self.imp().engine_log.buffer().set_text("");
    }
}

fn format_grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn format_cp(value: i32) -> String {
    let magnitude = format_grouped(value.unsigned_abs() as u64);
    if value >= 0 {
        format!("+{magnitude}")
    } else {
        format!("-{magnitude}")
    }
}
