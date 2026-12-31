using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;

[assembly: AssemblyTitle("AXON Setup")]
[assembly: AssemblyProduct("AXON")]

sealed class Setup : Form {
    static readonly Color Mint = Color.FromArgb(104, 225, 192);
    static readonly Color Muted = Color.FromArgb(190, 196, 208);
    static readonly string Home = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "AXON");
    static readonly string Runtime = Path.Combine(Home, "runtime-313");
    static readonly string App = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), @"AXON\bin\axon.exe");
    const string ProductCode = "{BA2644E4-F551-4675-95C6-9226EF75294C}";
    static bool updating;
    static int updateResult = 1;
    readonly CheckBox start, desktop;
    readonly Button install;
    readonly Label status;
    readonly ProgressBar progress;
    bool busy, done;

    [STAThread]
    static int Main(string[] args) {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        updating = args.Length == 1 && args[0] == "--update";
        using (var form = new Setup()) {
#if PREVIEW
            if (args.Length == 2 && args[0] == "--preview") {
                form.Opacity = 0;
                form.ShowInTaskbar = false;
                form.Show();
                form.Update();
                using (var image = new Bitmap(form.Width, form.Height)) {
                    form.DrawToBitmap(image, new Rectangle(Point.Empty, form.Size));
                    image.Save(args[1], System.Drawing.Imaging.ImageFormat.Png);
                }
                return 0;
            }
#endif
            Application.Run(form);
        }
        return updating ? updateResult : 0;
    }

    [DllImport("msi.dll", CharSet = CharSet.Unicode)]
    static extern uint MsiGetProductInfo(string productCode, string property, StringBuilder value, ref uint size);

    static void VerifyUpgrade() {
        var buffer = new StringBuilder(64);
        uint size = (uint)buffer.Capacity;
        Version installed, candidate;
        var fileVersion = FileVersionInfo.GetVersionInfo(Assembly.GetExecutingAssembly().Location).FileVersion;
        if (MsiGetProductInfo(ProductCode, "VersionString", buffer, ref size) != 0 ||
            !Version.TryParse(buffer.ToString(), out installed) || !Version.TryParse(fileVersion, out candidate))
            throw new Exception("Windows Installer could not verify the installed AXON version.");
        var productVersion = new Version(candidate.Major, candidate.Minor, candidate.Build);
        if (productVersion.CompareTo(installed) <= 0)
            throw new Exception("Windows Setup requires an update newer than the installed AXON version.");
    }

    Label Line(string text, int x, int y, int width, int height, float size, Color color, bool bold = false) {
        var label = new Label { Text = text, ForeColor = color, Font = new Font("Segoe UI", size, bold ? FontStyle.Bold : FontStyle.Regular) };
        label.SetBounds(x, y, width, height);
        Controls.Add(label);
        return label;
    }

    CheckBox Option(string text, int x, bool selected) {
        var box = new CheckBox { Text = text, Checked = selected, AutoSize = true, Left = x, Top = 292 };
        Controls.Add(box);
        return box;
    }

    Setup() {
        Text = "AXON Setup";
        Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        Font = new Font("Segoe UI", 10);
        BackColor = Color.FromArgb(24, 26, 33);
        ForeColor = Color.White;
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MaximizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        ClientSize = new Size(594, 478);
        Controls.Add(new PictureBox { Image = Icon.ToBitmap(), Left = 32, Top = 29, Width = 36, Height = 36 });
        Line("AXON    /    WINDOWS  x64", 80, 35, 450, 24, 10, Mint, true);
        Line("Set up your notebook workspace", 28, 79, 550, 48, 21, ForeColor, true);
        Line("Install AXON for all users in " + Path.GetDirectoryName(Path.GetDirectoryName(App)) +
             ". Windows will ask for administrator approval.", 32, 138, 527, 51, 10.5f, Muted);
        Line("Install downloads Python 3.13, CPU PyTorch, Pyrefly and notebook packages for your account. Allow several GB of free space.", 32, 194, 527, 58, 10.5f, Muted);
        Line("SHORTCUTS FOR ALL USERS", 32, 263, 500, 22, 9, Mint, true);
        start = Option("&Start menu", 32, true);
        desktop = Option("&Desktop", 220, false);
        progress = new ProgressBar { Left = 32, Top = 339, Width = 530, Height = 5, Maximum = 6 };
        Controls.Add(progress);
        status = Line("After setup, right-click AXON to pin it to the taskbar.", 32, 367, 360, 89, 10, Muted);
        install = new Button { Text = "&Install", FlatStyle = FlatStyle.Flat, BackColor = Mint,
            ForeColor = BackColor, Left = 415, Top = 380, Width = 147, Height = 46, Font = new Font("Segoe UI", 11, FontStyle.Bold) };
        install.FlatAppearance.BorderSize = 0;
        install.Click += Install;
        Controls.Add(install);
        AcceptButton = install;
        FormClosing += (sender, e) => { if (busy && e.CloseReason == CloseReason.UserClosing) e.Cancel = true; };
        if (updating) {
            start.Checked = File.Exists(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonPrograms), "AXON.lnk"));
            desktop.Checked = File.Exists(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory), "AXON.lnk"));
            Shown += Install;
        }
    }

    static string Quote(string value) { return "\"" + value + "\""; }

    static void Extract(string name, string path) {
        using (var input = Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
        using (var output = new FileStream(path, FileMode.CreateNew, FileAccess.Write))
            input.CopyTo(output);
    }

    static void Run(string program, string args, string work) {
        var info = new ProcessStartInfo(program, args) { UseShellExecute = false, CreateNoWindow = true,
            WorkingDirectory = work, RedirectStandardError = true, RedirectStandardOutput = true };
        foreach (string key in new System.Collections.ArrayList(info.EnvironmentVariables.Keys))
            if (key.StartsWith("UV_", StringComparison.OrdinalIgnoreCase) || key.StartsWith("PIP_", StringComparison.OrdinalIgnoreCase))
                info.EnvironmentVariables.Remove(key);
        info.EnvironmentVariables["UV_PYTHON_INSTALL_DIR"] = Path.Combine(Home, "python");
        using (var child = Process.Start(info)) {
            var output = child.StandardOutput.ReadToEndAsync();
            string errors = child.StandardError.ReadToEnd();
            child.WaitForExit();
            output.Wait();
            if (child.ExitCode != 0)
                throw new Exception(Path.GetFileName(program) + " exited with " + child.ExitCode + ".\n" +
                    errors.Substring(Math.Max(0, errors.Length - 1200)));
        }
    }

    void Step(int n, string text) {
        Invoke(new Action(() => { progress.Value = n; status.Text = text; }));
    }

    void Provision(bool menu, bool desk) {
        if (new WindowsPrincipal(WindowsIdentity.GetCurrent()).IsInRole(WindowsBuiltInRole.Administrator))
            throw new Exception("Start Setup normally. Windows will ask for elevation only for the app files.");
        if (updating) VerifyUpgrade();
        string work = Path.Combine(Path.GetTempPath(), "AXON-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(work);
        string uv = Path.Combine(work, "uv.exe"), project = Path.Combine(work, "pyproject.toml"), msi = Path.Combine(work, "AXON.msi");
        string python = Path.Combine(Runtime, @"Scripts\python.exe");
        try {
            Extract("uv", uv);
            Extract("project", project);
            Extract("app", msi);
            Step(1, "Preparing an isolated Python 3.13 environment…");
            if (!Directory.Exists(Runtime))
                Run(uv, "--no-config venv --managed-python --no-project --python 3.13 " + Quote(Runtime), work);
            if (!File.Exists(Path.Combine(Runtime, "pyvenv.cfg")) || !File.Exists(python))
                throw new Exception("Incomplete environment at " + Runtime + ". Check that folder before retrying.");
            Run(python, "-I -c \"import sys; assert sys.prefix != sys.base_prefix and sys.version_info[:2] == (3,13)\"", work);
            string pip = "--no-config pip install --only-binary :all: --python " + Quote(python);
            Step(2, "Downloading notebook and scientific packages…");
            Run(uv, pip + " -r pyproject.toml", work);
            Step(3, "Setting up Pyrefly…");
            Run(uv, pip + " --no-deps --group pyproject.toml:pyrefly", work);
            Step(4, "Installing CPU PyTorch. This download may take several minutes…");
            Run(uv, pip + " \"torch>=2.5\" --index-url https://download.pytorch.org/whl/cpu", work);
            Run(python, "-I -c \"import ipykernel, jupyter_client, matplotlib, numpy, scipy, sklearn, torch, win32api\"", work);
            Step(5, "Installing AXON. Approve the Windows prompt to continue.");
            Run(Path.Combine(Environment.SystemDirectory, "msiexec.exe"), "/i " + Quote(msi) +
                " /qb /norestart AXONSTART=" + (menu ? "1" : "0") + " AXONDESKTOP=" + (desk ? "1" : "0") +
                (updating ? " REINSTALL=ALL REINSTALLMODE=vamus" : ""), work);
            if (!File.Exists(App)) throw new Exception("Windows Installer did not create " + App);
        } finally {
            foreach (string file in new[] {uv, project, msi}) File.Delete(file);
            Directory.Delete(work, false);
        }
    }

    async void Install(object sender, EventArgs e) {
        try {
            if (done) {
                Process.Start(new ProcessStartInfo(App) { WorkingDirectory = Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments) });
                Close();
                return;
            }
            bool menu = start.Checked, desk = desktop.Checked;
            busy = true;
            start.Enabled = desktop.Enabled = install.Enabled = false;
            install.Text = "Installing…";
            status.Text = "Preparing setup…";
            await Task.Run(() => Provision(menu, desk));
            if (updating) {
                updateResult = 0;
                busy = false;
                Close();
                return;
            }
            done = true;
            progress.Value = 6;
            status.Text = "AXON is ready. To pin it, right-click its running taskbar icon.";
            install.Text = "&Open AXON";
        } catch (Exception error) {
            MessageBox.Show(this, error.Message, "AXON Setup", MessageBoxButtons.OK, MessageBoxIcon.Error);
            status.Text = done ? "Could not open AXON." : "Setup stopped. Downloaded packages may remain. Review the error before retrying.";
            if (!done) install.Text = "&Retry";
        } finally {
            busy = false;
            install.Enabled = true;
            start.Enabled = desktop.Enabled = !done;
        }
    }
}
