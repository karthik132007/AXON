using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Reflection;
using System.Security.Principal;
using System.Threading.Tasks;
using System.Windows.Forms;

[assembly: AssemblyTitle("AXON Setup")]
[assembly: AssemblyProduct("AXON")]
[assembly: AssemblyVersion("0.1.0.0")]

sealed class Setup : Form {
    static readonly Color Ink = Color.FromArgb(26, 34, 49);
    static readonly Color Muted = Color.FromArgb(77, 89, 109);
    static readonly Color Blue = Color.FromArgb(0, 94, 184);
    static readonly string Home = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "AXON");
    static readonly string Runtime = Path.Combine(Home, "runtime-313");
    static readonly string App = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), @"AXON\bin\axon.exe");
    readonly Panel options, installing, finish;
    readonly CheckBox start, desktop, torch, launch;
    readonly Button next, cancel;
    readonly Label status, detail, summary, elapsed;
    readonly ProgressBar progress;
    bool busy, done, committing;
    readonly object sync = new object();
    Process active;
    volatile bool stopping;

    [STAThread]
    static void Main(string[] args) {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        using (var form = new Setup()) {
#if PREVIEW
            if (args.Length == 2 && args[0] == "--preview") {
                form.Opacity = 0;
                form.ShowInTaskbar = false;
                form.Show();
                foreach (string page in new[] { "options", "progress", "finish" }) {
                    if (page == "progress") {
                        form.ShowPage(form.installing);
                        form.Step(2, "Downloading notebook packages", "Installing Jupyter and scientific Python tools.");
                    }
                    if (page == "finish") form.Complete(true, false);
                    form.Refresh();
                    using (var image = new Bitmap(form.ClientSize.Width, form.ClientSize.Height)) {
                        form.body.DrawToBitmap(image, new Rectangle(Point.Empty, image.Size));
                        image.Save(Path.Combine(args[1], page + ".png"), System.Drawing.Imaging.ImageFormat.Png);
                    }
                }
                return;
            }
#endif
            Application.Run(form);
        }
    }

    // Draw the three strokes from assets/axon.svg at the current display scale.
    sealed class Artwork : Panel {
        public Artwork() { DoubleBuffered = true; }
        protected override void OnPaint(PaintEventArgs e) {
            var g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.ScaleTransform(Width / 176f, Height / 374f);
            using (var bg = new LinearGradientBrush(new Rectangle(0, 0, 176, 374),
                         Color.FromArgb(10, 31, 83), Color.FromArgb(0, 118, 227), 67f))
                g.FillRectangle(bg, 0, 0, 176, 374);
            using (var ribbon = new SolidBrush(Color.FromArgb(38, 120, 231, 255))) {
                g.FillPolygon(ribbon, new Point[] { new Point(0, 343), new Point(176, 132),
                    new Point(176, 219), new Point(42, 374), new Point(0, 374) });
                g.FillPolygon(ribbon, new Point[] { new Point(57, 374), new Point(176, 235),
                    new Point(176, 374) });
            }
            using (var line = new Pen(Color.FromArgb(64, 163, 218, 255), 1f)) {
                for (int i = 0; i < 18; i++)
                    g.DrawBezier(line, -30, 198 + i * 8, 80, 212 + i * 9, 104, 381 - i * 4, 207, 351 - i * 8);
            }
            g.TranslateTransform(30, 40);
            g.ScaleTransform(.9f, .9f);
            using (var mark = new GraphicsPath()) {
                mark.AddLine(16, 99, 55, 31);
                mark.AddBezier(55, 31, 57, 28, 60, 26, 64, 26);
                mark.AddLines(new Point[] { new Point(64, 26), new Point(81, 26), new Point(45, 88) });
                mark.CloseFigure();
                mark.AddLine(85, 33, 109, 75);
                mark.AddBezier(109, 75, 111, 78, 111, 82, 109, 85);
                mark.AddLines(new Point[] { new Point(109, 85), new Point(101, 99), new Point(73, 54) });
                mark.CloseFigure();
                mark.AddPolygon(new Point[] { new Point(69, 61), new Point(93, 103), new Point(56, 83) });
                g.FillPath(Brushes.White, mark);
            }
        }
    }

    readonly Panel body = new Panel { Dock = DockStyle.Fill };
    Panel Page(string title) {
        var page = new Panel { Left = 176, Width = 464, Height = 374 };
        body.Controls.Add(page);
        Line(page, title, 28, 24, 418, 40, 17, Ink, true);
        return page;
    }

    static Label Line(Control parent, string text, int x, int y, int width, int height, float size, Color color, bool bold = false) {
        var label = new Label { Text = text, ForeColor = color, UseMnemonic = false,
            Font = new Font("Segoe UI", size, bold ? FontStyle.Bold : FontStyle.Regular) };
        label.SetBounds(x, y, width, height);
        parent.Controls.Add(label);
        return label;
    }

    static CheckBox Option(Control parent, string text, int x, int y, bool selected) {
        var box = new CheckBox { Text = text, Checked = selected, AutoSize = true, Left = x, Top = y };
        parent.Controls.Add(box);
        return box;
    }

    static Button ActionButton(Control parent, string text, int x, bool primary) {
        var button = new Button { Text = text, FlatStyle = FlatStyle.Flat, BackColor = primary ? Blue : Color.White,
            ForeColor = primary ? Color.White : Ink, UseVisualStyleBackColor = false };
        button.FlatAppearance.BorderColor = primary ? Blue : Color.FromArgb(184, 192, 204);
        button.SetBounds(x, 14, 98, 32);
        parent.Controls.Add(button);
        return button;
    }

    Setup() {
        Text = "Setup - AXON";
        Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        AutoScaleDimensions = new SizeF(96, 96);
        AutoScaleMode = AutoScaleMode.Dpi;
        Font = new Font("Segoe UI", 10);
        BackColor = Color.White;
        ForeColor = Ink;
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MaximizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        ClientSize = new Size(640, 434);
        Controls.Add(body);
        body.Controls.Add(new Artwork { Width = 176, Height = 374 });

        options = Page("Install AXON");
        Line(options, "Set up your notebook editor with Python 3.13, Jupyter, plotting, scikit-learn and code completion.", 29, 70, 402, 50, 10, Muted);
        Line(options, "Installation options", 29, 134, 400, 25, 10, Ink, true);
        torch = Option(options, "Include &PyTorch (CPU) for neural networks", 32, 165, true);
        Line(options, "Clear this option for a faster, smaller download.", 47, 191, 392, 27, 9, Muted);
        start = Option(options, "Add to the &Start menu", 32, 227, true);
        desktop = Option(options, "Create a &desktop shortcut", 32, 258, false);
        Line(options, "Installs in " + Path.GetDirectoryName(Path.GetDirectoryName(App)) +
            " for all users.\nInternet and administrator approval required.", 29, 308, 416, 55, 9, Muted);

        installing = Page("Installing AXON");
        Line(installing, "Please wait while Setup prepares your workspace.", 29, 70, 408, 45, 10, Muted);
        status = Line(installing, "", 29, 134, 406, 40, 10, Ink, true);
        progress = new ProgressBar { Left = 32, Top = 177, Width = 399, Height = 14, Maximum = 7 };
        installing.Controls.Add(progress);
        detail = Line(installing, "", 29, 211, 410, 100, 10, Muted);

        elapsed = Line(installing, "", 29, 313, 410, 30, 9, Muted);

        finish = Page("AXON is installed");
        summary = Line(finish, "", 29, 75, 404, 96, 10, Muted);
        launch = Option(finish, "&Launch AXON", 32, 193, true);

        var footer = new Panel { Top = 374, Width = 640, Height = 60, BackColor = Color.FromArgb(245, 247, 250) };
        footer.Controls.Add(new Panel { Width = 640, Height = 1, BackColor = Color.FromArgb(217, 222, 230) });
        body.Controls.Add(footer);
        next = ActionButton(footer, "&Install", 406, true);
        cancel = ActionButton(footer, "Cancel", 514, false);
        next.Click += Install;
        cancel.Click += (sender, e) => Close();
        FormClosing += ClosingSetup;
        AcceptButton = next;
        CancelButton = cancel;
        ShowPage(options);
    }

    void ShowPage(Panel page) {
        options.Visible = page == options;
        installing.Visible = page == installing;
        finish.Visible = page == finish;
        next.Visible = page != installing;
        cancel.Visible = page != finish;
        next.Left = page == finish ? cancel.Left : cancel.Left - (int)(next.Width * 1.1);
        next.Text = page == finish ? "&Finish" : "&Install";
    }

    void ClosingSetup(object sender, FormClosingEventArgs e) {
        if (!busy || e.CloseReason != CloseReason.UserClosing) return;
        e.Cancel = true;
        if (committing || stopping) return;
        stopping = true;
        cancel.Enabled = false;
        status.Text = "Stopping setup...";
        detail.Text = "Waiting for the current operation to finish safely.";
        lock (sync) {
            try { if (active != null && !active.HasExited) active.Kill(); }
            catch (InvalidOperationException) { }
            catch (System.ComponentModel.Win32Exception) { }
        }
    }

    static string Quote(string value) { return "\"" + value + "\""; }

    static void Extract(string name, string path) {
        using (var input = Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
        using (var output = new FileStream(path, FileMode.CreateNew, FileAccess.Write))
            input.CopyTo(output);
    }

    void Run(string program, string args, string work, bool interruptible = true) {
        var info = new ProcessStartInfo(program, args) { UseShellExecute = false, CreateNoWindow = true,
            WorkingDirectory = work, RedirectStandardError = true, RedirectStandardOutput = true };
        foreach (string key in new System.Collections.ArrayList(info.EnvironmentVariables.Keys))
            if (key.StartsWith("UV_", StringComparison.OrdinalIgnoreCase) || key.StartsWith("PIP_", StringComparison.OrdinalIgnoreCase))
                info.EnvironmentVariables.Remove(key);
        info.EnvironmentVariables["UV_PYTHON_INSTALL_DIR"] = Path.Combine(Home, "python");
        using (var child = new Process { StartInfo = info }) {
            lock (sync) {
                if (stopping) throw new OperationCanceledException();
                child.Start();
                // Let uv finish creating the environment so a retry can reuse it.
                if (interruptible) active = child;
            }
            try {
                var output = child.StandardOutput.ReadToEndAsync();
                string errors = child.StandardError.ReadToEnd();
                child.WaitForExit();
                output.Wait();
                if (stopping) throw new OperationCanceledException();
                if (child.ExitCode != 0)
                    throw new Exception(Path.GetFileName(program) + " exited with " + child.ExitCode + ".\n" +
                        errors.Substring(Math.Max(0, errors.Length - 1200)));
            } finally { lock (sync) { active = null; } }
        }
    }

    void Step(int n, string text, string description) {
        Invoke(new Action(() => {
            if (stopping) return;
            progress.Value = n;
            status.Text = text;
            detail.Text = description;
        }));
        if (stopping) throw new OperationCanceledException();
    }

    bool InstallApplication(string msi, bool menu, bool desk) {
        // Request elevation only for Windows Installer. Keep the runtime and
        // the first launch under the original user's account.
        Invoke(new Action(() => {
            if (stopping) return;
            committing = true;
            cancel.Enabled = false;
        }));
        if (stopping) throw new OperationCanceledException();
        var info = new ProcessStartInfo(Path.Combine(Environment.SystemDirectory, "msiexec.exe"),
            "/i " + Quote(msi) + " /qn /norestart AXONSTART=" + (menu ? "1" : "0") +
            " AXONDESKTOP=" + (desk ? "1" : "0")) {
            UseShellExecute = true, Verb = "runas", WorkingDirectory = Environment.SystemDirectory
        };
        using (var child = Process.Start(info)) {
            if (child == null) throw new Exception("Windows Installer did not start.");
            child.WaitForExit();
            int code = child.ExitCode;
            if (code != 0 && code != 3010)
                throw new Exception("Windows Installer returned " + code + ". " +
                    new System.ComponentModel.Win32Exception(code).Message);
            if (!File.Exists(App)) throw new Exception("Windows Installer did not create " + App);
            return code == 3010;
        }
    }

    bool Provision(bool menu, bool desk, bool includeTorch) {
        if (new WindowsPrincipal(WindowsIdentity.GetCurrent()).IsInRole(WindowsBuiltInRole.Administrator))
            throw new Exception("Start Setup normally. Windows will ask for elevation only for the app files.");
        string work = Path.Combine(Path.GetTempPath(), "AXON-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(work);
        string uv = Path.Combine(work, "uv.exe"), project = Path.Combine(work, "pyproject.toml"), msi = Path.Combine(work, "AXON.msi");
        string python = Path.Combine(Runtime, @"Scripts\python.exe");
        try {
            Extract("uv", uv);
            Extract("project", project);
            Extract("app", msi);
            Step(1, "Preparing Python 3.13", "Setting up an isolated environment for your Windows account.");
            if (!Directory.Exists(Runtime))
                Run(uv, "--no-config venv --managed-python --no-project --python 3.13 " + Quote(Runtime), work, false);
            if (!File.Exists(Path.Combine(Runtime, "pyvenv.cfg")) || !File.Exists(python))
                throw new Exception("Incomplete environment at " + Runtime + ". Check that folder before retrying.");
            Run(python, "-I -c \"import sys; assert sys.prefix != sys.base_prefix and sys.version_info[:2] == (3,13)\"", work);
            string pip = "--no-config pip install --only-binary :all: --python " + Quote(python);
            Step(2, "Downloading notebook packages", "Installing Jupyter and scientific Python tools. Download time depends on your connection.");
            Run(uv, pip + " -r pyproject.toml", work);
            Step(3, "Setting up code completion", "Installing Pyrefly and type information.");
            Run(uv, pip + " --no-deps --group pyproject.toml:pyrefly", work);
            if (includeTorch) {
                Step(4, "Installing PyTorch", "The CPU package is a large download. This step may take several minutes.");
                Run(uv, pip + " \"torch>=2.5\" --index-url https://download.pytorch.org/whl/cpu", work);
            }
            Step(5, "Checking the installation", "Verifying notebook tools and the Python environment.");
            if (!File.Exists(Path.Combine(Runtime, @"Scripts\pyrefly.exe")))
                throw new Exception("The Pyrefly executable is missing. Retry Setup to repair it.");
            // Check module discovery without importing the full scientific stack at setup time.
            string modules = "ipykernel jupyter_client matplotlib numpy scipy sklearn win32api" + (includeTorch ? " torch" : "");
            Run(python, "-I -c \"from importlib.util import find_spec; missing=[m for m in '" + modules +
                "'.split() if find_spec(m) is None]; assert not missing,missing\"", work);
            Step(6, "Installing AXON", "Approve the Windows security prompt to install the app and shortcuts.");
            return InstallApplication(msi, menu, desk);
        } finally {
            foreach (string file in new[] {uv, project, msi}) File.Delete(file);
            Directory.Delete(work, false);
        }
    }

    void Complete(bool includeTorch, bool restart) {
        done = true;
        progress.Value = progress.Maximum;
        launch.Visible = !restart;
        launch.Checked = !restart;
        summary.Text = restart ? "Restart Windows before launching AXON." :
            "Setup has finished installing AXON on your computer. Click Finish to close Setup." +
            (includeTorch ? "" : "\n\nFor PyTorch notebooks, select a Python environment with PyTorch installed.");
        ShowPage(finish);
    }

    async void Install(object sender, EventArgs e) {
        if (busy) return;
        try {
            if (done) {
                if (launch.Checked)
                    Process.Start(new ProcessStartInfo(App) { WorkingDirectory = Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments) });
                Close();
                return;
            }
            bool menu = start.Checked, desk = desktop.Checked, includeTorch = torch.Checked;
            busy = true;
            ShowPage(installing);
            Step(0, "Preparing setup", "Unpacking the installer...");
            var clock = Stopwatch.StartNew();
            elapsed.Text = "";
            using (var timer = new Timer { Interval = 1000 }) {
                timer.Tick += (s, tick) => elapsed.Text = "Elapsed time  " + clock.Elapsed.ToString(@"hh\:mm\:ss");
                timer.Start();
                bool restart = await Task.Run(() => Provision(menu, desk, includeTorch));
                Complete(includeTorch, restart);
            }
        } catch (Exception error) {
            if (!stopping) {
                MessageBox.Show(this, error.Message, "AXON Setup", MessageBoxButtons.OK, MessageBoxIcon.Error);
                if (!done) {
                    ShowPage(options);
                    next.Text = "&Retry";
                }
            }
        } finally {
            busy = committing = false;
            cancel.Enabled = true;
            if (stopping) Close();
        }
    }
}
