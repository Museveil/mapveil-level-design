//! Rendering helpers for the floating search palette modal.

use egui::{
    vec2, Align, CornerRadius, CursorIcon, FontId, Frame, Id, Layout, Margin, Order, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui,
};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::{self, Tokens};

use super::{DisplayCategory, PaletteItem, PaletteScope, PaletteTarget};
use crate::features::editor::shell_app::ShellApp;

pub(super) fn render_palette_modal(
    app: &mut ShellApp,
    ctx: &egui::Context,
    t: &Tokens,
    screen: Rect,
    group_by_category: bool,
    items: &[PaletteItem],
    display_indices: &[usize],
) -> Option<PaletteTarget> {
    let mut chosen_target: Option<PaletteTarget> = None;
    let palette_w = (screen.width() - 48.0).clamp(320.0, 620.0);
    let palette_pos = Pos2::new(
        screen.center().x - palette_w * 0.5,
        (screen.top() + 72.0).min(screen.bottom() - 240.0),
    );

    egui::Area::new(Id::new("search_palette_modal"))
        .order(Order::Foreground)
        .fixed_pos(palette_pos)
        .show(ctx, |ui| {
            Frame::new()
                .fill(t.panel)
                .stroke(Stroke::new(1.5, t.accent))
                .corner_radius(CornerRadius::ZERO)
                .shadow(theme::shadow(&t))
                .inner_margin(Margin::same(0))
                .show(ui, |ui| {
                    ui.set_width(palette_w);

                    // Top search input bar
                    Frame::new()
                        .fill(t.sunken)
                        .inner_margin(Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(Icon::Search.rich(ui.ctx(), 16.0, t.accent_ink));
                                ui.add_space(4.0);
                                let resp = ui.add(
                                    TextEdit::singleline(&mut app.search_palette.query)
                                        .hint_text(crate::shared::i18n::tr(
                                            crate::features::editor::i18n::keys::SEARCH_PALETTE,
                                        ))
                                        .font(FontId::new(14.0, theme::medium_for(ui.ctx())))
                                        .frame(Frame::NONE)
                                        .desired_width(f32::INFINITY),
                                );
                                if app.search_palette.focus_input {
                                    resp.request_focus();
                                    app.search_palette.focus_input = false;
                                }
                                if resp.changed() {
                                    app.search_palette.selected_index = 0;
                                    app.search_palette.scroll_to_selected = true;
                                }
                            });
                        });

                    ui.painter().hline(
                        ui.max_rect().x_range(),
                        ui.cursor().min.y,
                        Stroke::new(1.0, t.line),
                    );

                    // Scope filter chips
                    Frame::new()
                        .fill(t.panel)
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for s in PaletteScope::ALL {
                                    let active = app.search_palette.scope == s;
                                    let fg = if active { t.invert_fg } else { t.muted };
                                    let btn_resp = ui
                                        .scope(|ui| {
                                            let mut job = egui::text::LayoutJob::default();
                                            job.append(
                                                s.icon().glyph(),
                                                0.0,
                                                egui::TextFormat {
                                                    font_id: FontId::new(
                                                        11.0,
                                                        mv_canvas::icons::family(ui.ctx()),
                                                    ),
                                                    color: fg,
                                                    ..Default::default()
                                                },
                                            );
                                            job.append(
                                                &format!(" {}", s.label()),
                                                0.0,
                                                egui::TextFormat {
                                                    font_id: FontId::new(
                                                        11.0,
                                                        theme::medium_for(ui.ctx()),
                                                    ),
                                                    color: fg,
                                                    ..Default::default()
                                                },
                                            );
                                            ui.add(
                                                egui::Button::new(job)
                                                    .fill(if active { t.accent } else { t.sunken })
                                                    .stroke(if active {
                                                        Stroke::new(1.0, t.accent)
                                                    } else {
                                                        t.hairline()
                                                    })
                                                    .corner_radius(CornerRadius::ZERO),
                                            )
                                        })
                                        .inner;
                                    if btn_resp.clicked() {
                                        app.search_palette.scope = s;
                                        app.search_palette.selected_index = 0;
                                        app.search_palette.focus_input = true;
                                        app.search_palette.scroll_to_selected = true;
                                    }
                                }
                            });
                        });

                    ui.painter()
                        .hline(ui.max_rect().x_range(), ui.cursor().min.y, t.hairline());

                    // Results list
                    let max_list_h = (screen.height() - 280.0).clamp(160.0, 420.0);
                    ScrollArea::vertical()
                        .id_salt("search_palette_results_scroll")
                        .max_height(max_list_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if display_indices.is_empty() {
                                ui.add_space(20.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(RichText::new("No matching results.").color(t.muted));
                                });
                                ui.add_space(20.0);
                                return;
                            }

                            let scroll_to_sel = app.search_palette.scroll_to_selected;
                            let mut last_cat: Option<DisplayCategory> = None;
                            for (vis_idx, &item_idx) in display_indices.iter().enumerate() {
                                let item = &items[item_idx];
                                if group_by_category && last_cat != Some(item.category) {
                                    last_cat = Some(item.category);
                                    render_category_header(ui, &t, item.category);
                                }
                                let selected = vis_idx == app.search_palette.selected_index;
                                if render_result_row(
                                    ui,
                                    &t,
                                    item,
                                    selected,
                                    selected && scroll_to_sel,
                                ) {
                                    chosen_target = Some(item.target.clone());
                                }
                            }
                            if scroll_to_sel {
                                app.search_palette.scroll_to_selected = false;
                            }
                        });

                    ui.painter()
                        .hline(ui.max_rect().x_range(), ui.cursor().min.y, t.hairline());

                    // Footer key hints
                    Frame::new()
                        .fill(t.sunken)
                        .inner_margin(Margin::symmetric(12, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(
                                        "↑↓ Navigate  ·  ↵ Open  ·  Tab Scope  ·  Esc Close",
                                    )
                                    .size(10.5)
                                    .color(t.muted),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new("# level  @ entity  : def  > workspace")
                                            .size(10.5)
                                            .color(t.faint),
                                    );
                                });
                            });
                        });
                });
        });

    chosen_target
}

fn render_category_header(ui: &mut Ui, t: &Tokens, category: DisplayCategory) {
    let w = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, t.bg);
    paint_icon(
        ui.painter(),
        Pos2::new(rect.left() + 14.0, rect.center().y),
        category.icon(),
        12.0,
        t.accent_ink,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 28.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        category.label().to_uppercase(),
        FontId::new(10.0, theme::mono_bold_for(ui.ctx())),
        t.muted,
    );
}

fn render_result_row(
    ui: &mut Ui,
    t: &Tokens,
    item: &PaletteItem,
    selected: bool,
    scroll_to_me: bool,
) -> bool {
    let w = ui.available_width().max(1.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if scroll_to_me {
        resp.scroll_to_me(Some(Align::Center));
    }

    let (fill, stroke) = if selected {
        (t.selection_fill, Stroke::new(1.0, t.selection_stroke))
    } else if resp.hovered() {
        (t.sunken, Stroke::NONE)
    } else {
        (t.panel, Stroke::NONE)
    };
    ui.painter()
        .rect(rect, CornerRadius::ZERO, fill, stroke, StrokeKind::Inside);

    // Always draw the item icon on the left (even when category grouping is off).
    paint_icon(
        ui.painter(),
        Pos2::new(rect.left() + 18.0, rect.center().y),
        item.icon,
        14.0,
        if selected { t.accent_ink } else { t.muted },
    );

    let badge_font = FontId::new(9.5, theme::mono_for(ui.ctx()));
    let badge_galley = ui
        .painter()
        .layout_no_wrap(item.badge.to_string(), badge_font, t.faint);
    let badge_x = rect.right() - badge_galley.size().x - 12.0;
    let text_max_w = (badge_x - (rect.left() + 34.0) - 8.0).max(20.0);

    let mut title_job = egui::text::LayoutJob {
        wrap: egui::text::TextWrapping::truncate_at_width(text_max_w),
        ..Default::default()
    };
    title_job.append(
        &item.title,
        0.0,
        egui::TextFormat {
            font_id: FontId::new(12.5, theme::medium_for(ui.ctx())),
            color: if selected { t.ink_strong } else { t.ink },
            ..Default::default()
        },
    );
    title_job.append(
        &format!("  {}", item.subtitle),
        0.0,
        egui::TextFormat {
            font_id: FontId::new(11.0, theme::mono_for(ui.ctx())),
            color: t.muted,
            ..Default::default()
        },
    );
    let galley = ui.painter().layout_job(title_job);
    let text_pos = Pos2::new(rect.left() + 34.0, rect.center().y - galley.size().y * 0.5);
    ui.painter()
        .with_clip_rect(Rect::from_min_max(
            rect.min,
            Pos2::new((badge_x - 4.0).max(rect.min.x), rect.max.y),
        ))
        .galley(text_pos, galley, t.ink);

    ui.painter().galley(
        Pos2::new(badge_x, rect.center().y - badge_galley.size().y * 0.5),
        badge_galley,
        t.faint,
    );

    resp.clicked()
}
