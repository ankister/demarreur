mod config;
mod extension;
mod lanceur;
mod maj;
mod ui;

fn main() -> gtk::glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 2 && args[1] == "--version" {
        println!("demarreur {}", env!("CARGO_PKG_VERSION"));
        return gtk::glib::ExitCode::SUCCESS;
    }
    if args.len() == 3 && args[1] == "--lancer" {
        return lanceur::lancer(&args[2]);
    }
    ui::executer()
}
