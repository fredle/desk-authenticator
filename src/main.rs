//! Authenticator - 2FA Codes for PC - Two-factor sign-in codes on your PC, kept offline and locked with Windows Hello.
//!
//!   desk_authenticator.exe                 open the app
//!   desk_authenticator.exe --auto-update   internal: background update check/download
//!   desk_authenticator.exe --shots <dir>   write screenshots of made-up scenes, then exit
//!                                 (add --theme dark for the dark look)

#![windows_subsystem = "windows"]

mod app;
mod backup;
mod feedback;
mod i18n;
mod import;
mod keys;
mod license;
mod migration;
mod otp;
mod qr;
mod rate;
mod settings;
mod vault;
mod verify;
mod winsys;
mod shots;
mod theme;
mod update;

fn main() {
    // First thing, always: Velopack may need to run an install/uninstall/
    // update hook and exit before any of our own argument handling runs.
    update::run_app_hooks();

    let args: Vec<String> = std::env::args().skip(1).collect();

    // The detached child spawned below; must not spawn another.
    if args.first().map(String::as_str) == Some("--auto-update") {
        update::run_background_update();
        return;
    }
    if !args.iter().any(|a| a == "--shots") {
        update::maybe_spawn_background_update();
    }

    if let Err(e) = app::run(args) {
        eprintln!("{e}");
    }
}
