mod anim;
mod calc;
mod chrome;
mod cli;
mod config;
mod desktop;
mod dmenu;
mod emojis;
mod exec;
mod icons;
mod motion;
mod scripts;
mod search;
mod ui;
mod usage;
mod visibility;

use std::time::Instant;

fn main() -> gtk4::glib::ExitCode {
    let start_time = Instant::now();
    let mode = match cli::parse_args(std::env::args().skip(1)) {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("noir-launcher: {}", error.0);
            eprintln!("{}", cli::USAGE);
            return gtk4::glib::ExitCode::from(2);
        }
    };
    match mode {
        cli::Mode::Help => {
            println!("{}", cli::USAGE);
            gtk4::glib::ExitCode::SUCCESS
        }
        cli::Mode::Version => {
            println!("{}", cli::version_line());
            gtk4::glib::ExitCode::SUCCESS
        }
        cli::Mode::Normal => ui::run(start_time, &["noir-launcher"]),
        cli::Mode::Background => ui::run(start_time, &["noir-launcher", "--background"]),
        cli::Mode::Script(name) => ui::run(start_time, &["noir-launcher", "--script", &name]),
        cli::Mode::Emoji => ui::run(start_time, &["noir-launcher", "--emoji"]),
        cli::Mode::Dmenu {
            placeholder,
            prompt,
            on_delete,
        } => ui::run_dmenu(start_time, placeholder, prompt, on_delete),
    }
}
