#![windows_subsystem = "windows"]
mod dialog;
mod drawing;
mod windows;
fn main() {
    unsafe {
        windows::run();
    }
}
