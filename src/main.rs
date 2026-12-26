fn main() {
    if let Err(err) = metageitonion::app::run() {
        eprintln!("Failed to start: {err:#}");
        std::process::exit(1);
    }
}
