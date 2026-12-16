[package]
name = "specify"
edition = "v0.13.3"
version = "0.1.0"

[dependencies]
ael = { path = ".gen/ael" }

[ael]
ignore = ["dist/**", ".specify/**", ".specify-self-verify/**", "eslint.config.js"]
