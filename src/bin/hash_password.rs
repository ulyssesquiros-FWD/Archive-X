use std::env;
use std::io::{self, Read};
use std::process;

use archive_x::security;

fn main() {
    let mut password = env::args().nth(1).unwrap_or_default();

    if password.is_empty()
        && let Ok(from_env) = env::var("ADMIN_PASSWORD_PLAIN")
    {
        password = from_env;
    }

    if password.is_empty() {
        let mut buffer = String::new();
        if io::stdin().read_to_string(&mut buffer).is_ok() {
            password = buffer.trim_end_matches(['\r', '\n']).to_string();
        }
    }

    if password.len() < 8 {
        eprintln!("Usage: cargo run --bin hash-password -- \"<password-min-8-chars>\"");
        eprintln!("Or pipe password via stdin / ADMIN_PASSWORD_PLAIN.");
        process::exit(1);
    }

    match security::hash_password(&password) {
        Ok(hash) => println!("{hash}"),
        Err(err) => {
            eprintln!("Failed to generate Argon2id hash: {err}");
            process::exit(1);
        }
    }
}
