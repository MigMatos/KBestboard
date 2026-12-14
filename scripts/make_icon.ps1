param([string]$OutputPath='.build/assets/keycap.ico')
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$absolute=[IO.Path]::GetFullPath((Join-Path (Get-Location) $OutputPath))
New-Item -ItemType Directory -Force -Path (Split-Path $absolute -Parent) | Out-Null
$images=@()
foreach($size in @(16,32,48,64,128,256)){
 $bitmap=New-Object Drawing.Bitmap($size,$size)
 $graphics=[Drawing.Graphics]::FromImage($bitmap)
 $graphics.SmoothingMode=[Drawing.Drawing2D.SmoothingMode]::AntiAlias
 $graphics.ScaleTransform($size/256.0,$size/256.0)
 $graphics.Clear([Drawing.Color]::FromArgb(8,13,20))
 $green=New-Object Drawing.Pen([Drawing.Color]::FromArgb(128,245,200),10)
 $white=New-Object Drawing.Pen([Drawing.Color]::FromArgb(214,255,240),10)
 $fill=New-Object Drawing.SolidBrush([Drawing.Color]::FromArgb(17,33,30))
 $graphics.FillRectangle($fill,55,48,146,136)
 $graphics.DrawRectangle($green,55,48,146,136)
 $graphics.DrawLine($green,55,184,40,208);$graphics.DrawLine($green,40,208,216,208);$graphics.DrawLine($green,216,208,201,184)
 $graphics.DrawLine($white,102,78,102,150);$graphics.DrawLine($white,156,78,113,116);$graphics.DrawLine($white,113,116,156,150)
 $memory=New-Object IO.MemoryStream
 $bitmap.Save($memory,[Drawing.Imaging.ImageFormat]::Png)
 $images+=,@($size,$memory.ToArray())
 $memory.Dispose();$fill.Dispose();$green.Dispose();$white.Dispose();$graphics.Dispose();$bitmap.Dispose()
}
$stream=[IO.File]::Create($absolute);$writer=New-Object IO.BinaryWriter($stream)
try{
 $writer.Write([uint16]0);$writer.Write([uint16]1);$writer.Write([uint16]$images.Count)
 $offset=6+16*$images.Count
 foreach($item in $images){$dimension=if($item[0] -eq 256){0}else{$item[0]};$writer.Write([byte]$dimension);$writer.Write([byte]$dimension);$writer.Write([uint16]0);$writer.Write([uint16]1);$writer.Write([uint16]32);$writer.Write([uint32]$item[1].Length);$writer.Write([uint32]$offset);$offset+=$item[1].Length}
 foreach($item in $images){$writer.Write([byte[]]$item[1])}
}finally{$writer.Dispose();$stream.Dispose()}
