use std::{str::FromStr, time::Duration, time::Instant};

use gpui::{AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use jiff::civil;

use crate::{
    activation,
    backend::CalendarBackend,
    bench::BenchBackend,
    disk::{CalendarPaths, DiskBackend},
    instance::{self, Instance, Listener, Request},
    state::WorkspaceState,
    theme,
    types::ViewMode,
    view_model::{CalendarViewModel, Intent},
    views::{CalendarAppView, theme::UiTheme},
    workspace::Workspace,
};

const EXIT_DELAY: Duration = Duration::from_millis(200);

#[derive(Debug, Clone)]
pub struct Args {
    pub date: Option<civil::Date>,
    pub new_event: bool,
    pub bench: Option<usize>,
    pub exit_after_frame: bool,
}

impl Args {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut parsed = Self {
            date: None,
            new_event: false,
            bench: None,
            exit_after_frame: false,
        };
        let mut it = args.into_iter();
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--date" => {
                    let value = it.next().ok_or("--date needs YYYY-MM-DD")?;
                    parsed.date = Some(civil::Date::from_str(&value).map_err(|e| e.to_string())?);
                }
                "--bench" => {
                    let value = it.next().ok_or("--bench needs an event count")?;
                    parsed.bench = Some(value.parse().map_err(|_| "invalid --bench count")?);
                }
                "--new" => parsed.new_event = true,
                "--exit-after-frame" => parsed.exit_after_frame = true,
                other => return Err(format!("unknown argument {other:?}")),
            }
        }
        Ok(parsed)
    }

    pub fn request(&self) -> Request {
        let date = self.date;
        if self.new_event {
            return Request::NewEvent { date };
        }
        Request::Show { date }
    }

    pub fn is_single_instance(&self) -> bool {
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

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let args = Args::parse(std::env::args().skip(1))?;
    let listener = if args.is_single_instance() {
        match instance::acquire(&args.request())? {
            Instance::Primary(listener) => Some(listener),
            Instance::Forwarded => return Ok(()),
        }
    } else {
        None
    };

    let resolved_theme = theme::load()?;
    let today = jiff::ZonedDateTime::now().date();
    let state = WorkspaceState::new(today, args.date.unwrap_or(today), ViewMode::Month);
    let workspace = Workspace::new(backend(&args)?, state);
    let event_count = workspace.events().len();
    let data_ready = started.elapsed();

    let mut initial_vm = CalendarViewModel::new(workspace, resolved_theme.palette.clone());
    initial_vm.dispatch(Intent::ApplyRequest(args.request()));

    let ui_theme = UiTheme::from(&resolved_theme);
    let exit_after_frame = args.exit_after_frame;

    gpui_platform::application().run(move |cx| {
        let em = resolved_theme.font_size;
        let preferred = size(px(em * 68.0), px(em * 46.0));
        let bounds = Bounds::centered(None, preferred, cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Calendar".into()),
                ..Default::default()
            }),
            window_min_size: Some(size(px(em * 40.0), px(em * 24.0))),
            app_id: Some(activation::APP_ID.to_string()),
            ..Default::default()
        };

        let vm_entity = cx.new(|_| initial_vm);
        let theme_for_window = ui_theme.clone();
        let vm_for_window = vm_entity.clone();

        let opened = cx.open_window(options, move |window, cx| {
            window.on_next_frame(move |_window, cx| {
                eprintln!(
                    "calendar: {event_count} events, data {:.1} ms, first frame {:.1} ms",
                    data_ready.as_secs_f64() * 1000.0,
                    started.elapsed().as_secs_f64() * 1000.0,
                );
                if exit_after_frame {
                    cx.spawn(async move |cx| {
                        cx.background_executor().timer(EXIT_DELAY).await;
                        cx.update(|cx| cx.quit());
                    })
                    .detach();
                }
            });

            cx.new(|cx| CalendarAppView::new(vm_for_window, theme_for_window, window, cx))
        });

        cx.spawn(async move |cx| {
            if let Err(error) = opened.await {
                eprintln!("calendar: failed to open window: {error}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();

        if let Some(listener) = listener {
            spawn_listener(listener, vm_entity, cx);
        }

        cx.activate(true);
    });

    Ok(())
}

fn spawn_listener(listener: Listener, vm: gpui::Entity<CalendarViewModel>, cx: &mut gpui::App) {
    let rx = listener.into_receiver();
    cx.spawn(async move |cx| {
        while let Ok(request) = rx.recv().await {
            vm.update(cx, |vm, cx| {
                if vm.dispatch(Intent::ApplyRequest(request)) {
                    cx.notify();
                }
            });
            activation::raise_window();
        }
    })
    .detach();
}
