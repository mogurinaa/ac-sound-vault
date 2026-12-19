//! Small status pill with an optional painted icon.

use eframe::egui::{self, Color32, Sense, Stroke};

use crate::theme;
use crate::widgets::icons;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PillIcon {
    Check,
    Cross,
    Dot,
}

pub struct Pill<'a> {
    text: &'a str,
    color: Color32,
    icon: Option<PillIcon>,
}

impl<'a> Pill<'a> {
    pub fn new(text: &'a str, color: Color32) -> Self {
        Self {
            text,
            color,
            icon: None,
        }
    }

    pub fn icon(mut self, icon: PillIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn show(self, ui: &mut egui::Ui) -> egui::Response {
        let inner = egui::Frame::new()
            .fill(theme::with_alpha(self.color, 0.16))
            .stroke(Stroke::new(1.0, theme::with_alpha(self.color, 0.6)))
            .corner_radius(theme::RADIUS_PILL)
            .inner_margin(egui::Margin::symmetric(12, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(icon) = self.icon {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
                        let painter = ui.painter();
                        match icon {
                            PillIcon::Check => icons::check(painter, rect.center(), 12.0, self.color, 2.0),
                            PillIcon::Cross => icons::cross(painter, rect.center(), 12.0, self.color, 2.0),
                            PillIcon::Dot => {
                                painter.circle_filled(rect.center(), 4.0, self.color);
                            }
                        }
                    }
                    ui.label(egui::RichText::new(self.text).color(self.color).strong());
                });
            });
        inner.response
    }
}
