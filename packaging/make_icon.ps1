# Generates a multi-resolution Windows .ico (16, 32, 48, 256) matching the official
# 9router favicon (assets/favicon.svg): rounded square (rx=6/32) with #e56a4a -> #c24a2f
# diagonal gradient and bold white "9".
param(
    [string]$OutputPath = "packaging/app.ico"
)

Add-Type -AssemblyName System.Drawing

function New-RoundedRectPath {
    param(
        [float]$X,
        [float]$Y,
        [float]$Width,
        [float]$Height,
        [float]$Radius
    )
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $Radius * 2.0
    $path.AddArc($X, $Y, $d, $d, 180, 90)
    $path.AddArc($X + $Width - $d, $Y, $d, $d, 270, 90)
    $path.AddArc($X + $Width - $d, $Y + $Height - $d, $d, $d, 0, 90)
    $path.AddArc($X, $Y + $Height - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    return $path
}

$sizes = @(16, 32, 48, 256)
$pngStreams = @()

foreach ($size in $sizes) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
    $g.Clear([System.Drawing.Color]::Transparent)

    $rx = [float]($size * (6.0 / 32.0))
    $rectPath = New-RoundedRectPath -X 0 -Y 0 -Width $size -Height $size -Radius $rx

    $startPoint = New-Object System.Drawing.PointF(0, 0)
    $endPoint = New-Object System.Drawing.PointF($size, $size)
    $topColor = [System.Drawing.Color]::FromArgb(255, 229, 106, 74)   # #e56a4a
    $botColor = [System.Drawing.Color]::FromArgb(255, 194, 74, 47)    # #c24a2f
    $gradBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($startPoint, $endPoint, $topColor, $botColor)
    $g.FillPath($gradBrush, $rectPath)

    # Centered bold white "9" matching favicon.svg (font-size 20 on viewBox 32x32)
    $fontSize = [float]($size * (20.0 / 32.0))
    $font = New-Object System.Drawing.Font("Segoe UI", $fontSize, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
    $textBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::White)
    $sf = New-Object System.Drawing.StringFormat
    $sf.Alignment = [System.Drawing.StringAlignment]::Center
    $sf.LineAlignment = [System.Drawing.StringAlignment]::Center
    $textRect = New-Object System.Drawing.RectangleF(0, 0, $size, $size)
    $g.DrawString("9", $font, $textBrush, $textRect, $sf)

    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $pngStreams += ,$ms.ToArray()

    $sf.Dispose()
    $textBrush.Dispose()
    $font.Dispose()
    $gradBrush.Dispose()
    $rectPath.Dispose()
    $g.Dispose()
    $bmp.Dispose()
}

# Write ICO header + directory entries + PNG payloads (supported on Windows Vista+)
$outDir = Split-Path -Parent $OutputPath
if ($outDir -and -not (Test-Path $outDir)) {
    New-Item -ItemType Directory -Path $outDir | Out-Null
}

$fs = [System.IO.File]::Open($OutputPath, [System.IO.FileMode]::Create)
$bw = New-Object System.IO.BinaryWriter($fs)

# ICONDIR: reserved(2), type(2)=1, count(2)
$bw.Write([uint16]0)
$bw.Write([uint16]1)
$bw.Write([uint16]$sizes.Count)

$offset = 6 + (16 * $sizes.Count)
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $sz = $sizes[$i]
    $data = $pngStreams[$i]
    $dim = if ($sz -ge 256) { [byte]0 } else { [byte]$sz }
    $bw.Write($dim)              # width
    $bw.Write($dim)              # height
    $bw.Write([byte]0)           # color count
    $bw.Write([byte]0)           # reserved
    $bw.Write([uint16]1)         # planes
    $bw.Write([uint16]32)        # bit count
    $bw.Write([uint32]$data.Length)
    $bw.Write([uint32]$offset)
    $offset += $data.Length
}

foreach ($data in $pngStreams) {
    $bw.Write($data)
}

$bw.Flush()
$bw.Close()
$fs.Close()
Write-Host "Generated $OutputPath"
