use clap::Parser;
use pl_family_tree::{Args, run};

fn main() {
    env_logger::init();
    let args = Args::parse();
    if let Err(e) = run(args) {
        eprintln!("error: {}", e);
    }
}
