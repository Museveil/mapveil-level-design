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
            iid: None,
        },
        RecentProject {
            path: dir.join("gone.mvproj").display().to_string(),
            name: "Gone".into(),
            opened_at: 0,
            iid: None,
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
        iid: None,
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
    app.preferences.system.check_updates_on_startup = false;

    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0));
    let run = |app: &mut ShellApp, events: Vec<egui::Event>| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ui| app.ui_standalone_launcher(ui),
        );
        out.textures_delta.clear();
        (out.platform_output.commands, out.shapes)
    };

    // Warm up layout so glyph positions are settled.
    let _ = run(&mut app, Vec::new());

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

    fn find_text(shape: &egui::Shape, needle: &str, out: &mut Option<egui::Pos2>) {
        if out.is_some() {
            return;
        }
        match shape {
            egui::Shape::Text(t) if t.galley.text() == needle => {
                *out = Some(t.visual_bounding_rect().max);
            }
            egui::Shape::Vec(v) => {
                for child in v {
                    find_text(child, needle, out);
                }
            }
            _ => {}
        }
    }

    let (_, shapes) = run(&mut app, Vec::new());

    let mut wordmark_right = None;
    let mut github_pos = None;
    let mut discord_pos = None;
    for shape in &shapes {
        find_text(&shape.shape, "Mapveil Level Design", &mut wordmark_right);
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

    let wordmark_right = wordmark_right.expect("wordmark must be rendered in launcher header");
    let github_pos = github_pos.expect("GitHub icon must be rendered in the launcher header");
    let discord_pos = discord_pos.expect("Discord icon must be rendered in the launcher header");
    assert!(
        github_pos.x > wordmark_right.x && discord_pos.x > github_pos.x,
        "GitHub and Discord must appear right beside the wordmark in the header"
    );
    assert!(
        github_pos.y < mv_canvas::theme::TOP_BAR_H && discord_pos.y < mv_canvas::theme::TOP_BAR_H,
        "GitHub and Discord must sit inside the launcher title bar"
    );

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

#[test]
fn menu_bar_renders_social_icons_after_search() {
    let ctx = egui::Context::default();
    mv_canvas::theme::install_fonts(&ctx);
    mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);

    let mut app = ShellApp::default();
    app.project_path = Some(PathBuf::from("/tmp/fake/project.mvproj"));

    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1366.0, 768.0),
            )),
            ..Default::default()
        },
        |ui| mv_shell::features::editor::menu::render_menu_bar(&mut app, ui),
    );
    out.textures_delta.clear();

    fn find_glyph(shape: &egui::Shape, glyph: &str, out: &mut Option<f32>) {
        if out.is_some() {
            return;
        }
        match shape {
            egui::Shape::Text(t) if t.galley.text() == glyph => {
                *out = Some(t.visual_bounding_rect().center().x);
            }
            egui::Shape::Vec(v) => {
                for child in v {
                    find_glyph(child, glyph, out);
                }
            }
            _ => {}
        }
    }

    let mut search_x = None;
    let mut github_x = None;
    let mut discord_x = None;
    for s in &out.shapes {
        find_glyph(
            &s.shape,
            mv_canvas::icons::Icon::Search.glyph(),
            &mut search_x,
        );
        find_glyph(
            &s.shape,
            mv_canvas::icons::Icon::GitHub.glyph(),
            &mut github_x,
        );
        find_glyph(
            &s.shape,
            mv_canvas::icons::Icon::Discord.glyph(),
            &mut discord_x,
        );
    }

    let search_x = search_x.expect("Search icon must be rendered");
    let github_x = github_x.expect("GitHub icon must be rendered in menu bar");
    let discord_x = discord_x.expect("Discord icon must be rendered in menu bar");
    assert!(
        github_x > search_x && discord_x > github_x,
        "Expected Search ({search_x}) < GitHub ({github_x}) < Discord ({discord_x})"
    );
}

#[test]
fn remove_recent_project_keeps_file_on_disk() {
    let dir = std::env::temp_dir().join(format!("mv-remove-recent-{}", std::process::id()));
    let _ = mv_io::remove_dir_all_if_exists(&dir);
    mv_io::ensure_dir(&dir).expect("temp dir");
    let path = dir.join("project.mvproj");

    let mut app = ShellApp::default();
    app.create_project_at("KeepOnDisk", &path).expect("create");
    let path_str = path.display().to_string();
    assert!(app.remove_recent_project(&path_str));
    assert!(app.preferences.general.recent_projects.is_empty());
    assert!(
        path.is_file(),
        "removing from launcher must not delete disk files"
    );
    let _ = mv_io::remove_dir_all_if_exists(&dir);
}

#[test]
fn rename_recent_project_updates_mvproj_and_deduplicates_same_location() {
    let root = std::env::temp_dir().join(format!("mv-rename-recent-{}", std::process::id()));
    let _ = mv_io::remove_dir_all_if_exists(&root);
    let path_a = root.join("loc1/Alpha/project.mvproj");
    let path_b = root.join("loc1/Beta/project.mvproj");
    let path_c = root.join("loc2/Gamma/project.mvproj");

    let mut app = ShellApp::default();
    app.create_project_at("Alpha", &path_a).expect("create a");
    app.create_project_at("Beta", &path_b).expect("create b");
    app.create_project_at("Gamma", &path_c).expect("create c");

    // Same name in SAME parent location (loc1) gets " (1)"
    let renamed_b = app
        .rename_recent_project(&path_b.display().to_string(), "Alpha")
        .expect("rename b");
    assert_eq!(renamed_b, "Alpha (1)");
    let loaded_b = mv_io::load_project(&path_b).expect("reload b");
    assert_eq!(loaded_b.name, "Alpha (1)");

    // Same name in DIFFERENT parent location (loc2) stays "Alpha" (no suffix)
    let renamed_c = app
        .rename_recent_project(&path_c.display().to_string(), "Alpha")
        .expect("rename c");
    assert_eq!(renamed_c, "Alpha");
    let loaded_c = mv_io::load_project(&path_c).expect("reload c");
    assert_eq!(loaded_c.name, "Alpha");

    let _ = mv_io::remove_dir_all_if_exists(&root);
}

#[test]
fn create_project_from_form_appends_suffix_when_same_name_and_path() {
    let root = std::env::temp_dir().join(format!("mv-create-dedup-{}", std::process::id()));
    let _ = mv_io::remove_dir_all_if_exists(&root);
    mv_io::ensure_dir(&root).expect("temp dir");

    let mut app = ShellApp::default();
    app.launcher.create_form.location = root.display().to_string();
    app.launcher.create_form.create_subfolder = true;
    app.launcher.create_form.name = "Hero".to_string();

    let first = app.create_project_from_form().expect("first create");
    assert_eq!(first, root.join("Hero/project.mvproj"));

    let second = app.create_project_from_form().expect("second create");
    assert_eq!(second, root.join("Hero (1)/project.mvproj"));
    let loaded_second = mv_io::load_project(&second).expect("load second");
    assert_eq!(loaded_second.name, "Hero (1)");

    let _ = mv_io::remove_dir_all_if_exists(&root);
}

#[test]
fn update_dialog_blocks_launcher_and_renders_revision_and_patch_notes() {
    fn collect_texts(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => {
                for child in v {
                    collect_texts(child, out);
                }
            }
            _ => {}
        }
    }

    let json = r###"{
        "tag_name": "v9.9.9",
        "name": "Major Test Release",
        "html_url": "https://github.com/Museveil/mapveil-level-design/releases/tag/v9.9.9",
        "body": "## What's New\n- **Bold feature**: Added Rename & Remove in Launcher\n- Fixed macOS release build\n\n**Full Changelog**: https://github.com/Museveil/mapveil-level-design/compare/v0.1.1...v9.9.9",
        "assets": [
            {
                "name": "mapveil-9.9.9-x86_64.deb",
                "browser_download_url": "https://example.com/mapveil.deb",
                "size": 12582912
            }
        ]
    }"###;
    let release = mv_io::updater::parse_latest_release_json(json).expect("valid release JSON");
    let asset = release.assets.first().cloned();

    let mut app = ShellApp::default();
    app.launcher.open();
    app.preferences.system.check_updates_on_startup = false;
    app.updater.state = mv_shell::shared::updater::UpdateState::Available {
        release,
        asset,
        format: mv_io::updater::InstallFormat::Deb,
    };
    app.updater.dialog_open = true;

    assert!(
        app.is_modal_dialog_open(),
        "Golden Rule #12: update dialog must register in is_modal_dialog_open()"
    );

    let ctx = egui::Context::default();
    mv_canvas::theme::install_fonts(&ctx);
    mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);

    // Frame 1 sizes the anchored dialog Area; frame 2 renders all text & patch notes.
    let mut warmup = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        },
        |ui| app.ui_standalone_launcher(ui),
    );
    warmup.textures_delta.clear();

    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        },
        |ui| app.ui_standalone_launcher(ui),
    );
    out.textures_delta.clear();

    assert!(
        app.session.modal_open,
        "launcher must propagate modal_open while Update dialog is visible"
    );

    let mut texts = Vec::new();
    for s in &out.shapes {
        collect_texts(&s.shape, &mut texts);
    }
    let joined = texts.join("\n");
    assert!(
        joined.contains("UPDATE AVAILABLE"),
        "missing header: {joined}"
    );
    assert!(
        joined.contains("v9.9.9"),
        "missing latest revision: {joined}"
    );
    assert!(
        joined.contains("Major Test Release"),
        "missing release title: {joined}"
    );
    assert!(
        joined.contains("PATCH NOTES / WHAT'S NEW"),
        "missing patch notes heading: {joined}"
    );
    assert!(
        joined.contains("Added Rename & Remove in Launcher"),
        "missing patch note bullet: {joined}"
    );
    assert!(
        joined.contains("Fixed macOS release build"),
        "missing second patch note bullet: {joined}"
    );
    assert!(
        !joined.contains("**"),
        "inline markdown bold markers must not leak as raw **: {joined}"
    );
    assert!(
        joined.contains("Full Changelog"),
        "missing full changelog label: {joined}"
    );
    assert!(
        joined.contains("Later"),
        "optional update must have Later button"
    );
    assert!(
        joined.contains("Download & Install (.deb)"),
        "update dialog must offer format-specific Download & Install (.deb) button: {joined}"
    );

    // Revision must sit on the same header row as UPDATE AVAILABLE.
    let find_y = |needle: &str| {
        out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text().contains(needle) => Some(t.pos.y),
            _ => None,
        })
    };
    let title_y = find_y("UPDATE AVAILABLE").expect("title y");
    let rev_y = find_y("→  v9.9.9").expect("header revision y");
    assert!(
        (title_y - rev_y).abs() <= 12.0,
        "revision must align inside header bar with UPDATE AVAILABLE (title_y={title_y}, rev_y={rev_y})"
    );
    // Top purple accent stripe in the header bar must span the full dialog width (620px).
    let accent = mv_canvas::theme::Tokens::DARK.accent;
    let accent_bar_w = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::LineSegment { points, stroke }
                if stroke.color == accent && (points[0].y - points[1].y).abs() < 0.5 =>
            {
                Some((points[1].x - points[0].x).abs())
            }
            _ => None,
        })
        .fold(0.0_f32, f32::max);
    assert!(
        accent_bar_w >= 600.0,
        "header accent line must span full dialog width, got {accent_bar_w}"
    );

    // Dismissing with Escape closes the optional dialog and unblocks the UI.
    let mut out_esc = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ui| app.ui_standalone_launcher(ui),
    );
    out_esc.textures_delta.clear();
    assert!(
        !app.updater.dialog_open,
        "Escape must dismiss optional update dialog"
    );
    assert!(
        !app.is_modal_dialog_open(),
        "modal flag must clear after closing"
    );
}

#[test]
fn update_dialog_renders_empty_patch_notes_fallback() {
    fn collect_texts(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => {
                for child in v {
                    collect_texts(child, out);
                }
            }
            _ => {}
        }
    }

    let json = r#"{ "tag_name": "v2.0.0", "body": "", "assets": [] }"#;
    let release = mv_io::updater::parse_latest_release_json(json).expect("valid release JSON");

    let mut app = ShellApp::default();
    app.updater.state = mv_shell::shared::updater::UpdateState::Available {
        release,
        asset: None,
        format: mv_io::updater::InstallFormat::Unknown,
    };
    app.updater.dialog_open = true;

    let ctx = egui::Context::default();
    mv_canvas::theme::install_fonts(&ctx);
    mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);

    // Frame 1 sizes the anchored dialog Area; frame 2 renders the fallback patch notes text.
    let mut warmup = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        },
        |ui| mv_shell::features::editor::update_dialog::render_update_dialog(&mut app, ui.ctx()),
    );
    warmup.textures_delta.clear();

    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        },
        |ui| mv_shell::features::editor::update_dialog::render_update_dialog(&mut app, ui.ctx()),
    );
    out.textures_delta.clear();

    let mut texts = Vec::new();
    for s in &out.shapes {
        collect_texts(&s.shape, &mut texts);
    }
    let joined = texts.join("\n");
    assert!(
        joined.contains("No patch notes provided for this release."),
        "empty body must show fallback message: {joined}"
    );
    assert!(
        joined.contains("Open Release Page"),
        "missing matching asset must offer Open Release Page fallback"
    );
}

#[test]
fn update_dialog_ready_to_install_deb_shows_install_button() {
    fn collect_texts(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => {
                for child in v {
                    collect_texts(child, out);
                }
            }
            _ => {}
        }
    }

    let json = r#"{ "tag_name": "v0.1.2", "body": "- Fixed updater", "assets": [] }"#;
    let release = mv_io::updater::parse_latest_release_json(json).expect("valid release JSON");

    let mut app = ShellApp::default();
    app.updater.state = mv_shell::shared::updater::UpdateState::ReadyToInstall {
        release,
        file_path: std::path::PathBuf::from("/tmp/mapveil-0.1.2-x86_64.deb"),
        format: mv_io::updater::InstallFormat::Deb,
    };
    app.updater.status_line = "Downloaded v0.1.2 (.deb). Ready to install.".to_string();
    app.updater.dialog_open = true;

    let ctx = egui::Context::default();
    mv_canvas::theme::install_fonts(&ctx);
    mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);

    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        )),
        ..Default::default()
    };
    let mut warmup = ctx.run_ui(input.clone(), |ui| {
        mv_shell::features::editor::update_dialog::render_update_dialog(&mut app, ui.ctx())
    });
    warmup.textures_delta.clear();
    let mut out = ctx.run_ui(input, |ui| {
        mv_shell::features::editor::update_dialog::render_update_dialog(&mut app, ui.ctx())
    });
    out.textures_delta.clear();

    let mut texts = Vec::new();
    for s in &out.shapes {
        collect_texts(&s.shape, &mut texts);
    }
    let joined = texts.join("\n");
    assert!(
        joined.contains("Install Update (.deb)"),
        "ReadyToInstall(.deb) must show Install Update (.deb): {joined}"
    );
    assert!(
        joined.contains("Debian package (.deb)"),
        "must show detected install format: {joined}"
    );
}

#[test]
fn launcher_settings_has_single_header_back_button_and_no_header_app_icon() {
    fn collect_texts(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => {
                for child in v {
                    collect_texts(child, out);
                }
            }
            _ => {}
        }
    }

    fn count_header_textured_shapes(shapes: &[egui::epaint::ClippedShape]) -> usize {
        fn walk(shape: &egui::Shape, count: &mut usize) {
            match shape {
                egui::Shape::Mesh(m)
                    if m.texture_id != egui::TextureId::default()
                        && m.vertices
                            .iter()
                            .any(|v| v.pos.y < mv_canvas::theme::TOP_BAR_H) =>
                {
                    *count += 1;
                }
                egui::Shape::Rect(r)
                    if r.fill_texture_id() != egui::TextureId::default()
                        && r.rect.min.y < mv_canvas::theme::TOP_BAR_H =>
                {
                    *count += 1;
                }
                egui::Shape::Vec(v) => {
                    for child in v {
                        walk(child, count);
                    }
                }
                _ => {}
            }
        }
        let mut count = 0;
        for s in shapes {
            walk(&s.shape, &mut count);
        }
        count
    }

    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));

    // 1. Launcher Home renders the app icon texture in the title bar.
    let home_ctx = egui::Context::default();
    mv_canvas::theme::install_fonts(&home_ctx);
    mv_canvas::theme::apply(&home_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let mut home_app = ShellApp::default();
    home_app.launcher.open();
    home_app.preferences.system.check_updates_on_startup = false;
    let mut home_out = home_ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| home_app.ui_standalone_launcher(ui),
    );
    home_out.textures_delta.clear();
    assert!(
        count_header_textured_shapes(&home_out.shapes) > 0,
        "Launcher header must display the app icon"
    );

    // 2. Settings opened from Launcher shows a single header Back to Launcher button and NO app icon.
    let set_ctx = egui::Context::default();
    mv_canvas::theme::install_fonts(&set_ctx);
    mv_canvas::theme::apply(&set_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let mut set_app = ShellApp::default();
    set_app.launcher.close();
    set_app.launcher.opened_settings_from_launcher = true;
    set_app.active_mode = AppMode::Settings;
    set_app.preferences.system.check_updates_on_startup = false;
    let mut set_out = set_ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| set_app.ui_standalone_launcher(ui),
    );
    set_out.textures_delta.clear();

    let mut texts = Vec::new();
    for s in &set_out.shapes {
        collect_texts(&s.shape, &mut texts);
    }
    let back_count = texts
        .iter()
        .filter(|t| t.contains("Back to Launcher"))
        .count();
    assert_eq!(
        back_count, 1,
        "Expected exactly 1 'Back to Launcher' button (header only), found {back_count}: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains(mv_canvas::icons::Icon::ChevronLeft.glyph())),
        "Header Back to Launcher button must include Icon::ChevronLeft"
    );
    assert_eq!(
        count_header_textured_shapes(&set_out.shapes),
        0,
        "Settings header opened from Launcher must omit the app icon"
    );
}
