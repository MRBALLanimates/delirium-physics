//! Android start-up: there is no command line and no file drop, so the game is read from the app's own folder.
use bevy::prelude::*;

fn files_dir() -> std::path::PathBuf {
    let app = bevy::android::ANDROID_APP.get().expect("set by bevy_main");
    app.external_data_path().or_else(|| app.internal_data_path()).unwrap_or_default()
}

/// Points HOME and the working folder at the app's files and adds `--game`. False if no game is there.
pub fn prepare(args: &mut Vec<String>) -> bool {
    let dir = files_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::env::set_current_dir(&dir);
    // SAFETY: called first thing in main, before the app starts its threads.
    unsafe { std::env::set_var("HOME", &dir) };
    if args.is_empty() {
        args.push("delirium-room".into());
    }
    let found = [dir.join("game").join("GTAIV"), dir.join("game")].into_iter()
        .map(|p| p.display().to_string()).find(|p| super::is_game(p))
        .or_else(|| Some(dir.join("game.iso")).filter(|p| p.is_file()).map(|p| p.display().to_string()));
    // With no `game` or `game.iso`, a remembered extraction (game_path.txt) still counts.
    match found {
        Some(g) => args.extend(["--game".into(), g]),
        None => return std::fs::read_to_string(super::GAME_PATH).is_ok_and(|g| super::is_game(g.trim())),
    }
    true
}

/// Text can't be drawn yet, so missing files show as a red cross in front of you; logcat names the folder.
pub fn no_game() {
    fn cross(mut gizmos: Gizmos) {
        for x in [-0.4, 0.4] {
            gizmos.line(Vec3::new(-x, 1.1, -2.0), Vec3::new(x, 1.9, -2.0), Color::srgb(1.0, 0.1, 0.1));
        }
    }
    let dir = files_dir().display().to_string();
    App::new()
        .add_plugins(bevy_mod_openxr::add_xr_plugins(DefaultPlugins))
        .add_systems(Startup, move || error!("No game files: put a folder `game` or `game.iso` in {dir}"))
        .add_systems(Update, cross)
        .run();
}
