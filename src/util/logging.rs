use std::env;

pub fn init() {
    if env::var("RUST_LOG").is_err() {
        // Default to info, CLI flag can override via env later
        env::set_var("RUST_LOG", "info");
    }
    let _ = env_logger::builder().format_timestamp(None).try_init();
}

