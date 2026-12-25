// VoltCare v3.0 — Security (Defender/Firewall), Windows Repair, Restore Points & Toolbox
// Author: YounesBDz (https://github.com/YounesBDz)
// Repository: https://github.com/YounesBDz/voltcare
// License: MIT

use crate::core::{run_hidden, run_powershell};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityStatus {
    pub defender_enabled: bool,
    pub realtime_protection: bool,
    pub signature_age_days: i64,
    pub quick_scan_age_days: i64,
    pub firewall_domain: bool,
    pub firewall_private: bool,
    pub firewall_public: bool,
    pub windows_update_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkDiagResult {
    pub target: String,
    pub label: String,
    pub avg_ms: f64,
    pub jitter_ms: f64,
    pub loss_pct: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestorePointInfo {
    pub sequence_number: u32,
    pub description: String,
    pub created_at: String,
}

pub fn get_security_status() -> SecurityStatus {
    let ps = r#"
$ErrorActionPreference='SilentlyContinue'
$mp = Get-MpComputerStatus
$fw = Get-NetFirewallProfile
$wu = (Get-Service wuauserv).Status
[PSCustomObject]@{
  av = [bool]$mp.AntivirusEnabled
  rtp = [bool]$mp.RealTimeProtectionEnabled
  sigAge = if ($null -ne $mp.AntivirusSignatureAge) { [int]$mp.AntivirusSignatureAge } else { -1 }
  scanAge = if ($null -ne $mp.QuickScanAge) { [int]$mp.QuickScanAge } else { -1 }
  fwDom = [bool](($fw | Where-Object Name -eq 'Domain').Enabled)
  fwPri = [bool](($fw | Where-Object Name -eq 'Private').Enabled)
  fwPub = [bool](($fw | Where-Object Name -eq 'Public').Enabled)
  wu = "$wu"
} | ConvertTo-Json -Compress
"#;
    let v: serde_json::Value = run_powershell(ps)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));

    SecurityStatus {
        defender_enabled: v["av"].as_bool().unwrap_or(false),
        realtime_protection: v["rtp"].as_bool().unwrap_or(false),
        signature_age_days: v["sigAge"].as_i64().unwrap_or(-1),
        quick_scan_age_days: v["scanAge"].as_i64().unwrap_or(-1),
        firewall_domain: v["fwDom"].as_bool().unwrap_or(false),
        firewall_private: v["fwPri"].as_bool().unwrap_or(false),
        firewall_public: v["fwPub"].as_bool().unwrap_or(false),
        windows_update_status: v["wu"].as_str().unwrap_or("Unknown").to_string(),
    }
}

pub fn run_defender_action(action: &str) -> Result<String, String> {
    match action {
        "quick_scan" => {
            run_powershell("Start-MpScan -ScanType QuickScan")?;
            Ok("Microsoft Defender Quick Scan completed.".into())
        }
        "full_scan" => {
            run_powershell("Start-Process powershell -ArgumentList '-NoProfile -Command Start-MpScan -ScanType FullScan' -WindowStyle Minimized")?;
            Ok("Started Microsoft Defender Full Scan in the background.".into())
        }
        "update_signatures" => {
            run_powershell("Update-MpSignature")?;
            Ok("Microsoft Defender virus definitions updated.".into())
        }
        _ => Err(format!("Unknown Defender action: {action}")),
    }
}

pub fn run_network_diagnostics() -> Vec<NetworkDiagResult> {
    let ps = r#"
$ErrorActionPreference='SilentlyContinue'
$gw = (Get-NetIPConfiguration | Where-Object { $_.IPv4DefaultGateway -ne $null } | Select-Object -First 1).IPv4DefaultGateway.NextHop
$targets = @()
if ($gw) { $targets += [PSCustomObject]@{ label='Router Gateway'; ip=$gw } }
$targets += [PSCustomObject]@{ label='Cloudflare DNS'; ip='1.1.1.1' }
$targets += [PSCustomObject]@{ label='Google DNS'; ip='8.8.8.8' }
$res = @()
foreach ($t in $targets) {
  $p = Test-Connection -ComputerName $t.ip -Count 4 -EA SilentlyContinue
  if ($p) {
    $times = @($p | ForEach-Object { $_.ResponseTime })
    $avg = ($times | Measure-Object -Average).Average
    $min = ($times | Measure-Object -Minimum).Minimum
    $max = ($times | Measure-Object -Maximum).Maximum
    $loss = [int]((4 - $times.Count) * 25)
    $res += [PSCustomObject]@{ target=$t.ip; label=$t.label; avg_ms=[math]::Round($avg,1); jitter_ms=[math]::Round(($max-$min),1); loss_pct=$loss }
  } else {
    $res += [PSCustomObject]@{ target=$t.ip; label=$t.label; avg_ms=0; jitter_ms=0; loss_pct=100 }
  }
}
$res | ConvertTo-Json -Compress
"#;
    let Ok(raw) = run_powershell(ps) else {
        return Vec::new();
    };
    if let Ok(arr) = serde_json::from_str::<Vec<NetworkDiagResult>>(&raw) {
        return arr;
    }
    if let Ok(one) = serde_json::from_str::<NetworkDiagResult>(&raw) {
        return vec![one];
    }
    Vec::new()
}

pub fn run_repair_action(action: &str, is_admin: bool) -> Result<String, String> {
    match action {
        "repair_taskbar" => {
            run_powershell("Stop-Process -Name explorer -Force -EA SilentlyContinue; Start-Sleep -Milliseconds 400; Start-Process explorer.exe")?;
            Ok("Restarted Windows Explorer & refreshed Taskbar cleanly.".into())
        }
        "flush_dns" => {
            let out = run_hidden("ipconfig.exe", &["/flushdns"])?;
            Ok(if out.is_empty() {
                "DNS resolver cache flushed.".into()
            } else {
                out
            })
        }
        "check_health" => {
            if !is_admin {
                return Err(
                    "Administrator privileges are required to run DISM /CheckHealth.".into(),
                );
            }
            let out = run_hidden("DISM.exe", &["/Online", "/Cleanup-Image", "/CheckHealth"])?;
            Ok(out)
        }
        "sfc_scan" => {
            if !is_admin {
                return Err("Administrator privileges are required to run SFC /scannow.".into());
            }
            run_powershell("Start-Process cmd.exe -ArgumentList '/K sfc /scannow'")?;
            Ok("Launched System File Checker (sfc /scannow) in an elevated console window.".into())
        }
        "reset_winsock" => {
            if !is_admin {
                return Err("Administrator privileges are required to reset Winsock.".into());
            }
            let out = run_hidden("netsh.exe", &["winsock", "reset"])?;
            Ok(out)
        }
        _ => Err(format!("Unknown repair action: {action}")),
    }
}

pub fn list_restore_points() -> Vec<RestorePointInfo> {
    let ps = r#"
$ErrorActionPreference='SilentlyContinue'
$pts = @(Get-ComputerRestorePoint | Select-Object -Last 10 | ForEach-Object {
  [PSCustomObject]@{
    sequence_number = [int]$_.SequenceNumber
    description = "$($_.Description)"
    created_at = "$($_.CreationTime)"
  }
})
$pts | ConvertTo-Json -Compress
"#;
    let Ok(raw) = run_powershell(ps) else {
        return Vec::new();
    };
    if let Ok(arr) = serde_json::from_str::<Vec<RestorePointInfo>>(&raw) {
        return arr;
    }
    if let Ok(one) = serde_json::from_str::<RestorePointInfo>(&raw) {
        return vec![one];
    }
    Vec::new()
}

pub fn create_restore_point(description: &str, is_admin: bool) -> Result<String, String> {
    if !is_admin {
        return Err(
            "Administrator privileges are required to create a Windows System Restore Point."
                .into(),
        );
    }
    let clean = description.replace('\'', "");
    let label = if clean.trim().is_empty() {
        "VoltCare Manual Restore Point"
    } else {
        clean.trim()
    };
    let ps =
        format!("Checkpoint-Computer -Description '{label}' -RestorePointType 'MODIFY_SETTINGS'");
    run_powershell(&ps)?;
    Ok(format!("Created System Restore Point: '{label}'."))
}

pub fn launch_windows_tool(tool: &str) -> Result<String, String> {
    let (target, label) = match tool {
        "windows_security" => ("windowsdefender://", "Windows Security"),
        "windows_update" => ("ms-settings:windowsupdate", "Windows Update"),
        "storage_sense" => ("ms-settings:storagesense", "Storage Sense"),
        "default_apps" => ("ms-settings:defaultapps", "Default Apps"),
        "notifications" => ("ms-settings:notifications", "Notifications & Pop-ups"),
        "snipping_tool" => ("ms-screenclip:", "Snipping Tool / Screenshot"),
        "screen_recorder" => ("ms-screenclip:", "Snipping Tool Screen Recorder"),
        "sound_recorder" => ("ms-soundrecorder:", "Windows Sound Recorder"),
        "weather" => ("bingweather:", "Windows Weather"),
        "calculator" => ("calc.exe", "Calculator"),
        "notepad" => ("notepad.exe", "Notepad"),
        "taskmgr" => ("taskmgr.exe", "Task Manager"),
        "resmon" => ("resmon.exe", "Resource Monitor"),
        "cleanmgr" => ("cleanmgr.exe", "Disk Cleanup"),
        "services" => ("services.msc", "Windows Services"),
        "eventvwr" => ("eventvwr.msc", "Event Viewer"),
        "devmgmt" => ("devmgmt.msc", "Device Manager"),
        "control" => ("control.exe", "Control Panel"),
        _ => return Err(format!("Unknown Windows tool: {tool}")),
    };
    run_hidden("cmd.exe", &["/C", "start", "", target])?;
    Ok(format!("Opened {label}."))
}

pub fn run_offline_ocr_clipboard() -> Result<String, String> {
    let ps = r#"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Runtime.WindowsRuntime
if (-not [System.Windows.Forms.Clipboard]::ContainsImage()) {
  Write-Error "Clipboard does not contain an image. Take a screenshot first (Win+Shift+S)."
  exit 1
}
$img = [System.Windows.Forms.Clipboard]::GetImage()
$tmp = Join-Path $env:TEMP "voltcare_ocr_clip.png"
$img.Save($tmp, [System.Drawing.Imaging.ImageFormat]::Png)
$null = [Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]
$null = [Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
$null = [Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
Function Await($WinRtTask, $ResultType) {
  $asTask = $asTaskGeneric.MakeGenericMethod($ResultType)
  $netTask = $asTask.Invoke($null, @($WinRtTask))
  $netTask.Wait(-1) | Out-Null
  $netTask.Result
}
$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($tmp)) ([Windows.Storage.StorageFile])
$stream = Await ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
$decoder = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
$bitmap = Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
$engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
$ocr = Await ($engine.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult])
Remove-Item $tmp -Force -EA SilentlyContinue
Write-Output $ocr.Text
"#;
    let text = run_powershell(ps)?;
    if text.trim().is_empty() {
        Ok("(No text detected in clipboard image)".into())
    } else {
        Ok(text)
    }
}
