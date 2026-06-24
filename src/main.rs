use clap::Parser;
use pl_influences::{Args, run};

fn main() {
    env_logger::init();
    let args = Args::parse();
    if let Err(e) = run(args) {
        eprintln!("error: {}", e);
    }
}
