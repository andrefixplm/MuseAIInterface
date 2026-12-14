param(
 [string]$BestMindZip=".\BestMind-0.4.0-portable.zip",
 [switch]$SkipBuild
)
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
 if (!$SkipBuild) {
    $env:RUSTFLAGS="--remap-path-prefix=$HOME=/local --remap-path-prefix=$PWD=/muse"
    $env:CARGO_TARGET_DIR="$PWD\target\distribuicao"
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "Falha na compilação." }
 }
 $version=(Get-Content Cargo.toml | Select-String '^version = "([^"]+)"').Matches.Groups[1].Value
 $name="MUSE-AI-Interface-$version-Portable"
 $root=Join-Path $PSScriptRoot "dist\$name"
 if(Test-Path $root){throw "Destino já existe. Preserve a pasta com os dados do usuário e escolha uma versão nova."}
 $sum=(Get-FileHash -LiteralPath $BestMindZip).Hash
 if($sum -ne "395032751489545045e1a12466018f899ffd6a4f6e128121b2aa34384d26326a"){throw "Confira o pacote BESTMIND 0.4.0 andreunix e sua soma SHA-256."}
 $engine=Join-Path $root 'BESTMIND-Mini'
 New-Item -ItemType Directory -Path $engine,"$root\data\Notas","$root\Licencas" -Force | Out-Null
 New-Item -ItemType File -Path "$root\portable.flag" | Out-Null
 Copy-Item -LiteralPath 'target\distribuicao\release\muse_nexus.exe' -Destination $root
 Copy-Item -LiteralPath 'PORTABLE.md' -Destination "$root\LEIA-ME.md"
 Copy-Item -Path 'assets\fonts\*OFL.txt' -Destination "$root\Licencas"
 Add-Type -AssemblyName System.IO.Compression.FileSystem
 $archive=[IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $BestMindZip).Path)
 try {
    foreach($file in @('bestmind.exe','LICENSE','THIRD_PARTY_NOTICES.md')){
        [IO.Compression.ZipFileExtensions]::ExtractToFile($archive.GetEntry($file),(Join-Path $engine $file))
    }
 } finally {$archive.Dispose()}
 Copy-Item -Path 'assets\exemplos\*.md' -Destination "$root\data\Notas"
 Copy-Item -LiteralPath 'Nota-exemplo.md' -Destination "$root\data\Notas"
 $zip="$root.zip"
 [IO.Compression.ZipFile]::CreateFromDirectory($root,$zip,[IO.Compression.CompressionLevel]::Optimal,$true)
 Get-FileHash -LiteralPath $zip | Format-List Hash,Path
} finally {Pop-Location}
