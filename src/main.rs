use crate::utils::Login;
use crate::vault::Vault;
use copypasta_ext::prelude::*;
use copypasta_ext::wayland_bin::ClipboardContext;
use notify_rust::Notification;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

pub mod cache;
pub mod serde;
pub mod session;
pub mod utils;
pub mod vault;

fn main() {
    let mut vault = Vault::default();
    let mut ctx = ClipboardContext::new().unwrap();

    if !Path::new(&format!("{}/bitwarden-menu/fuzzel", *utils::CACHE_PATH)).exists()
        || !Path::new(&format!("{}/bitwarden-menu/cache", *utils::CACHE_PATH)).exists()
        || !Path::new(&format!("{}/bitwarden-menu/images/", *utils::CACHE_PATH)).exists()
    {
        cache::write(&vault.get_logins());
    }

    let ids = cache::read_ids().unwrap();
    let mut index: usize = 0;

    loop {
        let mut fuzzel = Command::new("fuzzel")
            .args([
                "-d",           // Launch in dmenu mode
                "-p",           // Set the prompt text to
                "Bitwarden: ",  // Bitwarden:
                "--only-match", // Don't allow custom input
                "--index",      // Set return type to index of entry instead of name
                "--select-index",
                &index.to_string(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let _input = Command::new("cat")
            .args([&format!("{}/bitwarden-menu/fuzzel", *utils::CACHE_PATH)])
            .stdout(fuzzel.stdin.take().unwrap())
            .spawn()
            .unwrap()
            .wait();
        let output = fuzzel
            .wait_with_output()
            .expect("Failed to execute process");
        let stdout = utils::parse_output(output.stdout);
        let stderr = utils::parse_output(output.stderr);
        match output.status.code().unwrap() {
            1 => {
                println!("Error occured:");
                println!("{stdout}");
                println!("{stderr}");
                return;
            }
            0 => {
                println!("Copy password");
                // Copy password
                index = stdout.parse::<usize>().unwrap();
                let id = ids.get(index).unwrap();
                let login = vault.get_login(id);
                match login.password {
                    Some(password) => {
                        ctx.set_contents(password).unwrap();
                        Notification::new()
                            .summary(&login.name)
                            .body("Password copied to clipboard")
                            .icon(&format!(
                                "file://{}/bitwarden-menu/images/{}.png",
                                *utils::CACHE_PATH,
                                id
                            ))
                            .show()
                            .unwrap();
                        return;
                    }
                    None => utils::show_error(format!(
                        "Login entry '{}' does not have a password.",
                        login.name
                    )),
                }
            }
            2 => {
                println!("Close");
                return;
            }
            10 => {
                println!("Show login");
                // Show login
                index = stdout.parse::<usize>().unwrap();
                let id = ids.get(index).unwrap();
                let login = vault.get_login(id);
                let mut fuzzel = Command::new("fuzzel")
                    .args([
                        "-d",           // Launch in dmenu mode
                        "-sep",         // Set the seperator between entries to
                        "\x0f",         // \x0f to allow for \n
                        "-i",           // Case-insensitive
                        "-no-custom",   // Don't allow custom input
                        "-format",      // Set return type to
                        "i",            // index of entry instead of name
                        "-markup-rows", // Parse pango markup
                    ])
                    .stdin(Stdio::piped())
                    .spawn()
                    .expect("Failed to execute process");

                let mut stdin = fuzzel.stdin.take().expect("Failed to open stdin");
                std::thread::spawn(move || {
                    stdin
                        .write_all(login.to_fuzzel_string_detailed().as_bytes())
                        .expect("Failed to write to stdin");
                });

                let output = fuzzel.wait_with_output().expect("Failed to read stdout");
                println!("{}", utils::parse_output(output.stdout));
            }
            _ => println!("index: {}, code: {}", index, output.status.code().unwrap()),
        }
    }
}
