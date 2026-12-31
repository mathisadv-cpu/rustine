# Compile Rustine et son installateur dans dist, sans inscrire les chemins de ce PC dans l'exe.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$rustup = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { "$env:USERPROFILE\.rustup" }
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$root=rustine", "--remap-path-prefix=$rustup=rustup", "-Ctarget-feature=+crt-static") -join [char]0x1f
Push-Location $root
try {
    # Cargo ecrit sa progression sur stderr, ce n'est pas une erreur.
    $ErrorActionPreference = 'Continue'
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'Compilation en echec' }
    $version = ((Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0]).Groups[1].Value
    $iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $iscc) { throw 'Inno Setup 6 introuvable' }
    & $iscc /Qp "/DVersion=$version" installer\rustine.iss
    if ($LASTEXITCODE) { throw 'Installateur en echec' }
} finally { Pop-Location }
