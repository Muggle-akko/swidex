use std::{env, path::PathBuf, process::Command};

pub(super) fn curl() -> Command {
    #[cfg(windows)]
    {
        let system_root = env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let mut command = Command::new(PathBuf::from(system_root).join("System32/curl.exe"));
        silent(&mut command);
        command
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("/usr/bin/curl")
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("curl")
    }
}

pub(super) fn silent(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    command
}

pub(super) fn codex_command() -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    let names: &[&str] = if cfg!(windows) {
        &["codex.exe", "codex.cmd"]
    } else {
        &["codex"]
    };
    env::split_paths(&paths).find_map(|dir| {
        names
            .iter()
            .map(|name| dir.join(name))
            .find(|file| file.is_file())
    })
}

pub(super) fn credential_command(account: &str) -> Result<(String, Vec<String>), String> {
    #[cfg(target_os = "macos")]
    let spec = (
        "/usr/bin/security".to_string(),
        [
            "find-generic-password",
            "-s",
            super::KEYCHAIN_SERVICE,
            "-a",
            account,
            "-w",
        ]
        .map(str::to_owned)
        .to_vec(),
    );
    #[cfg(target_os = "linux")]
    let spec = (
        "/usr/bin/secret-tool".to_string(),
        [
            "lookup",
            "service",
            super::KEYCHAIN_SERVICE,
            "account",
            account,
        ]
        .map(str::to_owned)
        .to_vec(),
    );
    #[cfg(windows)]
    let spec = {
        let exe = env::current_exe().map_err(super::to_string_err)?;
        let helper = exe.with_file_name("swidex-credential.exe");
        if !cfg!(test) && !helper.is_file() {
            return Err("找不到 Swidex 凭据助手，请重新安装 Windows 版。".into());
        }
        (super::display_path(&helper), vec![account.to_owned()])
    };
    Ok(spec)
}
