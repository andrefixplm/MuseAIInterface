param([switch]$SkipPortable)
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    if (!$SkipPortable) { & "$PSScriptRoot\portable.ps1" }
    $version=(Get-Content Cargo.toml | Select-String '^version = "([^"]+)"').Matches.Groups[1].Value
    $bundle="dist\MUSE-AI-Interface-$version-Portable"
    $iscc=@("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe","${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") | Where-Object {Test-Path -LiteralPath $_} | Select-Object -First 1
    if(!$iscc){throw 'Instale o Inno Setup 6 com o idioma Português do Brasil.'}
    if((Get-FileHash "$bundle\muse_nexus.exe").Hash -ne (Get-FileHash "target\distribuicao\release\muse_nexus.exe").Hash){throw 'O pacote não corresponde ao build.'}
    & $iscc /Qp "/DVersion=$version" "$PSScriptRoot\muse.iss"
    if ($LASTEXITCODE -ne 0) {throw 'Falha ao criar o instalador.'}
    Get-FileHash -LiteralPath "dist\MUSE-AI-Interface-$version-Setup-x64.exe" | Format-List Hash,Path
} finally { Pop-Location }
