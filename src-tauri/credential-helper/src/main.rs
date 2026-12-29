#[cfg(windows)]
fn main() -> std::io::Result<()> {
    use std::io::{self, Write};

    let mut args = std::env::args().skip(1);
    let account = args
        .next()
        .filter(|value| value.starts_with("swidex-provider-") && args.next().is_none())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid Swidex profile"))?;
    let token = swidex_credential::read(&account)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Swidex API key is missing"))?;
    io::stdout().write_all(token.as_bytes())
}

#[cfg(not(windows))]
fn main() {}
