param([switch]$Release, [switch]$Offline, [string]$TargetDirectory='target', [string]$OutputDirectory='dist\KBestboard-1.2.1')
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
Set-Location -LiteralPath $root
$localCargo=Join-Path $root '.build\cargo'
if(Test-Path -LiteralPath $localCargo){$env:CARGO_HOME=$localCargo}
$sdk='C:\Program Files (x86)\Windows Kits\10\bin'
$fxc=Get-ChildItem -Path "$sdk\*\x64\fxc.exe" -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -First 1
$shaderNeedsBuild=!(Test-Path -LiteralPath 'assets\downsample.cso')
if(!$shaderNeedsBuild){$shaderNeedsBuild=(Get-Item -LiteralPath 'assets\downsample.hlsl').LastWriteTimeUtc -gt (Get-Item -LiteralPath 'assets\downsample.cso').LastWriteTimeUtc}
if($shaderNeedsBuild -and !$fxc){throw 'Windows SDK fxc.exe is required to compile the shader'}
if($fxc -and $shaderNeedsBuild){& $fxc.FullName /nologo /T cs_5_0 /E main /O3 /Fo assets\downsample.cso assets\downsample.hlsl;if($LASTEXITCODE -ne 0){throw 'Shader compilation failed'}}
& (Join-Path $PSScriptRoot 'make_icon.ps1')
$cargoArgs=@('build','--workspace','--locked')
$cargoArgs+=@('--target-dir',$TargetDirectory)
if($Release){$cargoArgs+='--release'}
if($Offline){$cargoArgs+='--offline'}
$previousEncodedFlags=$env:CARGO_ENCODED_RUSTFLAGS
$rustFlags=@()
if($previousEncodedFlags){$rustFlags+=$previousEncodedFlags.Split([char]31)}elseif($env:RUSTFLAGS){$rustFlags+=$env:RUSTFLAGS -split '\s+'}
$rustFlags+="--remap-path-prefix=$root=."
$cargoHome=if($env:CARGO_HOME){$env:CARGO_HOME}else{Join-Path $env:USERPROFILE '.cargo'}
$rustFlags+="--remap-path-prefix=$cargoHome=cargo-registry"
$env:CARGO_ENCODED_RUSTFLAGS=$rustFlags -join [char]31
try { & cargo @cargoArgs; if($LASTEXITCODE -ne 0){throw 'Rust build failed'} }
finally { $env:CARGO_ENCODED_RUSTFLAGS=$previousEncodedFlags }
$dist=Join-Path $root $OutputDirectory
New-Item -ItemType Directory -Force -Path $dist | Out-Null
$framework='C:\Windows\Microsoft.NET\Framework64\v4.0.30319'
$csc=Join-Path $framework 'csc.exe'
$refs=@('System.dll','System.Core.dll','System.Xaml.dll','System.Web.Extensions.dll','System.Drawing.dll','System.Windows.Forms.dll') | ForEach-Object { '/reference:'+(Join-Path $framework $_) }
$refs+=@('PresentationCore.dll','PresentationFramework.dll','WindowsBase.dll') | ForEach-Object { '/reference:'+(Join-Path "$framework\WPF" $_) }
$sources=Get-ChildItem -LiteralPath (Join-Path $root 'editor') -Filter '*.cs' | Select-Object -ExpandProperty FullName
$localeResources=Get-ChildItem -LiteralPath (Join-Path $root 'locales') -Filter '*.json' | ForEach-Object { '/resource:'+ $_.FullName +',locale.'+$_.Name }
$previousLib=$env:LIB
$env:LIB=''
& $csc /nologo /target:winexe /platform:x64 /optimize+ /utf8output /codepage:65001 "/out:$dist\KBestboard.exe" '/resource:editor\Theme.xaml,Theme.xaml' '/win32icon:.build\assets\keycap.ico' @localeResources @refs @sources
$env:LIB=$previousLib
if($LASTEXITCODE -ne 0){throw 'Editor build failed'}
$profile=if($Release){'release'}else{'debug'}
Copy-Item -LiteralPath "$TargetDirectory\$profile\kbestboard-host.exe" -Destination $dist -Force
Copy-Item -LiteralPath "$TargetDirectory\$profile\kbestboard-claude.exe" -Destination $dist -Force
Copy-Item -LiteralPath '.build\assets\keycap.ico' -Destination (Join-Path $dist 'KBestboard.ico') -Force
New-Item -ItemType Directory -Force -Path (Join-Path $dist 'assets') | Out-Null
Copy-Item -LiteralPath 'assets/keycap.svg' -Destination (Join-Path $dist 'assets/keycap.svg') -Force
Copy-Item -LiteralPath 'examples','docs' -Destination $dist -Recurse -Force
if(Test-Path -LiteralPath 'README.md'){Copy-Item -LiteralPath 'README.md' -Destination $dist -Force}
Copy-Item -LiteralPath 'CREDITS.md','AGENTS.md' -Destination $dist -Force
if(Test-Path -LiteralPath 'LICENSE'){Copy-Item -LiteralPath 'LICENSE' -Destination $dist -Force}
Write-Output "Portable: $dist"
