<#
.SYNOPSIS
  Telecharge la vegetation (forets) et l'eau (BD TOPO, IGN, Licence Ouverte) autour de Lyon-Corbas depuis la Geoplateforme (WFS).

.DESCRIPTION
  Produit, sous le dossier de donnees (-Dossier, "data" par defaut), trois dossiers de fichiers <ix>_<iy>.geojson
  (GeoJSON, Lambert-93 EPSG:2154) qui recouvrent exactement les memes carres de 6,4 km que les tuiles de relief
  (tools\telecharger-mnt.ps1), avec le meme origine.txt (copie de <Dossier>\mnt) :

    data\vegetation\  couche BDTOPO_V3:zone_de_vegetation       (MultiPolygon)  attributs : cleabs, nature, geometrie
    data\eau\         couche BDTOPO_V3:surface_hydrographique   (MultiPolygon)  attributs : cleabs, nature, persistance,
                                                                                 position_par_rapport_au_sol, geometrie
    data\cours_eau\   couche BDTOPO_V3:troncon_hydrographique   (LineString)    attributs : cleabs, nature, persistance,
                                                                                 position_par_rapport_au_sol,
                                                                                 classe_de_largeur, geometrie

  Les noms de couches et d'attributs ont ete verifies par DescribeFeatureType sur la Geoplateforme (30/11/2026). La
  couche des troncons n'a PAS d'attribut `largeur` : seulement `classe_de_largeur` (texte, une classe par troncon) ;
  fg-zone::vegetation la convertit en largeur approchee. Les geometries des troncons portent une altitude Z.
  Un objet a cheval sur deux tuiles figure dans les deux fichiers : fg-zone::vegetation le dedoublonne (cleabs).
  Pagination par startIndex/count, triee par cleabs (pages stables). Un fichier n'est ecrit (puis renomme) que lorsque
  toutes ses pages sont recues : relancer le script reprend ou il s'est arrete (fichiers deja presents conserves).

  Par defaut : seulement les 4 tuiles autour de l'origine (ix, iy dans {-1, 0}). Pour etendre, par exemple de -3 a 2 :
    powershell -ExecutionPolicy Bypass -File tools\telecharger-sols.ps1 -IxMin -3 -IxMax 2 -IyMin -3 -IyMax 2
  -Couches limite aux couches voulues (vegetation, eau, cours_eau), par exemple -Couches eau,cours_eau.

  Donnees : IGN, BD TOPO, Licence Ouverte Etalab 2.0 (mention a conserver : "Source : IGN").

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\telecharger-sols.ps1
.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\telecharger-sols.ps1 -Dossier C:\Users\mathi\Documents\planeur\data
#>
param(
    # Dossier de donnees : contient mnt\origine.txt et recevra vegetation\, eau\ et cours_eau\.
    [string]$Dossier = "data",
    [string]$DossierMnt = "",
    [int]$IxMin = -1,
    [int]$IxMax = 0,
    [int]$IyMin = -1,
    [int]$IyMax = 0,
    [string[]]$Couches = @("vegetation", "eau", "cours_eau"),
    # Objets par page (le service plafonne a 5000 d'apres les essais du telechargement des batiments).
    [int]$Page = 5000
)

$ErrorActionPreference = "Stop"
if ($DossierMnt -eq "") { $DossierMnt = Join-Path $Dossier "mnt" }
$origine = Join-Path $DossierMnt "origine.txt"
if (-not (Test-Path $origine)) { throw "Lancer d'abord tools\telecharger-mnt.ps1 (fichier $origine introuvable)." }
$ci = [Globalization.CultureInfo]::InvariantCulture
$meta = @{}
Get-Content $origine | ForEach-Object { if ($_ -match "^(\w+)=(.+)$") { $meta[$Matches[1]] = [double]::Parse($Matches[2], $ci) } }
$etendue = $meta["cellules"] * $meta["maille"]
$utf8 = New-Object Text.UTF8Encoding($false)
$service = "https://data.geopf.fr/wfs/ows?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&SRSNAME=EPSG:2154&outputFormat=application/json&sortBy=cleabs"

# Nom du sous-dossier -> couche WFS et attributs gardes (verifies par DescribeFeatureType).
$definitions = [ordered]@{
    "vegetation" = @{ Couche = "BDTOPO_V3:zone_de_vegetation";     Proprietes = "cleabs,nature,geometrie"; Objet = "zones de vegetation" }
    "eau"        = @{ Couche = "BDTOPO_V3:surface_hydrographique"; Proprietes = "cleabs,nature,persistance,position_par_rapport_au_sol,geometrie"; Objet = "surfaces d'eau" }
    "cours_eau"  = @{ Couche = "BDTOPO_V3:troncon_hydrographique"; Proprietes = "cleabs,nature,persistance,position_par_rapport_au_sol,classe_de_largeur,geometrie"; Objet = "troncons de cours d'eau" }
}

# Avec -File, "-Couches eau,cours_eau" arrive en un seul texte : on le redecoupe.
$Couches = @($Couches | ForEach-Object { $_ -split "," } | Where-Object { $_ -ne "" })
foreach ($nom in $Couches) {
    if (-not $definitions.Contains($nom)) { throw "Couche inconnue '$nom' (attendu : vegetation, eau, cours_eau)." }
    $def = $definitions[$nom]
    $sortie = Join-Path $Dossier $nom
    New-Item -ItemType Directory -Force $sortie | Out-Null
    Copy-Item -Force $origine (Join-Path $sortie "origine.txt")
    $base = "$service&TYPENAMES=$($def.Couche)&PROPERTYNAME=$($def.Proprietes)"

    $total = ($IxMax - $IxMin + 1) * ($IyMax - $IyMin + 1); $fait = 0; $nouvelles = 0
    foreach ($iy in $IyMin..$IyMax) {
        foreach ($ix in $IxMin..$IxMax) {
            $fait++
            $fichier = Join-Path $sortie "${ix}_${iy}.geojson"
            if ((Test-Path $fichier) -and ((Get-Item $fichier).Length -gt 0)) { continue }
            $x0 = $meta["origine_x"] + $ix * $etendue; $y0 = $meta["origine_y"] + $iy * $etendue
            $bbox = ("{0},{1},{2},{3},EPSG:2154" -f $x0.ToString($ci), $y0.ToString($ci), ($x0 + $etendue).ToString($ci), ($y0 + $etendue).ToString($ci))
            $part = "$fichier.part"
            $debut = 0; $nb = 0; $attendu = -1; $ok = $true
            $w = New-Object IO.StreamWriter($part, $false, $utf8)
            try {
                $w.Write('{"type":"FeatureCollection","features":[')
                $premier = $true
                while ($attendu -lt 0 -or $debut -lt $attendu) {
                    $url = "$base&count=$Page&startIndex=$debut&BBOX=$bbox"
                    $texte = $null
                    foreach ($essai in 1..4) {
                        & curl.exe -s -f -m 180 -o "$part.page" $url
                        if ($LASTEXITCODE -eq 0 -and (Test-Path "$part.page")) {
                            $t = [IO.File]::ReadAllText("$part.page", $utf8)
                            # Une reponse valide est un JSON de FeatureCollection avec son total (une erreur du service est du XML).
                            if ($t.StartsWith('{"type":"FeatureCollection"') -and ($t -match '"totalFeatures":(\d+)')) { $texte = $t; break }
                        }
                        Start-Sleep -Seconds (3 * $essai)
                    }
                    if ($null -eq $texte) { $ok = $false; break }
                    $attendu = [int]$Matches[1]
                    $i0 = $texte.IndexOf('"features":[') + 12
                    $i1 = $texte.IndexOf('],"totalFeatures"')
                    if ($i0 -lt 12 -or $i1 -lt $i0) { $ok = $false; break }
                    $corps = $texte.Substring($i0, $i1 - $i0)
                    $retourne = if ($texte -match '"numberReturned":(\d+)') { [int]$Matches[1] } else { 0 }
                    if ($retourne -gt 0) {
                        if (-not $premier) { $w.Write(',') }
                        $w.Write($corps)
                        $premier = $false
                    }
                    $nb += $retourne
                    if ($retourne -eq 0) { break }
                    $debut += $retourne
                }
                $w.Write(']}')
            }
            finally { $w.Dispose(); Remove-Item "$part.page" -ErrorAction SilentlyContinue }
            if (-not $ok -or $nb -ne $attendu) {
                Remove-Item $part -ErrorAction SilentlyContinue
                Write-Warning "$nom, tuile ${ix}_${iy} : echec ($nb $($def.Objet) sur $attendu ; relancer le script)."
                continue
            }
            Move-Item -Force $part $fichier
            $nouvelles++
            Write-Host ("[{0}] [{1}/{2}] tuile {3}_{4} : {5} {6}, {7:N1} Mo" -f $nom, $fait, $total, $ix, $iy, $nb, $def.Objet, ((Get-Item $fichier).Length / 1MB))
            Start-Sleep -Milliseconds 300
        }
    }
    $presentes = (Get-ChildItem $sortie -Filter *.geojson).Count
    Write-Host ("Termine ({0}) : {1} tuiles dans {2} ({3} nouvelles sur {4} attendues). Source : IGN, BD TOPO, Licence Ouverte." -f $nom, $presentes, $sortie, $nouvelles, $total)
}
