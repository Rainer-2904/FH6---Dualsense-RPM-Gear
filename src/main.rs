mod fh;

use std::process;

fn main() {
    let addr = "127.0.0.1:5300";
    if let Err(err) = fh::run(addr) {
        eprintln!("Error: {err}");
        process::exit(1);
    }
}