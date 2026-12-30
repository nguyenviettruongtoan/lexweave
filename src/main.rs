mod cli;
mod compile;
mod cover;
mod scan;

fn main() {
    if let Err(problem) = cli::run() {
        eprintln!("lexweave: {problem}");
        std::process::exit(2);
    }
}
