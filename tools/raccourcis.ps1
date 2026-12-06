<#
.SYNOPSIS
  Crée (ou met à jour) deux raccourcis sur le Bureau qui lancent le simulateur : le menu, et un vol direct à Lyon remorqué.

.DESCRIPTION
  Par défaut ils visent target\release\fg-rendu.exe (chargement ≈ 7 s, 10 % plus rapide) s'il existe, sinon target\debug.
  Compilation release : `cargo build --release -j 1 -p fg-rendu` (≈ 22 min). Le raccourci doit être relancé après une
  nouvelle compilation seulement si le chemin change.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\raccourcis.ps1
#>
param([string]$Profil = "")
$depot = Split-Path -Parent $PSScriptRoot
if ($Profil -eq "") { $Profil = if (Test-Path "$depot\target\release\fg-rendu.exe") { "release" } else { "debug" } }
$exe = Join-Path $depot "target\$Profil\fg-rendu.exe"
if (-not (Test-Path $exe)) { throw "Introuvable : $exe (compiler d'abord)." }
$bureau = [Environment]::GetFolderPath("Desktop")
$sh = New-Object -ComObject WScript.Shell
foreach ($r in @(@{ Nom = "Flight Glider (menu)"; Args = "" },
                 @{ Nom = ("Flight Glider - Lyon remorqu" + [char]0x00E9); Args = "--lyon --remorque --cap 0 --plein-ecran" })) {
    $lnk = $sh.CreateShortcut((Join-Path $bureau ($r.Nom + ".lnk")))
    $lnk.TargetPath = $exe
    $lnk.Arguments = $r.Args
    $lnk.WorkingDirectory = $depot
    $lnk.Description = "Simulateur de vol à voile (profil $Profil)"
    $lnk.Save()
    Write-Host ("Raccourci : {0} -> {1}" -f $lnk.FullName, $exe)
}
