mod cli;

fn main() {
    if let Err(error) = cli::run() {
        eprintln!("calendar-cli: {error}");
        std::process::exit(1);
    }
}
