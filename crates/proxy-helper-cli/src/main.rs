fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = proxy_helper_core::cli::run_cli(&args);
    std::process::exit(code);
}
