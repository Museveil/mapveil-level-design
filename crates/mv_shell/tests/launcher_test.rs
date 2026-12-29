use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use mv_io::RecentProject;
use mv_shell::features::editor::app_mode::AppMode;
use mv_shell::features::editor::shell_app::ShellApp;
use mv_shell::features::project::launcher::{cover_uv, render_launcher};
use mv_shell::features::project::recent::visible_recent_projects;
use mv_shell::features::project::startup::{resolve_startup_target, StartupTarget};
use mv_shell::shared::file_dialog::{FileDialogHandle, FileDialogOutcome, FileDialogService};

/// Dialog backend that records how often a save dialog was requested.
#[derive(Default)]
struct CountingDialogs {
    save_requests: AtomicUsize,
}

impl FileDialogService for CountingDialogs {
    fn open_project(&self) -> FileDialogHandle {
        FileDialogHandle::ready(FileDialogOutcome::Cancelled)
    }

    fn save_project_as(&self) -> FileDialogHandle {
        self.save_requests.fetch_add(1, Ordering::SeqCst);
        FileDialogHandle::ready(FileDialogOutcome::Cancelled)
    }
}

#[test]
fn startup_prefers_cli_then_last_project_then_launcher() {
    fn scratch_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mv-launcher-{tag}-{}", std::process::id()));
        let _ = mv_io::remove_dir_all_if_exists(&dir);
        mv_io::ensure_dir(&dir).expect("temp dir");
        dir
    }

    let mut prefs = mv_io::AppPreferences::default();
    let cli = PathBuf::from("/tmp/cli.mvproj");
    assert_eq!(
        resolve_startup_target(Some(&cli), &prefs),
        StartupTarget::Project(cli.clone())
    );

    prefs.general.auto_open_last_project = true;
    prefs.general.last_project_path = Some("/definitely/missing.mvproj".into());
    assert_eq!(
        resolve_startup_target(None, &prefs),
        StartupTarget::Launcher
    );

    let dir = scratch_dir("startup");
    let project = dir.join("project.mvproj");
    mv_io::write_bytes(&project, b"{}").expect("write");
    prefs.general.last_project_path = Some(project.display().to_string());
    assert_eq!(
        resolve_startup_target(None, &prefs),
        StartupTarget::Project(project)
    );

    prefs.general.show_launcher_on_startup = false;
    prefs.general.last_project_path = None;
    assert_eq!(resolve_startup_target(None, &prefs), StartupTarget::Editor);
    let _ = mv_io::remove_dir_all_if_exists(&dir);
}

#[test]
fn visible_recent_projects_skips_paths_that_no_longer_exist() {
    let dir = std::env::temp_dir().join(format!("mv-launcher-recent-{}", std::process::id()));
    let _ = mv_io::remove_dir_all_if_exists(&dir);
    mv_io::ensure_dir(&dir).expect("temp dir");
    let present = dir.join("present.mvproj");
    mv_io::write_bytes(&present, b"{}").expect("write");
    let entries = vec![
        RecentProject {
            path: present.display().to_string(),
            name: "Present".into(),
            opened_at: 1,
        },
        RecentProject {
            path: dir.join("gone.mvproj").display().to_string(),
            name: "Gone".into(),
            opened_at: 0,
        },
    ];
    let visible = visible_recent_projects(&entries);
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].name, "Present");
    let _ = mv_io::remove_dir_all_if_exists(&dir);
}

#[test]
fn launcher_renders_headless_without_panicking() {
    let ctx = egui::Context::default();
    mv_canvas::theme::install_fonts(&ctx);
    mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);
    let mut app = ShellApp::default();
    app.launcher.open();
    let mut output = ctx.run_ui(Default::default(), |ui| render_launcher(&mut app, ui));
    output.textures_delta.clear();
    assert!(app.launcher.visible);
    assert!(
        !output.shapes.is_empty(),
        "the launcher must paint its chrome"
    );
}

#[test]
fn banner_cover_uv_crops_instead_of_stretching() {
    let uv = cover_uv(
        egui::vec2(2000.0, 686.0),
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 200.0)),
    );
    assert!(
        (uv.width() - 1.0).abs() < 1e-4,
        "a wide target shows the full width"
    );
    assert!(
        (uv.height() - 500.0 / 686.0).abs() < 1e-4,
        "the crop trims top and bottom"
    );
    assert!(
        (uv.min.y - (1.0 - uv.height()) / 2.0).abs() < 1e-4,
        "the crop stays centred"
    );
}

#[test]
fn opening_a_recent_project_closes_the_launcher_and_enters_the_editor() {
    let dir = std::env::temp_dir().join(format!("mv-open-recent-{}", std::process::id()));
    let _ = mv_io::remove_dir_all_if_exists(&dir);
    mv_io::ensure_dir(&dir).expect("temp dir");
    let sample_path = dir.join("project.mvproj");

    let mut project = mv_core::project::Project::new("SyntheticSample");
    let mut world = mv_core::world::World::new(mv_core::id::WorldId(1), "World_1");
    world.levels.push(mv_core::level::Level::new(
        mv_core::id::LevelId(1),
        "Level_1",
        glam::UVec2::new(256, 256),
    ));
    project.worlds.push(world);
    mv_io::save_project(&project, &sample_path).expect("save synthetic project");

    let mut app = ShellApp::default();
    app.launcher.open();

    app.open_recent_project(&sample_path).expect("sample opens");

    assert!(!app.launcher.visible);
    assert_eq!(app.active_mode, AppMode::Editor);
    assert_eq!(app.project_path.as_deref(), Some(sample_path.as_path()));
    assert!(
        app.session.active_level.is_some(),
        "the first level must be focused"
    );

    let _ = mv_io::remove_dir_all_if_exists(&dir);
}

#[test]
fn creating_a_project_saves_it_and_records_it_as_recent() {
    let dir = std::env::temp_dir().join(format!("mv-new-project-{}", std::process::id()));
    let _ = mv_io::remove_dir_all_if_exists(&dir);
    mv_io::ensure_dir(&dir).expect("temp dir");
    let path = dir.join("project.mvproj");

    let mut app = ShellApp::default();
    app.create_project_at("My Game", &path)
        .expect("project saves");

    assert!(path.is_file(), "the project file must exist");
    assert!(dir.join("worlds").is_dir() || app.project.worlds.is_empty());
    assert_eq!(app.project.name, "My Game");
    assert!(
        app.project.iid_seed != 0,
        "launcher-created projects must not share the deterministic test seed"
    );
    assert!(app.project.iid.is_valid());
    assert_eq!(app.project_path.as_deref(), Some(path.as_path()));
    assert!(!app.is_dirty);
    assert!(!app.launcher.visible);
    assert_eq!(
        app.preferences.general.recent_projects[0].path,
        path.display().to_string()
    );

    let _ = mv_io::remove_dir_all_if_exists(&dir);
}

#[test]
fn disabling_the_launcher_persists_and_clearing_recent_empties_the_list() {
    let mut app = ShellApp::default();
    app.preferences.general.show_launcher_on_startup = false;
    app.preferences.general.recent_projects = vec![mv_io::RecentProject {
        path: "/tmp/example.mvproj".to_string(),
        name: "Example".to_string(),
        opened_at: 1,
    }];
    app.save_preferences();
    assert!(!app.preferences.general.show_launcher_on_startup);

    app.clear_recent_projects();
    assert!(app.preferences.general.recent_projects.is_empty());
}

#[test]
fn typing_a_name_and_pressing_enter_starts_the_create_flow() {
    fn render(
        ctx: &egui::Context,
        app: &mut ShellApp,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 800.0),
                )),
                events,
                ..Default::default()
            },
            |ui| render_launcher(app, ui),
        );
        out.textures_delta.clear();
        out
    }

    let ctx = egui::Context::default();
    mv_canvas::theme::install_fonts(&ctx);
    mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);

    let mut app = ShellApp::default();
    app.launcher.open();
    app.launcher.view = mv_shell::features::project::launcher::LauncherView::CreateProject;
    let dialogs = Arc::new(CountingDialogs::default());
    app.set_file_dialog_service(dialogs.clone());

    let first = render(&ctx, &mut app, Vec::new());
    let field_rect = first
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == "PROJECT NAME" => {
                Some(egui::Rect::from_min_size(
                    egui::Pos2::new(text.pos.x + 24.0, text.pos.y + 24.0),
                    egui::vec2(120.0, mv_canvas::theme::FORM_CONTROL_H),
                ))
            }
            _ => None,
        })
        .expect("the launcher name field must render");

    let inside = field_rect.center();
    let click = |pos, pressed| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };

    for pressed in [true, false] {
        render(&ctx, &mut app, click(inside, pressed));
    }
    render(
        &ctx,
        &mut app,
        vec![egui::Event::Text("Demo Project".to_string())],
    );
    assert_eq!(app.launcher.create_form.name, "Demo Project");
    assert_eq!(app.launcher.create_form.folder_name(), "Demo Project");

    render(
        &ctx,
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );

    assert_eq!(
        app.launcher.view,
        mv_shell::features::project::launcher::LauncherView::Home,
        "Escape must return from CreateProject to Home"
    );
}

#[test]
fn launcher_wordmark_uses_the_same_brand_font_as_the_top_bar() {
    fn collect_brand(shape: &egui::Shape, out: &mut Option<egui::FontFamily>) {
        match shape {
            egui::Shape::Text(t) => {
                if t.galley.text() == "Mapveil Level Design" && out.is_none() {
                    if let Some(section) = t.galley.job.sections.first() {
                        *out = Some(section.format.font_id.family.clone());
                    }
                }
            }
            egui::Shape::Vec(v) => {
                for child in v {
                    collect_brand(child, out);
                }
            }
            _ => {}
        }
    }

    let ctx = egui::Context::default();
    mv_canvas::theme::install_fonts(&ctx);
    mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);

    let mut app = ShellApp::default();
    app.launcher.open();

    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1366.0, 768.0),
            )),
            ..Default::default()
        },
        |ui| render_launcher(&mut app, ui),
    );
    out.textures_delta.clear();

    let mut family = None;
    for shape in &out.shapes {
        collect_brand(&shape.shape, &mut family);
    }

    assert_eq!(
        family,
        Some(mv_canvas::theme::brand()),
        "the launcher wordmark must use the Marcellus SC brand face"
    );
}

#[test]
fn launcher_social_icon_buttons_open_github_and_discord_urls() {
    let ctx = egui::Context::default();
    mv_canvas::theme::install_fonts(&ctx);
    mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);

    let mut app = ShellApp::default();
    app.launcher.open();

    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0));
    let run = |app: &mut ShellApp, events: Vec<egui::Event>| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ui| render_launcher(app, ui),
        );
        out.textures_delta.clear();
        (out.platform_output.commands, out.shapes)
    };

    // Warm up layout so glyph positions are settled.
    let _ = run(&mut app, Vec::new());

    // Locate the painted GitHub and Discord glyph centers from the frame shapes.
    fn find_glyph(shape: &egui::Shape, glyph: &str, out: &mut Option<egui::Pos2>) {
        if out.is_some() {
            return;
        }
        match shape {
            egui::Shape::Text(t) if t.galley.text() == glyph => {
                *out = Some(t.visual_bounding_rect().center());
            }
            egui::Shape::Vec(v) => {
                for child in v {
                    find_glyph(child, glyph, out);
                }
            }
            _ => {}
        }
    }

    let (_, shapes) = run(&mut app, Vec::new());

    let mut github_pos = None;
    let mut discord_pos = None;
    for shape in &shapes {
        find_glyph(
            &shape.shape,
            mv_canvas::icons::Icon::GitHub.glyph(),
            &mut github_pos,
        );
        find_glyph(
            &shape.shape,
            mv_canvas::icons::Icon::Discord.glyph(),
            &mut discord_pos,
        );
    }

    let github_pos = github_pos.expect("GitHub icon must be rendered in the launcher header");
    let discord_pos = discord_pos.expect("Discord icon must be rendered in the launcher header");

    let click = |pos: egui::Pos2| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };

    let (gh_cmds, _) = run(&mut app, click(github_pos));
    assert!(
        gh_cmds.iter().any(|c| matches!(
            c,
            egui::OutputCommand::OpenUrl(u) if u.url == mv_shell::shared::branding::GITHUB_URL
        )),
        "clicking GitHub icon must emit OpenUrl for repo, got {gh_cmds:?}"
    );

    let (dc_cmds, _) = run(&mut app, click(discord_pos));
    assert!(
        dc_cmds.iter().any(|c| matches!(
            c,
            egui::OutputCommand::OpenUrl(u) if u.url == mv_shell::shared::branding::DISCORD_URL
        )),
        "clicking Discord icon must emit OpenUrl for invite, got {dc_cmds:?}"
    );
}
