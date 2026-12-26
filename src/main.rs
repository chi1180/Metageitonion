fn main() {
    if let Err(err) = metageitonion::app::run() {
        eprintln!("起動に失敗しました: {err:#}");
        std::process::exit(1);
    }
}
