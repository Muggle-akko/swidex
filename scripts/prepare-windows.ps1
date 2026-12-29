$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$build = Join-Path $root 'src-tauri/credential-helper/target'
cargo build --locked --release --target $target --target-dir $build --manifest-path (Join-Path $root 'src-tauri/credential-helper/Cargo.toml')
if ($LASTEXITCODE -ne 0) { throw 'Swidex credential helper build failed' }
$destination = Join-Path $root 'src-tauri/binaries'
New-Item -ItemType Directory -Path $destination -Force | Out-Null
Copy-Item (Join-Path $build "$target/release/swidex-credential.exe") (Join-Path $destination "swidex-credential-$target.exe") -Force
