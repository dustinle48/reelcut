# Draws the logo: a play sign with a cut through it. Run it with PowerShell 7
# after changing it, and commit what it writes:
#   reelcut.ico   in reelcut.exe and the installer, seen in Explorer
#   logo.png      for the open window and the taskbar
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

# All places are in hundredths of the width.
function Get-Logo([int] $size) {
    $bitmap = [Drawing.Bitmap]::new($size, $size)
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.SmoothingMode = 'AntiAlias'
    $g.PixelOffsetMode = 'HighQuality'
    $g.ScaleTransform($size / 100, $size / 100)

    $round = 44
    $tile = [Drawing.Drawing2D.GraphicsPath]::new()
    $tile.AddArc(0, 0, $round, $round, 180, 90)
    $tile.AddArc(100 - $round, 0, $round, $round, 270, 90)
    $tile.AddArc(100 - $round, 100 - $round, $round, $round, 0, 90)
    $tile.AddArc(0, 100 - $round, $round, $round, 90, 90)
    $tile.CloseFigure()
    $velvet = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(138, 31, 53))
    $brass = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(240, 192, 102))
    $g.FillPath($velvet, $tile)

    $play = [Drawing.PointF[]] @(
        [Drawing.PointF]::new(29, 20), [Drawing.PointF]::new(83, 50), [Drawing.PointF]::new(29, 80))
    $g.FillPolygon($brass, $play)
    $edge = [Drawing.Pen]::new($brass, 6)
    $edge.LineJoin = 'Round'
    $g.DrawPolygon($edge, $play)

    # At least a pixel and a half, or it disappears in small sizes.
    $cut = [Drawing.Pen]::new($velvet, [Math]::Max(7.5, 150 / $size))
    $g.DrawLine($cut, 62, 5, 38, 95)
    $g.Dispose()

    $stream = [IO.MemoryStream]::new()
    $bitmap.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
    , $stream.ToArray()
}

$sizes = 16, 20, 24, 32, 40, 48, 64, 128, 256
$images = foreach ($size in $sizes) { , (Get-Logo $size) }
[IO.File]::WriteAllBytes("$PSScriptRoot/logo.png", $images[-1])

$ico = [IO.BinaryWriter]::new([IO.File]::Create("$PSScriptRoot/reelcut.ico"))
foreach ($number in 0, 1, $sizes.Count) { $ico.Write([uint16] $number) }
$at = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    # 256 is written as 0.
    $side = [byte] ($sizes[$i] % 256)
    $ico.Write([byte[]] ($side, $side, 0, 0))
    $ico.Write([uint16] 1)
    $ico.Write([uint16] 32)
    $ico.Write([uint32] $images[$i].Length)
    $ico.Write([uint32] $at)
    $at += $images[$i].Length
}
foreach ($image in $images) { $ico.Write([byte[]] $image) }
$ico.Dispose()
