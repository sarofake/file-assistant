// File Assistant — Created by Saro.
// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    file_assistant_lib::run()
}
