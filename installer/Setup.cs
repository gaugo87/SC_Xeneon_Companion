using System;
using System.IO;
using System.IO.Compression;
using System.Diagnostics;
using System.Reflection;
using System.Windows.Forms;
using System.Threading;

[assembly: AssemblyProduct("SC Xeneon Companion Setup")]
[assembly: AssemblyTitle("SC Xeneon Companion Setup")]
internal class Setup {
    const string Name = "SC Xeneon Companion";
    const string Binary = "sc-flight-companion.exe";
    static string VersionText = FileVersionInfo.GetVersionInfo(Assembly.GetExecutingAssembly().Location).ProductVersion;
    static bool French = System.Globalization.CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "fr";
    static string T(string en, string fr) { return French ? fr : en; }

    static void Unpack(string stage) {
        using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("Payload"))
        using (var zip = new ZipArchive(stream, ZipArchiveMode.Read)) {
            foreach (var e in zip.Entries) {
                var file = Path.GetFullPath(Path.Combine(stage, e.FullName));
                if (!file.StartsWith(stage + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase))
                    throw new InvalidDataException();
                if (e.Name.Length == 0) continue;
                Directory.CreateDirectory(Path.GetDirectoryName(file));
                using (var input = e.Open())
                using (var output = new FileStream(file, FileMode.CreateNew, FileAccess.Write)) {
                    input.CopyTo(output);
                    if (output.Length != e.Length) throw new InvalidDataException();
                }
            }
        }
        foreach(var file in new [] {Binary,@"tools\Build.ps1",@"tools\build.py",@"tools\extractor\catalog.py",
                @"tools\Options.ps1",@"tools\Update.ps1",@"licenses\starcitizen-sdk\LICENSE","NOTICE.md",
                @"runtime\python.exe",@"runtime\python314.zip",@"runtime\python314.dll",
                @"runtime\python314._pth",@"runtime\node.exe",@"runtime\LICENSE.txt",
                @"runtime\Lib\site-packages\numpy\__init__.py"})
            if (!File.Exists(Path.Combine(stage,file))) throw new InvalidDataException(file);
        if (FileVersionInfo.GetVersionInfo(Path.Combine(stage,Binary)).ProductVersion != VersionText)
            throw new InvalidDataException("Version mismatch");
    }

    const int LockTimeoutMs = 8000;
    sealed class AppBusyException : IOException {}

    internal static void CloseApp(string exe) {
        bool closing = false;
        foreach (Process proc in Process.GetProcessesByName(Path.GetFileNameWithoutExtension(exe))) {
            using (proc) {
                try {
                    if (proc.HasExited || !String.Equals(proc.MainModule.FileName,exe,StringComparison.OrdinalIgnoreCase)) continue;
                } catch (InvalidOperationException) {
                    if (proc.HasExited) continue;
                    throw;
                }
                closing = true;
                if(new Version(FileVersionInfo.GetVersionInfo(exe).ProductVersion) >= new Version("0.9.1")){
                    // This second process also runs from the folder we need to rename.
                    using (var request = Process.Start(new ProcessStartInfo(exe,"--quit-for-update"){
                        UseShellExecute=false, CreateNoWindow=true, WorkingDirectory=Path.GetTempPath()
                    })) {
                        if (!request.WaitForExit(6000)) throw new AppBusyException();
                    }
                    if(proc.WaitForExit(6000))continue;
                }
                // Windows may report the settings dialog before the control surface.
                for (int attempt=0; attempt<2 && !proc.HasExited; attempt++) {
                    proc.Refresh();
                    if (!proc.CloseMainWindow() || proc.WaitForExit(3500)) break;
                }
                if (!proc.HasExited) throw new AppBusyException();
            }
        }
        // Child processes can still have open handles after the main process exits.
        if (closing) Thread.Sleep(2000);
    }

    static bool IsBusy(Exception error) {
        if (error is AppBusyException || error is UnauthorizedAccessException) return true;
        if (!(error is IOException)) return false;
        int code = error.HResult & 0xffff;
        // Access denied, current directory, sharing/lock violation, mapped file.
        return code == 5 || code == 16 || code == 32 || code == 33 || code == 1224;
    }

    static void MoveWithRetry(string from, string to, int timeoutMs) {
        var timer = Stopwatch.StartNew();
        int delay = 100;
        for (;;) {
            try {
                Directory.Move(from,to);
                return;
            } catch (Exception error) {
                int remaining = timeoutMs - (int)timer.ElapsedMilliseconds;
                if (!IsBusy(error) || remaining <= 0 || !Directory.Exists(from) ||
                    Directory.Exists(to) || File.Exists(to)) throw;
                Thread.Sleep(Math.Min(delay,remaining));
                delay = Math.Min(500,delay * 2);
            }
        }
    }

    internal static void ReplaceApp(string stage, string app, string backup, int timeoutMs) {
        bool upgrade = Directory.Exists(app);
        if (upgrade) MoveWithRetry(app,backup,timeoutMs);
        try {
            MoveWithRetry(stage,app,timeoutMs);
        } catch {
            // Restore the old version before offering a retry or returning an error.
            if (upgrade && !Directory.Exists(app)) MoveWithRetry(backup,app,timeoutMs);
            throw;
        }
    }

    static bool Install(string stage, string app, string exe, bool quiet) {
        var root = Path.GetDirectoryName(app);
        Directory.SetCurrentDirectory(root);
        var backup = Path.Combine(root,"app-backup-"+Guid.NewGuid().ToString("N"));
        for (;;) {
            if (Directory.Exists(app) && (!File.Exists(exe) || (File.GetAttributes(app)&FileAttributes.ReparsePoint)!=0))
                throw new IOException(T("Unexpected installation folder.","Dossier d’installation inattendu."));
            try {
                if (File.Exists(exe)) {
                    CheckGameClosed();
                    var old = new Version(FileVersionInfo.GetVersionInfo(exe).ProductVersion);
                    if (old > new Version(VersionText)) throw new IOException(T("Newer version already installed.","Une version plus récente est installée."));
                    CloseApp(exe);
                    CheckGameClosed();
                }
                ReplaceApp(stage,app,backup,LockTimeoutMs);
                return true;
            } catch (Exception error) {
                if (quiet || !IsBusy(error) || Directory.Exists(backup)) throw;
                var message = T("Windows still blocks access to the application folder. Close the companion and any windows using that folder, then retry.",
                    "Windows bloque encore l’accès au dossier de l’application. Fermez le compagnon et les fenêtres qui utilisent ce dossier, puis réessayez.");
                if (File.Exists(exe))
                    message += "\n\n"+T("You can also cancel and keep the current version.",
                                        "Vous pouvez aussi annuler pour conserver la version actuelle.");
                if (MessageBox.Show(message,Name,MessageBoxButtons.RetryCancel,MessageBoxIcon.Warning)!=DialogResult.Retry) return false;
            }
        }
    }

    static void CheckGameClosed() {
        if (Process.GetProcessesByName("StarCitizen").Length != 0)
            throw new IOException(T("Close Star Citizen before updating.","Fermez Star Citizen avant la mise à jour."));
    }

    static void Shortcut(string exe) {
        dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
        dynamic link = shell.CreateShortcut(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs),Name+".lnk"));
        link.TargetPath = exe;
        link.WorkingDirectory = Path.GetDirectoryName(exe);
        link.Save();
    }

    [STAThread]
    static int Main(string[] args) {
        bool verify = Array.IndexOf(args,"/verify") >= 0;
        bool quiet = Array.IndexOf(args,"/quiet") >= 0 || verify;
        var root = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"SC Flight Companion");
        var app = Path.Combine(root,"app");
        var exe = Path.Combine(app,Binary);
        var stage = Path.Combine(verify ? Path.GetTempPath() : root, "scx-"+Guid.NewGuid().ToString("N"));
        bool ownStage=false;
        try {
            bool first;
            using (var guard = new Mutex(true,@"Local\SCXeneonInstaller",out first)) {
                if (!first) return 2;
                if (!quiet) {
                    var question = T("Install or update SC Xeneon Companion ","Installer ou mettre à jour SC Xeneon Companion ") + VersionText +
                        " ?\n\n" + T("The app will restart. Catalogues and preferences are kept.",
                        "Le compagnon va redémarrer. Les catalogues et les préférences sont conservés.")+
                        "\n\n"+T("Python and the catalogue tools are included for this app only.","Python et les outils de catalogue sont inclus pour cette application uniquement.");
                    if (MessageBox.Show(question,Name,MessageBoxButtons.OKCancel,MessageBoxIcon.Information)!=DialogResult.OK) return 0;
                }
                Directory.CreateDirectory(stage);
                ownStage=true;
                Unpack(stage);
                if (verify) return 0;
                if (!Install(stage,app,exe,quiet)) return 1;
                ownStage=false;
                if (!quiet) {
                    try { Shortcut(exe); }
                    catch { MessageBox.Show(T("Start menu shortcut unavailable.","Raccourci du menu Démarrer indisponible."),Name); }
                    Process.Start(new ProcessStartInfo(exe) {WorkingDirectory=app});
                }
                return 0;
            }
        } catch (Exception e) {
            if (!quiet) MessageBox.Show(e.Message,Name,MessageBoxButtons.OK,MessageBoxIcon.Error);
            return 1;
        } finally {
            // A locked staging folder must not turn cancellation into an unhandled error.
            if (ownStage && Directory.Exists(stage)) {
                try { Directory.Delete(stage,true); }
                catch (IOException) {}
                catch (UnauthorizedAccessException) {}
            }
        }
    }
}
