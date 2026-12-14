mod cli;

fn main() {
    if let Err(error) = cli::run() {
        eprintln!("calendarctl: {error}");
        std::process::exit(1);
    }
}
