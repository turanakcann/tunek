# Sürükle-bırak karşı tarafı: basınca verilen dosyayı sürükler, bırakılanı yazar.
param([string]$Dosya, [string]$Gunluk)
Add-Type -AssemblyName System.Windows.Forms
$f = New-Object Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.TopMost = $true
$f.Location = New-Object Drawing.Point(300, 700); $f.Size = New-Object Drawing.Size(200, 120)
$f.BackColor = 'SteelBlue'; $f.AllowDrop = $true
$f.Add_MouseDown({
    $d = New-Object Windows.Forms.DataObject
    $l = New-Object Collections.Specialized.StringCollection; [void]$l.Add($Dosya); $d.SetFileDropList($l)
    "bitti $($f.DoDragDrop($d, 'Copy, Link, Move'))" | Add-Content -Encoding utf8 $Gunluk
})
$f.Add_DragEnter({ $_.Effect = 'Copy' })
$f.Add_DragDrop({ "geldi $($_.Data.GetData('FileDrop') -join '|') izin=$($_.AllowedEffect)" | Add-Content -Encoding utf8 $Gunluk })
$t = New-Object Windows.Forms.Timer; $t.Interval = 25000; $t.Add_Tick({ $f.Close() }); $t.Start()
"hazir" | Set-Content -Encoding utf8 $Gunluk
[void]$f.ShowDialog()
