use std::env;

pub fn init_with_level(level: &str) {
    if env::var("RUST_LOG").is_err() {
        env::set_var("RUST_LOG", level);
    }
    let _ = env_logger::builder().format_timestamp(None).try_init();
}

