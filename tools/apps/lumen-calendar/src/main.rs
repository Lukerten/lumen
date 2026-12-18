mod actions;
mod activation;
mod backend;
mod bench;
mod bridge;
mod changes;
mod disk;
mod draft;
mod editor_dates;
mod instance;
mod lanes;
mod model;
mod month;
mod period;
mod presenter;
mod render;
mod state;
mod theme;
#[cfg(test)]
mod ui_tests;
mod week;
mod workspace;

use std::{cell::Cell, rc::Rc, str::FromStr, time::Instant};

use jiff::civil;
use slint::ComponentHandle;

use crate::{
    backend::CalendarBackend,
    bench::BenchBackend,
    bridge::Bridge,
    disk::{CalendarPaths, DiskBackend},
    instance::{Instance, Listener, Request},
    state::WorkspaceState,
    workspace::Workspace as WorkspaceController,
};

slint::include_modules!();

const EXIT_DELAY: std::time::Duration = std::time::Duration::from_millis(200);

struct Args {
    date: Option<civil::Date>,
    new_event: bool,
    bench: Option<usize>,
    exit_after_frame: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        date: None,
        new_event: false,
        bench: None,
        exit_after_frame: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--date" => {
                let value = it.next().ok_or("--date needs YYYY-MM-DD")?;
                args.date = Some(civil::Date::from_str(&value).map_err(|e| e.to_string())?);
            }
            "--bench" => {
                let value = it.next().ok_or("--bench needs an event count")?;
                args.bench = Some(value.parse().map_err(|_| "invalid --bench count")?);
            }
            "--new" => args.new_event = true,
            "--exit-after-frame" => args.exit_after_frame = true,
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    Ok(args)
}

impl Args {
    fn request(&self) -> Request {
        let date = self.date;
        if self.new_event {
            return Request::NewEvent { date };
        }
        Request::Show { date }
    }

    /// Benchmarks and smoke tests run beside a user's window instead of forwarding to it.
    fn is_single_instance(&self) -> bool {
        self.bench.is_none() && !self.exit_after_frame
    }
}

fn backend(args: &Args) -> Result<Box<dyn CalendarBackend>, String> {
    Ok(match args.bench {
        Some(count) => Box::new(BenchBackend::new(count)),
        None => Box::new(DiskBackend::new(
            CalendarPaths::from_env().map_err(|error| error.to_string())?,
        )),
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let args = parse_args()?;
    let listener = if args.is_single_instance() {
        match instance::acquire(&args.request())? {
            Instance::Primary(listener) => Some(listener),
            Instance::Forwarded => return Ok(()),
        }
    } else {
        None
    };
    let theme = theme::load()?;

    let today = jiff::ZonedDateTime::now().date();
    let state = WorkspaceState::new(today, args.date.unwrap_or(today), ViewMode::Month);
    let controller = WorkspaceController::new(backend(&args)?, state);
    let event_count = controller.events().len();
    let data_ready = started.elapsed();

    let app = AppWindow::new()?;
    apply_theme(&app, &theme);
    slint::set_xdg_app_id(activation::APP_ID)?;
    let bridge = Bridge::new(&app, controller, theme.palette);
    bridge.connect();
    bridge.apply(args.request());
    if let Some(listener) = listener {
        attach_listener(listener, bridge)?;
    }

    let first_frame = Rc::new(Cell::new(false));
    let weak = app.as_weak();
    let exit_after_frame = args.exit_after_frame;
    app.window().set_rendering_notifier(move |state, _| {
        if !matches!(state, slint::RenderingState::AfterRendering) || first_frame.replace(true) {
            return;
        }
        eprintln!(
            "lumen-calendar: {event_count} events, data {:.1} ms, first frame {:.1} ms",
            data_ready.as_secs_f64() * 1000.0,
            started.elapsed().as_secs_f64() * 1000.0,
        );
        if exit_after_frame {
            let weak = weak.clone();
            slint::Timer::single_shot(EXIT_DELAY, move || {
                if let Some(app) = weak.upgrade() {
                    let _ = app.hide();
                }
            });
        }
    })?;

    app.run()?;
    Ok(())
}

fn attach_listener(listener: Listener, bridge: Bridge) -> Result<(), slint::PlatformError> {
    listener.attach(move |request| {
        bridge.apply(request);
        activation::raise_window();
    })
}

fn apply_theme(app: &AppWindow, theme: &theme::ResolvedTheme) {
    let global = app.global::<Theme>();
    global.set_background(theme.background);
    global.set_background_alt(theme.background_alt);
    global.set_background_accent(theme.background_accent);
    global.set_color(theme.color);
    global.set_color_alt(theme.color_alt);
    global.set_color_accent(theme.color_accent);
    global.set_error(theme.error);
    global.set_rounding(theme.rounding);
    global.set_font_family(theme.font_family.as_str().into());
    global.set_em(theme.font_size);
}
