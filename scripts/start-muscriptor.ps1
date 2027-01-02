param(
    [ValidateSet("small", "medium", "large")]
    [string]$Model = "large",
    [string]$Device = "auto",
    [string]$DType = "auto",
    [int]$Port = 8222,
    [string]$PythonExe = "python",
    [string]$TorchIndexUrl = "https://download.pytorch.org/whl/cpu",
    [switch]$SetupOnly
)

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
$venv = Join-Path $repo ".venv-muscriptor"
$venvPython = Join-Path $venv "Scripts\python.exe"

if (-not (Test-Path $venvPython)) {
    Write-Host "Creating MuScriptor virtual environment at $venv ..."
    & $PythonExe -m venv $venv
    if ($LASTEXITCODE -ne 0) { throw "Could not create the Python virtual environment." }
    Write-Host "Installing PyTorch (this may take several minutes) ..."
    & $venvPython -m pip install --disable-pip-version-check --upgrade pip
    if ($LASTEXITCODE -ne 0) { throw "pip upgrade failed." }
    & $venvPython -m pip install --disable-pip-version-check torch torchaudio --index-url $TorchIndexUrl
    if ($LASTEXITCODE -ne 0) { throw "PyTorch installation failed." }
    & $venvPython -m pip install --disable-pip-version-check -r (Join-Path $repo "backend\requirements.txt")
    if ($LASTEXITCODE -ne 0) { throw "MuScriptor installation failed." }
}

if ($SetupOnly) {
    Write-Host "MuScriptor environment is ready at $venv"
    exit 0
}

if (-not $env:HF_TOKEN) {
    Write-Host "MuScriptor weights are gated under CC BY-NC 4.0."
    Write-Host "Accept https://huggingface.co/MuScriptor/muscriptor-$Model and set HF_TOKEN before the first transcription."
}

Write-Host "Starting MuScriptor backend (model=$Model, device=$Device, port=$Port) ..."
$serverArgs = @(
    (Join-Path $repo "backend\muscriptor_server.py"),
    "--model", $Model,
    "--device", $Device,
    "--port", "$Port"
)
if ($DType -and $DType -ne "auto") {
    $serverArgs += @("--dtype", $DType)
}
& $venvPython @serverArgs
exit $LASTEXITCODE
