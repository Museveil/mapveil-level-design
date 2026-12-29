//! File-explorer-style breadcrumb path bar for ProjectPanel.

use egui::{vec2, Align, FontId, Layout, RichText, ScrollArea, Sense, Ui};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::{self, Tokens};
use mv_core::project::Project;
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use super::super::model::{breadcrumb_path, container_for, AssetNode};
use super::ProjectPanel;

impl ProjectPanel {
    pub(super) 
fn render_breadcrumb_bar(&mut self, ui: &mut Ui, t: &Tokens, project: &Project) {
        let current_container = self
            .content_container
            .clone()
            .filter(|n| n.exists(project))
            .unwrap_or_else(|| {
                let selected_node = self.tree_state.selected().last().cloned();
                container_for(project, selected_node.as_ref())
            });
        let path = breadcrumb_path(project, &current_container);
        let can_go_up = current_container.parent_container().is_some();
        let bar_w = ui.available_width().max(1.0);
        let bar_h = 24.0;
        let mut navigate_to: Option<AssetNode> = None;

        let bar_resp = egui::Frame::new()
            .fill(t.sunken)
            .stroke(t.hairline())
            .inner_margin(egui::Margin::symmetric(4, 3))
            .show(ui, |ui| {
                ui.set_width((bar_w - 8.0).max(1.0));
                ui.set_max_width((bar_w - 8.0).max(1.0));
                ui.set_min_height(bar_h);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let up_btn = icon_button(
                        ui,
                        Icon::ChevronUp,
                        bar_h,
                        IconButtonStyle::ghost().square(),
                    )
                    .on_hover_text("Go to parent folder");
                    if can_go_up && up_btn.clicked() {
                        navigate_to = current_container.parent_container();
                    }

                    ScrollArea::horizontal()
                        .id_salt("project_asset_explorer_breadcrumb_scroll")
                        .auto_shrink([false, true])
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                vec2(ui.available_width(), bar_h),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    let last_idx = path.len().saturating_sub(1);
                                    for (idx, node) in path.iter().enumerate() {
                                        if idx > 0 {
                                            let (sep_r, _) = ui.allocate_exact_size(
                                                vec2(10.0, bar_h),
                                                Sense::hover(),
                                            );
                                            paint_icon(
                                                ui.painter(),
                                                sep_r.center(),
                                                Icon::ChevronRight,
                                                10.0,
                                                t.muted,
                                            );
                                        }
                                        let is_last = idx == last_idx;
                                        let label = node.title(project);
                                        let resp = ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(&label)
                                                        .font(FontId::new(
                                                            11.0,
                                                            theme::medium_for(ui.ctx()),
                                                        ))
                                                        .color(if is_last {
                                                            t.ink_strong
                                                        } else {
                                                            t.muted
                                                        }),
                                                )
                                                .frame(false),
                                            )
                                            .on_hover_text(&label);
                                        if resp.clicked() {
                                            navigate_to = Some(node.clone());
                                        }
                                        if resp.secondary_clicked() {
                                            if let Some(pos) = resp.interact_pointer_pos() {
                                                self.context_menu = Some((node.clone(), pos));
                                            }
                                        }
                                    }
                                },
                            );
                        });
                });
            });

        if bar_resp.response.secondary_clicked() && self.context_menu.is_none() {
            if let Some(pos) = bar_resp.response.interact_pointer_pos() {
                self.context_menu = Some((current_container, pos));
            }
        }

        if let Some(target) = navigate_to {
            for ancestor in breadcrumb_path(project, &target) {
                if ancestor.is_dir() {
                    self.tree_state.set_openness(ancestor, true);
                }
            }
            self.tree_state.set_one_selected(target.clone());
            self.content_container = Some(target.clone());
            self.selected_doc = target.doc_kind();
        }
    }
}
