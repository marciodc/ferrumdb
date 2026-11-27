mod runner;

use runner::{CliArgs, run_cli};

#[tokio::main]
async fn main() {
    let args = match CliArgs::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };

    match run_cli(args).await {
        Ok(output) => println!("{output}"),
        Err(err) => {
            eprintln!("Erro: {err}");
            std::process::exit(1);
        }
    }
}
