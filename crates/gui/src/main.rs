//! Point d'entrée de BlocNote (GUI egui).
//!
//! CLI : `blocnote [--version|--help] [FICHIER...]`
//! Les fichiers passés en argument sont ouverts au démarrage.

mod app;
mod i18n;

use app::App;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_help() {
    println!(
        "BlocNote {VERSION} — éditeur de texte simple, persistant, multi-plateforme\n\
         \n\
         Usage : blocnote [OPTIONS] [FICHIER...]\n\
         \n\
         Options :\n\
         \x20   --version    affiche la version et quitte\n\
         \x20   --help       affiche cette aide et quitte\n\
         \n\
         Sans option, lance la GUI. Les FICHIER passés en argument sont ouverts.\n\
         La session (onglets, curseur, encodage) est restaurée automatiquement."
    );
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") {
        println!("blocnote {VERSION}");
        std::process::exit(0);
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        std::process::exit(0);
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("blocnote")
            .with_title("BlocNote")
            .with_inner_size([1024.0, 700.0])
            .with_min_inner_size([560.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "BlocNote",
        options,
        Box::new(|_cc| Ok(Box::new(App::new(&args)) as Box<dyn eframe::App>)),
    )
}
