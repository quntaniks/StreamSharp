$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
# From the repo root, after preparing the 0.22 and 0.23 weights.
./tools/pairs24.ps1
rustc --target wasm32-unknown-unknown --crate-type cdylib --edition 2021 -C strip=symbols -O tools/motion24.rs -o target/v24/motion.wasm
rustc --edition 2021 -O tools/temporal24.rs -o target/v24/temporal.exe
Push-Location target/v24
try { ./temporal.exe | Tee-Object eval.log } finally { Pop-Location }
$d="$PWD/target/v24";$motion=[Convert]::ToBase64String([IO.File]::ReadAllBytes("$d/motion.wasm"));$weights=[Convert]::ToBase64String([IO.File]::ReadAllBytes("$d/temporal.bin"));[IO.File]::WriteAllText("$PWD/extension/weights24.js","globalThis.motion24='$motion'`nglobalThis.weights24='$weights'`n")
node tests/motion24.mjs
