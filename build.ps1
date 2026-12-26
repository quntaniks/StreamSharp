$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    cargo build --locked --release --target wasm32-unknown-unknown -p streamsharp-engine
    if ($LASTEXITCODE) { throw 'Rust renderer build failed' }
    wasm-bindgen --target no-modules --no-typescript --out-dir extension --out-name core target/wasm32-unknown-unknown/release/streamsharp_engine.wasm
    if ($LASTEXITCODE) { throw 'WebAssembly binding generation failed' }
    cargo build --locked --release -p streamsharp
    if ($LASTEXITCODE) { throw 'Windows app build failed' }
    Write-Output 'Ready: target/release/streamsharp.exe and extension/'
} finally {
    Pop-Location
}
