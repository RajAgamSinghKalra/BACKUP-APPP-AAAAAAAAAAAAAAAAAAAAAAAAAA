fn main() {
    if std::env::args().any(|argument| argument == "--smoke-test") {
        println!("backup-platform-desktop smoke ok");
        return;
    }

    backup_platform_desktop_lib::run();
}
