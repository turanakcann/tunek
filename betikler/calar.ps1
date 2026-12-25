# Deneme için sessiz bir parçayı Windows'un ortam denetimlerine bildirir.
# Önce açık olan başka oynatıcıların sayısını, sonra durum değişikliklerini yazar.
param([string]$Wav, [string]$Cover, [int]$Seconds = 40, [string]$Title = 'Sessiz deneme')
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$as = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
function Wait-Op($op, $type) { $t = $as.MakeGenericMethod($type).Invoke($null, @($op)); $t.Wait(); $t.Result }
[void][Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
[void][Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
[void][Windows.Media.Playback.MediaPlayer, Windows.Media, ContentType = WindowsRuntime]
[void][Windows.Media.Core.MediaSource, Windows.Media, ContentType = WindowsRuntime]
$m = Wait-Op ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
[Console]::Out.WriteLine("baska $(@($m.GetSessions()).Count)")
$w = Wait-Op ([Windows.Storage.StorageFile]::GetFileFromPathAsync($Wav)) ([Windows.Storage.StorageFile])
$c = Wait-Op ([Windows.Storage.StorageFile]::GetFileFromPathAsync($Cover)) ([Windows.Storage.StorageFile])
$item = [Windows.Media.Playback.MediaPlaybackItem]::new([Windows.Media.Core.MediaSource]::CreateFromStorageFile($w))
$d = $item.GetDisplayProperties()
$d.Type = 'Music'
$d.MusicProperties.Title = $Title
$d.MusicProperties.Artist = "T$([char]0xFC)nek"
$d.Thumbnail = [Windows.Storage.Streams.RandomAccessStreamReference, Windows.Storage.Streams, ContentType = WindowsRuntime]::CreateFromFile($c)
$item.ApplyDisplayProperties($d)
$p = [Windows.Media.Playback.MediaPlayer]::new()
$p.Source = $item
$p.Play()
$end = (Get-Date).AddSeconds($Seconds)
while ((Get-Date) -lt $end) {
    $s = $p.PlaybackSession
    [Console]::Out.WriteLine("$($s.PlaybackState) $([int]$s.Position.TotalSeconds)")
    Start-Sleep -Milliseconds 150
}
