use std::process::Command;

pub const APP_ID: &str = "calendar";

const HYPRLAND_SIGNATURE: &str = "HYPRLAND_INSTANCE_SIGNATURE";

pub fn raise_window() {
    if std::env::var_os(HYPRLAND_SIGNATURE).is_none() {
        return;
    }
    if let Err(error) = focus_on_hyprland() {
        eprintln!("calendar: could not raise the window: {error}");
    }
}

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
