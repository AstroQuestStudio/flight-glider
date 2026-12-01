<#
.SYNOPSIS
  Telecharge le relief de la region Lyon-Pilat (BD ALTI 25 m, IGN, Licence Ouverte) depuis la Geoplateforme.

.DESCRIPTION
  Produit dans data\mnt\ des tuiles <ix>_<iy>.bil (f32, 257 x 257 noeuds, maille de 25 m, premiere ligne au nord) et
  le fichier origine.txt lu par fg-zone::real. Le repere local a pour origine l'aerodrome de Lyon-Corbas
  (45,6542 N ; 4,9136 E, coordonnees a verifier sur l'AIP), soit X = 849015 m, Y = 6507878 m en Lambert-93.
  Les fichiers deja presents sont conserves : relancer le script reprend ou il s'est arrete.

  Donnees : IGN, BD ALTI (pas de 25 m), Licence Ouverte Etalab 2.0 (mention a conserver : "Source : IGN").
  CORRECTION 01/12/2026 : la couche ELEVATION.ELEVATIONGRIDCOVERAGE est la BD ALTI V1 au pas de 25 m (GetCapabilities),
  PAS du RGE ALTI ; une maille plus fine n'ajoute que de l'interpolation. Le RGE ALTI est la couche
  ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES (parametre -Couche).

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\telecharger-mnt.ps1
#>
param(
    [double]$OrigineX = 849015.0,
    [double]$OrigineY = 6507878.0,
    [double]$Maille = 25.0,
    [int]$Cellules = 256,
    # Etendue autour de l'origine, en km : ouest, est, sud, nord (par defaut : de la plaine de l'Est lyonnais au Pilat)
    [double]$OuestKm = 40.0,
    [double]$EstKm = 25.0,
    [double]$SudKm = 45.0,
    [double]$NordKm = 25.0,
    [string]$Dossier = "data\mnt",
    [string]$Couche = "ELEVATION.ELEVATIONGRIDCOVERAGE"
)

$ErrorActionPreference = "Stop"
$n = $Cellules + 1
$etendue = $Cellules * $Maille
New-Item -ItemType Directory -Force $Dossier | Out-Null
$ci = [Globalization.CultureInfo]::InvariantCulture
[IO.File]::WriteAllText((Join-Path $Dossier "origine.txt"),
    ("origine_x={0}`norigine_y={1}`nmaille={2}`ncellules={3}`n" -f $OrigineX.ToString($ci), $OrigineY.ToString($ci), $Maille.ToString($ci), $Cellules))

$ix0 = [int][Math]::Floor(-$OuestKm * 1000 / $etendue); $ix1 = [int][Math]::Floor($EstKm * 1000 / $etendue)
$iy0 = [int][Math]::Floor(-$SudKm * 1000 / $etendue);   $iy1 = [int][Math]::Floor($NordKm * 1000 / $etendue)
$total = ($ix1 - $ix0 + 1) * ($iy1 - $iy0 + 1); $fait = 0; $telecharge = 0

foreach ($iy in $iy0..$iy1) {
    foreach ($ix in $ix0..$ix1) {
        $fait++
        $fichier = Join-Path $Dossier "${ix}_${iy}.bil"
        if ((Test-Path $fichier) -and ((Get-Item $fichier).Length -eq $n * $n * 4)) { continue }
        # Les pixels du service sont centres : une emprise elargie d'une demi-maille donne des noeuds exactement
        # sur la grille locale (et les tuiles voisines partagent leurs noeuds de bord).
        $x0 = $OrigineX + $ix * $etendue - $Maille / 2; $x1 = $OrigineX + ($ix + 1) * $etendue + $Maille / 2
        $y0 = $OrigineY + $iy * $etendue - $Maille / 2; $y1 = $OrigineY + ($iy + 1) * $etendue + $Maille / 2
        $bbox = ("{0},{1},{2},{3}" -f $x0.ToString($ci), $y0.ToString($ci), $x1.ToString($ci), $y1.ToString($ci))
        $url = "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=$Couche&STYLES=&CRS=EPSG:2154&BBOX=$bbox&WIDTH=$n&HEIGHT=$n&FORMAT=image/x-bil;bits=32"
        $ok = $false
        foreach ($essai in 1..3) {
            & curl.exe -s -f -m 120 -o "$fichier.part" $url
            if ($LASTEXITCODE -eq 0 -and (Test-Path "$fichier.part") -and ((Get-Item "$fichier.part").Length -eq $n * $n * 4)) { $ok = $true; break }
            Start-Sleep -Seconds (2 * $essai)
        }
        if (-not $ok) { Remove-Item "$fichier.part" -ErrorAction SilentlyContinue; Write-Warning "Tuile ${ix}_${iy} : echec apres 3 essais (relancer le script)."; continue }
        Move-Item -Force "$fichier.part" $fichier
        $telecharge++
        Write-Host ("[{0}/{1}] tuile {2}_{3} telechargee" -f $fait, $total, $ix, $iy)
        Start-Sleep -Milliseconds 300
    }
}
$presentes = (Get-ChildItem $Dossier -Filter *.bil).Count
Write-Host ("Termine : {0} tuiles dans {1} ({2} nouvelles sur {3} attendues). Source : IGN, Licence Ouverte (couche $Couche)." -f $presentes, $Dossier, $telecharge, $total)