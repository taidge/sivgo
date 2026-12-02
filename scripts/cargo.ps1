# Run Cargo from this workspace using the caller's environment.
# Example: ./scripts/cargo.ps1 test --workspace
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    & cargo @args
    exit $LASTEXITCODE
} finally {
    Pop-Location
}
