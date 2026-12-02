//! The program of the app on a desktop and on iOS (Android starts `android_main` of the library).

fn main() -> Result<(), String> {
    weft_mobile::run()
}
