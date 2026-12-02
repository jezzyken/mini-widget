$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'
$root = "C:\Users\jezre\Documents\proj\mini-widget"
$log  = "$root\scripts\install-toolchain.log"
function Say($m) {
  $line = "[{0}] {1}" -f (Get-Date -Format 'HH:mm:ss'), $m
  Write-Output $line
  try { Add-Content -Path $log -Value $line -Encoding utf8 } catch {}
}

Say "=== Tauri toolchain install starting ==="

# ---------- 1. VS 2022 Build Tools (MSVC linker + Windows SDK) ----------
Say "Installing VS 2022 Build Tools (VCTools workload). THIS PROMPTS FOR UAC - click Yes."
& winget install --id Microsoft.VisualStudio.2022.BuildTools --source winget `
  --override "--wait --passive --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended" `
  --accept-package-agreements --accept-source-agreements --disable-interactivity
$vs = $LASTEXITCODE
Say "winget VS Build Tools exit code: $vs"

# ---------- 2. Rustup ----------
Say "Installing Rustup (per-user, no UAC expected)..."
& winget install --id Rustlang.Rustup --source winget `
  --accept-package-agreements --accept-source-agreements --disable-interactivity
$rs = $LASTEXITCODE
Say "winget Rustup exit code: $rs"

# ---------- 3. Refresh PATH from registry (this shell won't see it) ----------
$machinePath = [Environment]::GetEnvironmentVariable('Path', 'Machine')
$userPath    = [Environment]::GetEnvironmentVariable('Path', 'User')
$env:Path = "$machinePath;$userPath"
$rustupHome = Join-Path $env:USERPROFILE '.cargo\bin'
if (Test-Path $rustupHome) {
  $env:Path = "$rustupHome;$env:Path"
  Say "Added $rustupHome to PATH"
} else {
  Say "WARNING: $rustupHome NOT FOUND - rustup install failed"
}

# ---------- 4. Default toolchain + components ----------
Say "Setting default toolchain to stable-x86_64-pc-windows-msvc..."
& "$rustupHome\rustup.exe" default stable-x86_64-pc-windows-msvc
Say "rustup default exit code: $LASTEXITCODE"

Say "rustc: $((& "$rustupHome\rustc.exe" --version) 2>&1)"
Say "cargo: $((& "$rustupHome\cargo.exe" --version) 2>&1)"

# ---------- 5. Verify MSVC linker ----------
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (Test-Path $vswhere) {
  $inst = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
  Say "VS install path: $inst"
  if ($inst) {
    $link = Get-ChildItem -Path "$inst\VC\Tools\MSVC\*\bin\Hostx64\x64\link.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    Say "link.exe: $(if($link){$link.FullName}else{'NOT FOUND'})"
  }
} else {
  Say "vswhere.exe not found"
}

# ---------- 6. Smoke test: compile + link a hello world ----------
Say "Smoke test: cargo new + build (verifies rustc AND the MSVC linker)"
$smoke = "$root\scripts\toolchain-smoke"
Remove-Item -Recurse -Force $smoke -ErrorAction SilentlyContinue
& "$rustupHome\cargo.exe" new $smoke --bin 2>&1 | ForEach-Object { Say "  cargo new: $_" }
Push-Location $smoke
& "$rustupHome\cargo.exe" build 2>&1 | ForEach-Object { Say "  build: $_" }
$buildExit = $LASTEXITCODE
Pop-Location
Say "SMOKE TEST BUILD EXIT CODE: $buildExit"
if ($buildExit -eq 0) {
  Say "SMOKE TEST PASSED - rustc + linker both working"
} else {
  Say "SMOKE TEST FAILED - see output above"
}

Say "=== toolchain install finished ==="
