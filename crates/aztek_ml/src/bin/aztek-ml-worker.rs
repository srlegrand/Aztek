//! The worker Aztek hands its model work to: see `aztek_ml::worker`. Not a program to start by hand; it reads jobs on
//! its input and ends when the input closes.
//!
//! One thing it does when asked on its command line: `aztek-ml-worker --small-model <folder>` writes the very small
//! text model of `aztek_ml::tiny` into the folder and ends, for checks that need a model with nothing downloaded.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => std::process::exit(aztek_ml::worker::serve()),
        ["--small-model", folder] => match aztek_ml::tiny::write_text_model(std::path::Path::new(folder), 7) {
            Ok(()) => println!("{folder}"),
            Err(e) => {
                eprintln!("aztek-ml-worker: {e}");
                std::process::exit(1);
            }
        },
        _ => {
            eprintln!("aztek-ml-worker does Aztek's model runs and is started by Aztek. By hand it takes only: --small-model <folder>");
            std::process::exit(2);
        }
    }
}
