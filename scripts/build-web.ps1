param(
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
$manifest = Join-Path $repo "Cargo.toml"
if (-not $OutDir) {
    $OutDir = Join-Path (Split-Path -Parent $repo) "dist\web"
}
$OutDir = [IO.Path]::GetFullPath($OutDir)

$cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
$wasmBindgen = Join-Path $env:USERPROFILE ".cargo\bin\wasm-bindgen.exe"
if (-not (Test-Path $cargo)) { throw "cargo not found at $cargo" }
if (-not (Test-Path $wasmBindgen)) {
    throw "wasm-bindgen not found. Run: cargo install wasm-bindgen-cli --version 0.2.132 --locked"
}

Write-Host "[1/4] Building wasm32 release library..."
& $cargo rustc --lib --target wasm32-unknown-unknown --release --manifest-path $manifest -- `
    -C link-arg=-zstack-size=8388608
if ($LASTEXITCODE -ne 0) { throw "cargo rustc failed" }

$wasm = Join-Path $repo "target\wasm32-unknown-unknown\release\go_midi_rust.wasm"
if (-not (Test-Path $wasm)) { throw "WASM output not found: $wasm" }

Write-Host "[2/4] Generating wasm-bindgen JavaScript bindings..."
if (Test-Path $OutDir) {
    Remove-Item -LiteralPath $OutDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Copy-Item (Join-Path $repo "web\index.html") (Join-Path $OutDir "index.html") -Force
Copy-Item (Join-Path $repo "web\main.js") (Join-Path $OutDir "main.js") -Force
Copy-Item (Join-Path $repo "web\ai-transcribe-worker.js") (Join-Path $OutDir "ai-transcribe-worker.js") -Force
Copy-Item (Join-Path $repo "web\README.md") (Join-Path $OutDir "README.md") -Force

& $wasmBindgen $wasm --out-dir $OutDir --target web --no-typescript
if ($LASTEXITCODE -ne 0) { throw "wasm-bindgen failed" }

Write-Host "[3/4] Copying app favicon..."
$assetTarget = Join-Path $OutDir "assets"
New-Item -ItemType Directory -Force -Path $assetTarget | Out-Null
Copy-Item (Join-Path $repo "assets\app-icon-256.png") (Join-Path $assetTarget "app-icon-256.png") -Force

Write-Host "[4/4] Build complete: $OutDir"
Get-ChildItem $OutDir | ForEach-Object {
    if ($_.PSIsContainer) { "  [dir] $($_.Name)" }
    else { "  $($_.Name)  $([math]::Round($_.Length / 1MB, 2)) MB" }
}
