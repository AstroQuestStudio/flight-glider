<#
.SYNOPSIS
  Telecharge 30 ans de climat horaire ERA5 pres de Lyon (via l'API d'archive Open-Meteo) et les range en CSV.

.DESCRIPTION
  Produit data\climat\era5-lyon.csv : time_utc,t2m,td2m,zi,sw,cc_low,ws10,wd10,gust
    t2m, td2m : temperature et point de rosee a 2 m (degC) ; zi : hauteur de couche limite ERA5 (m) ;
    sw : rayonnement solaire descendant (W/m2) ; cc_low : nuages bas (%) ; ws10, gust : vent et rafales a 10 m (m/s) ;
    wd10 : direction d'ou vient le vent (degres).
  Reanalyse ERA5 (Copernicus / ECMWF), point de grille le plus proche de Lyon (45,75 N ; 5,0 E, maille de 0,25 degre).
  Mentions a conserver : "Generated using Copernicus Climate Change Service information" et "Open-Meteo.com" (CC BY 4.0).
  L'API gratuite d'Open-Meteo est reservee a un usage non commercial : a revoir avant toute diffusion payante
  (alternative : le Climate Data Store de Copernicus, avec un compte).
  Un an par requete ; les annees deja presentes sont conservees (dossier data\climat\annees).

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\telecharger-climat.ps1
#>
param(
    [double]$Latitude = 45.65,
    [double]$Longitude = 4.91,
    [int]$AnneeDebut = 1995,
    [int]$AnneeFin = 2024,
    [string]$Dossier = "data\climat"
)

$ErrorActionPreference = "Stop"
$ci = [Globalization.CultureInfo]::InvariantCulture
$annees = Join-Path $Dossier "annees"
New-Item -ItemType Directory -Force $annees | Out-Null
$vars = "temperature_2m,dew_point_2m,boundary_layer_height,shortwave_radiation,cloud_cover_low,wind_speed_10m,wind_direction_10m,wind_gusts_10m"

foreach ($an in $AnneeDebut..$AnneeFin) {
    $fichier = Join-Path $annees "$an.json"
    if ((Test-Path $fichier) -and ((Get-Item $fichier).Length -gt 100000)) { continue }
    $url = "https://archive-api.open-meteo.com/v1/archive?latitude=$($Latitude.ToString($ci))&longitude=$($Longitude.ToString($ci))&start_date=$an-01-01&end_date=$an-12-31&hourly=$vars&models=era5&wind_speed_unit=ms&timezone=UTC"
    $ok = $false
    foreach ($essai in 1..4) {
        & curl.exe -s -f -m 120 -o "$fichier.part" $url
        if ($LASTEXITCODE -eq 0 -and (Test-Path "$fichier.part") -and ((Get-Item "$fichier.part").Length -gt 100000)) { $ok = $true; break }
        Start-Sleep -Seconds (5 * $essai)
    }
    if (-not $ok) { Remove-Item "$fichier.part" -ErrorAction SilentlyContinue; Write-Warning "Annee $an : echec (relancer le script)."; continue }
    Move-Item -Force "$fichier.part" $fichier
    Write-Host "annee $an telechargee"
    Start-Sleep -Milliseconds 500
}

$sortie = Join-Path $Dossier "era5-lyon.csv"
$ecr = New-Object IO.StreamWriter($sortie, $false, (New-Object Text.UTF8Encoding($false)))
$ecr.WriteLine("time_utc,t2m,td2m,zi,sw,cc_low,ws10,wd10,gust")
$lignes = 0
foreach ($an in $AnneeDebut..$AnneeFin) {
    $fichier = Join-Path $annees "$an.json"
    if (-not (Test-Path $fichier)) { continue }
    $h = (Get-Content $fichier -Raw | ConvertFrom-Json).hourly
    for ($i = 0; $i -lt $h.time.Count; $i++) {
        $v = @($h.temperature_2m[$i], $h.dew_point_2m[$i], $h.boundary_layer_height[$i], $h.shortwave_radiation[$i], $h.cloud_cover_low[$i], $h.wind_speed_10m[$i], $h.wind_direction_10m[$i], $h.wind_gusts_10m[$i])
        $cols = $v | ForEach-Object { if ($null -eq $_) { "" } else { ([double]$_).ToString($ci) } }
        $ecr.WriteLine($h.time[$i] + "," + ($cols -join ","))
        $lignes++
    }
}
$ecr.Close()
Write-Host ("Termine : {0} lignes horaires dans {1}. Source : ERA5 (Copernicus), Open-Meteo.com." -f $lignes, $sortie)