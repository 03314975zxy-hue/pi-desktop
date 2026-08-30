$ErrorActionPreference = "Stop"

$projectRoot = Split-Path -Parent $PSScriptRoot
Push-Location $projectRoot
try {
    npm install --include=dev
    npm run tauri build -- --no-bundle

    $source = Join-Path $projectRoot "src-tauri\target\release\pi-desktop.exe"
    $destination = Join-Path $projectRoot "Pi Desktop.exe"
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) {
        throw "Build completed without producing $source"
    }

    Copy-Item -LiteralPath $source -Destination $destination -Force
    Write-Host "Created: $destination"
}
finally {
    Pop-Location
}
