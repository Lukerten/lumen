//! Raising the window when another invocation forwards a request.
//!
//! Slint 1.19 keeps winit's `focus_window` internal, and Wayland compositors only honour
//! activation with an xdg-activation token the forwarding process does not have. On
//! Hyprland the compositor is asked directly; elsewhere raising is skipped.

use std::process::Command;

pub const APP_ID: &str = "lumen-calendar";

const HYPRLAND_SIGNATURE: &str = "HYPRLAND_INSTANCE_SIGNATURE";

/// Best effort: failures are logged, never fatal.
pub fn raise_window() {
    if std::env::var_os(HYPRLAND_SIGNATURE).is_none() {
        return;
    }
    if let Err(error) = focus_on_hyprland() {
        eprintln!("lumen-calendar: could not raise the window: {error}");
    }
}

/// Hyprland 0.57 parses `dispatch` arguments as Lua (`hl.dsp.*`).
fn focus_on_hyprland() -> Result<(), String> {
    let dispatch = format!(r#"hl.dsp.focus({{window="class:^{APP_ID}$"}})"#);
    let output = Command::new("hyprctl")
        .args(["dispatch", &dispatch])
        .output()
        .map_err(|error| error.to_string())?;
    let reply = String::from_utf8_lossy(&output.stdout)
        .trim()
        .to_lowercase();
    if !output.status.success() || reply.contains("error") || reply.contains("warning") {
        return Err(format!("hyprctl replied {reply:?}"));
    }
    Ok(())
}
