// Su Windows evita la finestra nera della console.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    std::process::exit(universal_backup_lib::avvia());
}
