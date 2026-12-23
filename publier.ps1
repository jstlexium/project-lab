# Compile Project Lab ou Gamarium, fabrique son installateur (dossier dist), puis publie la release sur GitHub.
#   .\publier.ps1 -App Hub -Notes "Titre`n- point 1`n- point 2"
#   .\publier.ps1 -App Gamarium -Notes "..."
#   -SansPublier : fabrique seulement l'installateur.
# Numéro de version : celui du Cargo.toml du projet, à augmenter avant de publier.
param([Parameter(Mandatory)][ValidateSet('Hub', 'Gamarium')][string]$App, [string]$Notes, [switch]$SansPublier)

$ErrorActionPreference = 'Stop'
$repo = 'jstlexium/project-lab'
# Id : le même que dans src\apps.rs.
$config = @{
    Hub      = @{ Name = 'Project Lab'; Dir = $PSScriptRoot; Bin = 'project-lab.exe'; Exe = 'ProjectLab.exe'
                  Output = 'ProjectLab-Setup'; Id = 'E41F9C07-68AD-4B32-8D5E-0A9B73C6F215'; Tag = 'v'; Latest = 'true' }
    Gamarium = @{ Name = 'Gamarium'; Dir = (Join-Path $PSScriptRoot '..\Gamarium'); Bin = 'gamarium.exe'; Exe = 'Gamarium.exe'
                  Output = 'Gamarium-Setup'; Id = 'B7D2A6F4-3C18-4E5B-9A70-51F0C8E2D964'; Tag = 'gamarium-v'; Latest = 'false' }
}[$App]
if (-not $SansPublier -and -not $Notes) { throw 'Notes de version manquantes (-Notes).' }

$dir = (Resolve-Path $config.Dir).Path
$version = [regex]::Match([IO.File]::ReadAllText("$dir\Cargo.toml"), '(?m)^version = "(.+?)"').Groups[1].Value
Push-Location $dir
# Par cmd : PowerShell 5.1 prend la progression de cargo (stderr) pour des erreurs.
try { cmd /c "cargo build --release 2>&1" | Select-Object -Last 2 } finally { Pop-Location }
if ($LASTEXITCODE -ne 0) { throw 'La compilation a échoué.' }

$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup est introuvable (winget install JRSoftware.InnoSetup).' }
$defines = "/DName=$($config.Name)", "/DVersion=$version", "/DId=$($config.Id)", "/DExe=$($config.Exe)", "/DOutput=$($config.Output)",
    "/DSource=$dir\target\release\$($config.Bin)", "/DIcon=$dir\assets\icon.ico"
if ($App -eq 'Hub') { $defines += '/DReopen' }
& $iscc /Q @defines "$PSScriptRoot\installer\setup.iss"
if ($LASTEXITCODE -ne 0) { throw "L'installateur n'a pas été fabriqué." }
$setup = "$PSScriptRoot\dist\$($config.Output).exe"
Write-Host "$setup ($version)"
if ($SansPublier) { return }

$file = Join-Path $env:TEMP 'project-lab-notes.md'
[IO.File]::WriteAllText($file, $Notes)  # UTF-8 sans BOM
# Seul le hub est « latest » : le lien releases/latest/download/ProjectLab-Setup.exe doit toujours marcher.
gh release create "$($config.Tag)$version" $setup -R $repo --title "$($config.Name) $version" --notes-file $file "--latest=$($config.Latest)"
if ($LASTEXITCODE -ne 0) { throw 'La release GitHub a échoué.' }
