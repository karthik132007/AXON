#Requires -Version 7.3
$ErrorActionPreference = 'Stop'
# Shell UI Automation providers can block inside FindAll or SetValue, outside
# the polling deadline. Enumerate native handles and bound cross-process sends.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;

namespace AxonSmoke {
    public static class Picker {
        delegate bool Visit(IntPtr hwnd, IntPtr data);
        const string User = "user32.dll";
        [DllImport(User)] static extern bool EnumWindows(Visit callback, IntPtr data);
        [DllImport(User)] static extern bool EnumChildWindows(IntPtr parent, Visit callback, IntPtr data);
        [DllImport(User)] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out int pid);
        [DllImport(User)] static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport(User)] static extern bool IsWindowEnabled(IntPtr hwnd);
        [DllImport(User)] static extern int GetDlgCtrlID(IntPtr hwnd);
        [DllImport(User)] static extern IntPtr GetParent(IntPtr hwnd);
        [DllImport(User, CharSet=CharSet.Unicode)]
        static extern int GetClassName(IntPtr hwnd, StringBuilder name, int length);
        [DllImport(User, CharSet=CharSet.Unicode)]
        static extern IntPtr SendMessageTimeout(IntPtr hwnd, uint msg, IntPtr w,
            [In, Out] StringBuilder text, uint flags, uint timeout, out IntPtr result);
        [DllImport(User)] static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);

        static bool Owned(IntPtr hwnd, int pid) {
            return GetWindowThreadProcessId(hwnd, out int owner) != 0 && owner == pid &&
                IsWindowVisible(hwnd);
        }

        static string ClassName(IntPtr hwnd) {
            var name = new StringBuilder(64);
            GetClassName(hwnd, name, name.Capacity);
            return name.ToString();
        }

        // The filename Edit may be nested inside a ComboBoxEx with ID 1148.
        static bool NameField(IntPtr hwnd, IntPtr dialog) {
            for (int depth = 0; depth < 4 && hwnd != IntPtr.Zero && hwnd != dialog; depth++) {
                int id = GetDlgCtrlID(hwnd);
                if (id == 1148 || id == 1152) return true;
                hwnd = GetParent(hwnd);
            }
            return false;
        }

        public static bool Submit(int pid, string label, string path) {
            IntPtr edit = IntPtr.Zero, button = IntPtr.Zero;
            EnumWindows((dialog, _) => {
                if (!Owned(dialog, pid) || ClassName(dialog) != "#32770") return true;
                edit = button = IntPtr.Zero;
                EnumChildWindows(dialog, (child, data) => {
                    if (!Owned(child, pid)) return true;
                    if (ClassName(child) == "Edit" && IsWindowEnabled(child) && NameField(child, dialog))
                        edit = child;
                    if (GetDlgCtrlID(child) == 1 && ClassName(child) == "Button") {
                        var caption = new StringBuilder(64);
                        // WM_GETTEXT, SMTO_ABORTIFHUNG
                        if (SendMessageTimeout(child, 0xD, caption.Capacity, caption, 2, 500, out var count) != IntPtr.Zero &&
                            caption.ToString().Replace("&", "") == label)
                            button = child;
                    }
                    return true;
                }, IntPtr.Zero);
                return edit == IntPtr.Zero || button == IntPtr.Zero;
            }, IntPtr.Zero);
            if (!Owned(edit, pid) || !Owned(button, pid)) return false;
            // WM_SETTEXT and BM_CLICK target only this AXON dialog.
            if (SendMessageTimeout(edit, 0xC, 0, new StringBuilder(path), 2, 2000, out var result) == IntPtr.Zero ||
                result == IntPtr.Zero)
                throw new InvalidOperationException("Could not set " + label + " path");
            return Owned(button, pid) && IsWindowEnabled(button) && PostMessageW(button, 0xF5, 0, 0);
        }
    }
}
'@
cargo build --locked --features ui-smoke
if ($LASTEXITCODE) { throw 'Smoke build failed' }
$work = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ("axon-picker-" + [guid]::NewGuid()))
$dir = New-Item -ItemType Directory -Path "$work/chooser"
$file = Join-Path $dir.FullName 'README.md'
Set-Content -LiteralPath $file -Value '# Chooser check'
# Harper can inherit the redirected stderr pipe when README.md opens and
# keep it open after AXON exits. The writing smoke tests Harper separately.
New-Item -ItemType Directory -Path "$work/settings" | Out-Null
Set-Content -LiteralPath "$work/settings/settings.toml" -Value 'harper = false'
$launch = [Diagnostics.ProcessStartInfo]::new((Resolve-Path 'target/debug/axon.exe').Path)
$launch.UseShellExecute = $false
$launch.RedirectStandardError = $true
$launch.ArgumentList.Add($work.FullName)
$launch.Environment['AXON_HOME'] = "$work/settings"
$launch.Environment['AXON_PROJECT_TEST'] = '1'
$launch.Environment['AXON_CHOOSER_DIR'] = $dir.FullName
$app = [Diagnostics.Process]::Start($launch)
$errors = $app.StandardError.ReadToEndAsync()
try {
    foreach ($target in $dir.FullName, $file) {
        $label = if ($target -eq $file) { 'Open File' } else { 'Open Folder' }
        Write-Host "Waiting for $label in AXON process $($app.Id)"
        $timer = [Diagnostics.Stopwatch]::StartNew()
        do {
            if ($app.HasExited) { throw "AXON exited before $label" }
            if ($timer.Elapsed.TotalSeconds -gt 20) { throw "Timed out submitting $label" }
            Start-Sleep -Milliseconds 100
        } until ([AxonSmoke.Picker]::Submit($app.Id, $label, $target))
        Write-Host "Submitted $label"
    }
    if (!$app.WaitForExit(15000)) { throw 'AXON did not exit after Open File' }
    if (!$errors.Wait(5000)) { throw 'Timed out draining AXON stderr' }
    if ($app.ExitCode -ne 0 -or !$errors.Result.Contains('AXON CHOOSER PASS')) {
        throw "Chooser failed with exit code $($app.ExitCode)"
    }
} finally {
    if (!$app.HasExited) {
        $app.Kill()
        if (!$app.WaitForExit(5000)) { Write-Warning 'AXON did not stop' }
    }
    if ($errors.Wait(2000)) { $errors.Result }
    $app.Dispose()
}
