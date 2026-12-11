// DataDive – Windows front end (WinUI 3). MIT.
using Microsoft.UI.Xaml;

namespace DataDive;

public partial class App : Application
{
    public static MainWindow? Window { get; private set; }

    /// A report given on the command line ("Open with …") and --screenshot <file>.
    public static string? File { get; private set; }
    public static string? Screenshot { get; private set; }

    public App()
    {
        InitializeComponent();
        UnhandledException += (_, e) =>
        {
            try { System.IO.File.AppendAllText(Path.Combine(Path.GetTempPath(), "datadive-crash.log"), e.Exception + "\n"); } catch { }
        };
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        var argv = Environment.GetCommandLineArgs().Skip(1).ToList();
        for (int i = 0; i < argv.Count; i++)
        {
            if (argv[i] == "--screenshot") Screenshot = i + 1 < argv.Count ? argv[++i] : "screenshot.png";
            else if (!argv[i].StartsWith("--") && System.IO.File.Exists(argv[i])) File = argv[i];
        }
        Window = new MainWindow();
        if (Screenshot == null) Window.Activate();
        else Window.ShowInBackground();
    }
}
