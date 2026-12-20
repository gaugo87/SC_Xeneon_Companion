using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using Microsoft.Win32.SafeHandles;

// Compiled separately with Setup.cs. All paths and processes belong to this test.
internal class UpgradeTests {
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern SafeFileHandle CreateFile(string path, uint access, FileShare share,
        IntPtr security, FileMode mode, uint flags, IntPtr template);

    static SafeFileHandle Hold(string directory) {
        // Open a directory without FILE_SHARE_DELETE so Windows rejects renames.
        var handle = CreateFile(directory,0x80000000,FileShare.ReadWrite,IntPtr.Zero,
                                FileMode.Open,0x02000000,IntPtr.Zero);
        if (handle.IsInvalid) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        return handle;
    }

    static void Check(bool ok, string description) {
        if (!ok) throw new InvalidOperationException(description);
    }

    static void WaitFor(string file) {
        var watch = Stopwatch.StartNew();
        while (!File.Exists(file) && watch.ElapsedMilliseconds < 10000) Thread.Sleep(25);
        Check(File.Exists(file),"Timed out waiting for test companion");
    }

    static void Run(string root, string self) {
        string app = Path.Combine(root,"app"), stage = Path.Combine(root,"stage"), backup = Path.Combine(root,"backup");
        Directory.CreateDirectory(stage);
        File.WriteAllText(Path.Combine(stage,"old"),"old");
        Setup.ReplaceApp(stage,app,backup,200);
        Check(!Directory.Exists(backup) && File.Exists(Path.Combine(app,"old")),"Clean setup");

        string exe = Path.Combine(app,"scx-test-"+Guid.NewGuid().ToString("N")+".exe");
        File.Copy(self,exe);
        using (var running = Process.Start(new ProcessStartInfo(exe,"--wait"){
            UseShellExecute=false, CreateNoWindow=true, WorkingDirectory=app
        })) {
            WaitFor(Path.Combine(app,"ready"));
            var watch = Stopwatch.StartNew();
            Setup.CloseApp(exe);
            Check(running.HasExited && running.ExitCode == 0 && File.Exists(Path.Combine(app,"done")),
                  "Setup must wait for the companion and its shutdown helper");
            Check(watch.ElapsedMilliseconds >= 2000,"Missing shutdown grace period");
        }

        Directory.CreateDirectory(stage);
        File.WriteAllText(Path.Combine(stage,"new"),"new");
        foreach (var locked in new [] {app,stage}) {
            using (Hold(locked)) {
                var elapsed = Stopwatch.StartNew();
                try {
                    Setup.ReplaceApp(stage,app,backup,200);
                    throw new InvalidOperationException("The locked folder was moved");
                } catch (IOException) {
                } catch (UnauthorizedAccessException) {}
                Check(elapsed.ElapsedMilliseconds >= 200,"A busy folder was not retried");
                Check(File.Exists(Path.Combine(app,"old")) && File.Exists(Path.Combine(stage,"new"))
                      && !Directory.Exists(backup),"The old app must be in place before retry or cancellation");
            }
        }

        using (var handle = Hold(app)) {
            var release = new Thread(() => { Thread.Sleep(500); handle.Dispose(); });
            release.Start();
            Setup.ReplaceApp(stage,app,backup,4000);
            release.Join();
        }
        Check(File.Exists(Path.Combine(backup,"old")) && File.Exists(Path.Combine(app,"new"))
              && !Directory.Exists(stage),"Automatic recovery after a transient lock");
    }

    static int Main(string[] args) {
        string self = Assembly.GetExecutingAssembly().Location;
        if (args.Length != 0) {
            string dir = Path.GetDirectoryName(self);
            if (args[0] == "--wait") {
                File.WriteAllText(Path.Combine(dir,"ready"),"");
                WaitFor(Path.Combine(dir,"quit"));
            } else if (args[0] == "--quit-for-update") {
                File.WriteAllText(Path.Combine(dir,"quit"),"");
                Thread.Sleep(250);
                File.WriteAllText(Path.Combine(dir,"done"),"");
            } else return 1;
            return 0;
        }
        string root = Path.Combine(Path.GetTempPath(),"scx-upgrade-test-"+Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(root);
        try {
            Run(root,self);
            Console.WriteLine("Setup passed clean install, shutdown, persistent lock, rollback and automatic retry.");
            return 0;
        } catch (Exception e) {
            Console.Error.WriteLine(e);
            return 1;
        } finally {
            Directory.Delete(root,true);
        }
    }
}
