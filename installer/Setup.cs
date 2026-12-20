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

    static void CloseApp(string exe) {
        foreach (Process proc in Process.GetProcessesByName(Path.GetFileNameWithoutExtension(Binary))) {
            using (proc) {
                if (proc.HasExited || !String.Equals(proc.MainModule.FileName,exe,StringComparison.OrdinalIgnoreCase)) continue;
                if(new Version(FileVersionInfo.GetVersionInfo(exe).ProductVersion) >= new Version("0.9.1")){
                    Process.Start(new ProcessStartInfo(exe,"--quit-for-update"){UseShellExecute=false,CreateNoWindow=true});
                    if(proc.WaitForExit(6000))continue;
                }
                // Windows may report the settings dialog before the control surface.
                for (int attempt=0; attempt<2 && !proc.HasExited; attempt++) {
                    proc.Refresh();
                    if (!proc.CloseMainWindow() || proc.WaitForExit(3500)) break;
                }
                if (!proc.HasExited)
                    throw new IOException(T("Close the companion and try again.","Ferme le compagnon puis réessaie."));
            }
        }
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
                if (Directory.Exists(app) && (!File.Exists(exe) || (File.GetAttributes(app)&FileAttributes.ReparsePoint)!=0))
                    throw new IOException(T("Unexpected installation folder.","Dossier d’installation inattendu."));
                if (File.Exists(exe)) {
                    if (Process.GetProcessesByName("StarCitizen").Length != 0)
                        throw new IOException(T("Close Star Citizen before updating.","Fermez Star Citizen avant la mise à jour."));
                    var old = new Version(FileVersionInfo.GetVersionInfo(exe).ProductVersion);
                    if (old > new Version(VersionText)) throw new IOException(T("Newer version already installed.","Une version plus récente est installée."));
                    CloseApp(exe);
                }
                var backup = Path.Combine(root,"app-backup-"+Guid.NewGuid().ToString("N"));
                if (Directory.Exists(app)) Directory.Move(app,backup);
                try { Directory.Move(stage,app);ownStage=false; }
                catch {
                    if (Directory.Exists(backup) && !Directory.Exists(app)) Directory.Move(backup,app);
                    throw;
                }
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
            if (ownStage && Directory.Exists(stage)) Directory.Delete(stage,true);
        }
    }
}
