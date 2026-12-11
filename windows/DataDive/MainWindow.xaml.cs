// DataDive – main window: state, menus, files, shortcuts. MIT.
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.WindowsRuntime;
using System.Text.Json.Nodes;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.ApplicationModel.DataTransfer;
using Windows.Graphics.Imaging;
using Windows.Storage.Pickers;
using Windows.Storage.Streams;
using Windows.System;

namespace DataDive;

public enum Screen { Report, Data, Model }

public sealed partial class MainWindow : Window
{
    // ---------- state ----------
    public JsonNode Info { get; private set; } = new JsonObject();
    public JsonNode Types { get; } = Core.Call("types") ?? new JsonObject();
    public int PageIndex { get; private set; }
    public JsonNode Page { get; private set; } = new JsonObject();
    public long? Selected { get; set; }
    public Screen Screen { get; private set; } = Screen.Report;
    public string DataTable { get; private set; } = "";
    JsonNode? _clipboard;
    bool _filling, _closeConfirmed;
    Microsoft.UI.Dispatching.DispatcherQueueTimer? _toastTimer;

    public IntPtr Hwnd => WinRT.Interop.WindowNative.GetWindowHandle(this);
    public XamlRoot XamlRootOf => Root.XamlRoot;

    readonly ReportView _report;
    readonly Inspector _inspector;
    readonly DataView _data;
    readonly ModelView _model;

    public MainWindow()
    {
        InitializeComponent();
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1480, 920));
        _report = new ReportView(this);
        _inspector = new Inspector(this);
        _data = new DataView(this);
        _model = new ModelView(this);
        InspectorHost.Child = _inspector;
        BuildMenu();
        AddShortcuts();
        AddVisualButton.Flyout = AddVisualMenu();
        GetDataButton.Click += async (_, _) => await GetDataAsync();
        UndoButton.Click += (_, _) => Run("undo");
        RedoButton.Click += (_, _) => Run("redo");
        InspectorToggle.Click += (_, _) => Refresh();
        AppWindow.Closing += OnClosing;
        Root.Loaded += async (_, _) => await StartAsync();
    }

    async Task StartAsync()
    {
        if (App.File != null) Open(App.File);
        Refresh();
        if (App.Screenshot != null) await CaptureAsync(App.Screenshot);
    }

    // ---------- core calls ----------

    public JsonObject? Visual(long id) =>
        Page.A("visuals").Items().FirstOrDefault(r => (long)r["visual"].D("id") == id) as JsonObject;

    public JsonObject? SelectedVisual => Selected is long id ? Visual(id) : null;

    /// Read everything again from the core and update the window.
    public void Refresh()
    {
        Info = Core.Call("info") ?? new JsonObject();
        var pages = Math.Max(1, Info.A("pages").Count);
        PageIndex = Math.Min(PageIndex, pages - 1);
        Page = Core.Call("page", new { index = PageIndex }) ?? new JsonObject();
        if (Selected is long s && Visual(s) == null) Selected = null;
        if (Screen == Screen.Data && !Info.A("tables").Items().Any(t => t.S("name") == DataTable)) Screen = Screen.Report;
        FillNav();
        var name = Info.S("name");
        var where = Screen switch { Screen.Report => Page.S("name"), Screen.Data => DataTable, _ => "Model" };
        TitleText.Text = $"{name}{(Info.B("modified") ? " •" : "")} – {where} – DataDive";
        Title = TitleText.Text;
        UndoButton.IsEnabled = Info.B("can_undo");
        RedoButton.IsEnabled = Info.B("can_redo");
        switch (Screen)
        {
            case Screen.Report:
                Host.Content = _report;
                _report.Build();
                break;
            case Screen.Data:
                Host.Content = _data;
                _data.Show(DataTable);
                break;
            case Screen.Model:
                Host.Content = _model;
                _model.Build();
                break;
        }
        var showInspector = Screen == Screen.Report && InspectorToggle.IsChecked == true;
        InspectorToggle.IsEnabled = Screen == Screen.Report;
        InspectorColumn.Width = new GridLength(showInspector ? 330 : 0);
        InspectorHost.Visibility = showInspector ? Visibility.Visible : Visibility.Collapsed;
        if (showInspector) _inspector.Build();
    }

    /// Run a command, then refresh. Errors become a toast.
    public JsonNode? Run(string cmd, object? args = null)
    {
        try
        {
            var r = Core.Call(cmd, args);
            Refresh();
            return r ?? new JsonObject();
        }
        catch (CoreException e)
        {
            Say(e.Message, false);
            return null;
        }
    }

    /// A command on the current page (adds "page").
    public JsonNode? OnPage(string cmd, JsonObject? args = null)
    {
        args ??= new JsonObject();
        args["page"] = PageIndex;
        return Run(cmd, args);
    }

    public void ShowPage(int i)
    {
        PageIndex = i;
        Selected = null;
        Screen = Screen.Report;
        try { Core.Call("cross", new JsonObject { ["page"] = i, ["id"] = 0, ["index"] = null }); } catch (CoreException) { }
        Refresh();
    }

    public void Show(Screen s, string table = "")
    {
        Screen = s;
        if (s == Screen.Data) DataTable = table;
        Refresh();
    }

    public void Select(long? id)
    {
        Selected = id;
        Refresh();
    }

    public void AddVisual(string kind)
    {
        Screen = Screen.Report;
        if (OnPage("visual_add", new JsonObject { ["kind"] = kind }) is { } d) Select((long)d.D("id"));
    }

    /// Change the selected visual's object and write it back.
    public void UpdateVisual(Action<JsonObject> change)
    {
        if (SelectedVisual?["visual"]?.DeepClone() is not JsonObject v) return;
        change(v);
        OnPage("visual_update", new JsonObject { ["visual"] = v });
    }

    public void MoveSelected(double dx, double dy)
    {
        if (SelectedVisual?["visual"] is not JsonNode v) return;
        OnPage("visual_move", new JsonObject { ["id"] = v.D("id"), ["x"] = v.D("x") + dx, ["y"] = v.D("y") + dy });
    }

    // ---------- navigation pane ----------

    void FillNav()
    {
        _filling = true;
        Nav.MenuItems.Clear();
        NavigationViewItem? pick = null;
        NavigationViewItem Item(string label, string glyph, string tag, long? badge)
        {
            var item = new NavigationViewItem { Content = label, Tag = tag, Icon = new FontIcon { Glyph = glyph } };
            if (badge is long n) item.InfoBadge = new InfoBadge { Value = (int)Math.Min(n, int.MaxValue), Style = (Style)Application.Current.Resources["AttentionValueInfoBadgeStyle"] };
            ToolTipService.SetToolTip(item, label);
            return item;
        }
        Nav.MenuItems.Add(new NavigationViewItemHeader { Content = "Report pages" });
        var pages = Info.A("pages").Items().ToList();
        for (int i = 0; i < pages.Count; i++)
        {
            var item = Item(pages[i].S("name"), "", $"page:{i}", null);
            var idx = i;
            var menu = new MenuFlyout();
            menu.Items.Add(MenuItem("Rename …", async () => await RenamePageAsync(idx)));
            menu.Items.Add(MenuItem("Duplicate", () => { if (Run("page_duplicate", new { index = idx }) is { } d) ShowPage((int)d.D("index")); }));
            menu.Items.Add(MenuItem("Move up", () => { if (Run("page_move", new { index = idx, to = Math.Max(0, idx - 1) }) is { } d) ShowPage((int)d.D("index")); }));
            menu.Items.Add(MenuItem("Move down", () => { if (Run("page_move", new { index = idx, to = idx + 1 }) is { } d) ShowPage((int)d.D("index")); }));
            menu.Items.Add(new MenuFlyoutSeparator());
            menu.Items.Add(MenuItem("Delete", () => { if (Run("page_remove", new { index = idx }) is { } d) ShowPage((int)d.D("index")); }));
            item.ContextFlyout = menu;
            if (Screen == Screen.Report && PageIndex == i) pick = item;
            Nav.MenuItems.Add(item);
        }
        Nav.MenuItems.Add(Item("New page", "", "new-page", null));
        Nav.MenuItems.Add(new NavigationViewItemHeader { Content = "Data" });
        foreach (var t in Info.A("tables").Items())
        {
            var item = Item(t.S("name"), "", "data:" + t.S("name"), t.L("rows"));
            if (Screen == Screen.Data && DataTable == t.S("name")) pick = item;
            Nav.MenuItems.Add(item);
        }
        Nav.MenuItems.Add(Item("Get data …", "", "get-data", null));
        Nav.MenuItems.Add(new NavigationViewItemHeader { Content = "Model" });
        var model = Item("Relationships and measures", "", "model", null);
        if (Screen == Screen.Model) pick = model;
        Nav.MenuItems.Add(model);
        Nav.SelectedItem = pick;
        _filling = false;
    }

    async void Nav_SelectionChanged(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        if (_filling || args.SelectedItem is not NavigationViewItem item || item.Tag is not string tag) return;
        if (tag.StartsWith("page:") && int.TryParse(tag[5..], out var i)) ShowPage(i);
        else if (tag.StartsWith("data:")) Show(Screen.Data, tag[5..]);
        else if (tag == "model") Show(Screen.Model);
        else if (tag == "new-page") { if (Run("page_add") is { } d) ShowPage((int)d.D("index")); }
        else if (tag == "get-data") { Refresh(); await GetDataAsync(); }
    }

    async Task RenamePageAsync(int index)
    {
        var box = new TextBox { Text = Info.A("pages")[index].S("name"), Header = "Name" };
        box.Loaded += (_, _) => { box.Focus(FocusState.Programmatic); box.SelectAll(); };
        var d = new ContentDialog { XamlRoot = Root.XamlRoot, Title = "Rename page", Content = box, PrimaryButtonText = "Rename", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Primary };
        if (await d.ShowAsync() == ContentDialogResult.Primary) Run("page_rename", new { index, name = box.Text });
    }

    // ---------- menus ----------

    static MenuFlyoutItem MenuItem(string text, Action action, VirtualKey key = VirtualKey.None, VirtualKeyModifiers mods = VirtualKeyModifiers.None)
    {
        var m = new MenuFlyoutItem { Text = text };
        m.Click += (_, _) => action();
        if (key != VirtualKey.None) m.KeyboardAccelerators.Add(new KeyboardAccelerator { Key = key, Modifiers = mods, IsEnabled = false });
        return m;
    }

    MenuFlyout AddVisualMenu()
    {
        var f = new MenuFlyout();
        foreach (var k in Types.A("kinds").Items())
        {
            var kind = k.S("value");
            f.Items.Add(MenuItem(k.S("label"), () => AddVisual(kind)));
        }
        return f;
    }

    void BuildMenu()
    {
        const VirtualKeyModifiers C = VirtualKeyModifiers.Control, CS = VirtualKeyModifiers.Control | VirtualKeyModifiers.Shift;
        var file = new MenuBarItem { Title = "File" };
        file.Items.Add(MenuItem("New report", async () => { if (await ConfirmDiscardAsync()) { Run("new"); ShowPage(0); } }, VirtualKey.N, C));
        file.Items.Add(MenuItem("Open …", async () => await OpenDialogAsync(), VirtualKey.O, C));
        file.Items.Add(MenuItem("Open sample", async () => { if (await ConfirmDiscardAsync()) { Run("sample"); ShowPage(0); } }));
        file.Items.Add(new MenuFlyoutSeparator());
        file.Items.Add(MenuItem("Save", async () => await SaveAsync(false), VirtualKey.S, C));
        file.Items.Add(MenuItem("Save as …", async () => await SaveAsync(true), VirtualKey.S, CS));
        file.Items.Add(MenuItem("Export page as PNG …", async () => await ExportPngAsync(), VirtualKey.E, C));
        file.Items.Add(new MenuFlyoutSeparator());
        file.Items.Add(MenuItem("Get data …", async () => await GetDataAsync(), VirtualKey.G, CS));
        file.Items.Add(MenuItem("Import report layout (.pbix) …", async () => await ImportLayoutAsync()));
        file.Items.Add(new MenuFlyoutSeparator());
        file.Items.Add(MenuItem("Exit", () => Close()));
        Menu.Items.Add(file);

        var edit = new MenuBarItem { Title = "Edit" };
        edit.Items.Add(MenuItem("Undo", () => Run("undo"), VirtualKey.Z, C));
        edit.Items.Add(MenuItem("Redo", () => Run("redo"), VirtualKey.Y, C));
        edit.Items.Add(new MenuFlyoutSeparator());
        edit.Items.Add(MenuItem("Copy visual", CopyVisual, VirtualKey.C, C));
        edit.Items.Add(MenuItem("Paste visual", PasteVisual, VirtualKey.V, C));
        edit.Items.Add(MenuItem("Duplicate visual", DuplicateVisual, VirtualKey.D, C));
        edit.Items.Add(MenuItem("Delete visual", DeleteVisual, VirtualKey.Delete));
        edit.Items.Add(new MenuFlyoutSeparator());
        edit.Items.Add(MenuItem("Bring to front", () => { if (Selected is long id) OnPage("visual_order", new JsonObject { ["id"] = id, ["front"] = true }); }));
        edit.Items.Add(MenuItem("Send to back", () => { if (Selected is long id) OnPage("visual_order", new JsonObject { ["id"] = id, ["front"] = false }); }));
        Menu.Items.Add(edit);

        var insert = new MenuBarItem { Title = "Insert" };
        foreach (var item in AddVisualMenu().Items.ToList()) insert.Items.Add(item);
        insert.Items.Add(new MenuFlyoutSeparator());
        insert.Items.Add(MenuItem("New page", () => { if (Run("page_add") is { } d) ShowPage((int)d.D("index")); }, VirtualKey.N, CS));
        insert.Items.Add(MenuItem("New measure …", async () => await MeasureDialog.ShowAsync(this, null), VirtualKey.M, CS));
        Menu.Items.Add(insert);

        var view = new MenuBarItem { Title = "View" };
        view.Items.Add(MenuItem("Report", () => Show(Screen.Report), VirtualKey.Number1, C));
        view.Items.Add(MenuItem("Data", () => { if (Info.A("tables").Items().FirstOrDefault() is { } t) Show(Screen.Data, t.S("name")); }, VirtualKey.Number2, C));
        view.Items.Add(MenuItem("Model", () => Show(Screen.Model), VirtualKey.Number3, C));
        Menu.Items.Add(view);

        var help = new MenuBarItem { Title = "Help" };
        help.Items.Add(MenuItem("Keyboard shortcuts", async () => await ShortcutsAsync(), VirtualKey.F1));
        help.Items.Add(MenuItem("About DataDive", async () => await AboutAsync()));
        Menu.Items.Add(help);
    }

    void CopyVisual()
    {
        if (TypingIn()) return;
        if (SelectedVisual?["visual"]?.DeepClone() is { } v) { _clipboard = v; Say("Copied"); }
    }

    void PasteVisual()
    {
        if (TypingIn() || _clipboard == null) return;
        if (OnPage("visual_paste", new JsonObject { ["visual"] = _clipboard.DeepClone() }) is { } d) Select((long)d.D("id"));
    }

    void DuplicateVisual()
    {
        if (Selected is long id && OnPage("visual_duplicate", new JsonObject { ["id"] = id }) is { } d) Select((long)d.D("id"));
    }

    void DeleteVisual()
    {
        if (TypingIn() || Screen != Screen.Report || Selected is not long id) return;
        Selected = null;
        OnPage("visual_remove", new JsonObject { ["id"] = id });
    }

    /// True while the keyboard focus is in a text field (shortcuts like Delete belong to it then).
    public bool TypingIn() =>
        FocusManager.GetFocusedElement(Root.XamlRoot) is TextBox or PasswordBox or AutoSuggestBox or NumberBox or RichEditBox;

    void AddShortcuts()
    {
        void Key(VirtualKey key, VirtualKeyModifiers mods, Action a)
        {
            var k = new KeyboardAccelerator { Key = key, Modifiers = mods };
            k.Invoked += (_, e) => { if (TypingIn()) return; e.Handled = true; a(); };
            Root.KeyboardAccelerators.Add(k);
        }
        Key(VirtualKey.Escape, VirtualKeyModifiers.None, () => { Selected = null; OnPage("cross", new JsonObject { ["id"] = 0, ["index"] = null }); });
        foreach (var (key, dx, dy) in new[] { (VirtualKey.Left, -1, 0), (VirtualKey.Right, 1, 0), (VirtualKey.Up, 0, -1), (VirtualKey.Down, 0, 1) })
        {
            Key(key, VirtualKeyModifiers.None, () => { if (Screen == Screen.Report) MoveSelected(dx, dy); });
            Key(key, VirtualKeyModifiers.Shift, () => { if (Screen == Screen.Report) MoveSelected(dx * 10, dy * 10); });
        }
        Root.KeyboardAcceleratorPlacementMode = KeyboardAcceleratorPlacementMode.Hidden;
    }

    async Task ShortcutsAsync()
    {
        var rows = new (string, string)[]
        {
            ("Ctrl+N / Ctrl+O", "New report / open"), ("Ctrl+S / Ctrl+Shift+S", "Save / save as"), ("Ctrl+E", "Export page as PNG"),
            ("Ctrl+Shift+G", "Get data"), ("Ctrl+Shift+N", "New page"), ("Ctrl+Shift+M", "New measure"),
            ("Ctrl+Z / Ctrl+Y", "Undo / redo"), ("Ctrl+C / Ctrl+V / Ctrl+D", "Copy / paste / duplicate visual"),
            ("Delete", "Delete visual"), ("Arrow keys (Shift)", "Move visual by 1 (10)"), ("Escape", "Clear selection and cross-filter"),
            ("Ctrl+1 / 2 / 3", "Report / data / model"),
        };
        var g = new Grid { ColumnSpacing = 24, RowSpacing = 6 };
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        g.ColumnDefinitions.Add(new ColumnDefinition());
        for (int i = 0; i < rows.Length; i++)
        {
            g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            var k = new TextBlock { Text = rows[i].Item1, FontWeight = Microsoft.UI.Text.FontWeights.SemiBold };
            var t = new TextBlock { Text = rows[i].Item2 };
            Grid.SetRow(k, i); Grid.SetRow(t, i); Grid.SetColumn(t, 1);
            g.Children.Add(k); g.Children.Add(t);
        }
        await new ContentDialog { XamlRoot = Root.XamlRoot, Title = "Keyboard shortcuts", Content = g, CloseButtonText = "Close", DefaultButton = ContentDialogButton.Close }.ShowAsync();
    }

    async Task AboutAsync()
    {
        var version = Core.Call("version").S("version");
        var text = new TextBlock { Text = $"Version {version}\nOpen source app for exploring data and building interactive reports.\nMIT licence.", TextWrapping = TextWrapping.Wrap };
        await new ContentDialog { XamlRoot = Root.XamlRoot, Title = "DataDive", Content = text, CloseButtonText = "Close" }.ShowAsync();
    }

    // ---------- files ----------

    async Task<string?> PickOpenAsync(params string[] types)
    {
        var p = new FileOpenPicker { SuggestedStartLocation = PickerLocationId.DocumentsLibrary };
        foreach (var t in types) p.FileTypeFilter.Add(t);
        WinRT.Interop.InitializeWithWindow.Initialize(p, Hwnd);
        return (await p.PickSingleFileAsync())?.Path;
    }

    async Task<string?> PickSaveAsync(string name, string ext, string description)
    {
        var p = new FileSavePicker { SuggestedStartLocation = PickerLocationId.DocumentsLibrary, SuggestedFileName = name };
        p.FileTypeChoices.Add(description, new List<string> { ext });
        WinRT.Interop.InitializeWithWindow.Initialize(p, Hwnd);
        return (await p.PickSaveFileAsync())?.Path;
    }

    /// Ask whether to save first; true if the report may be replaced.
    async Task<bool> ConfirmDiscardAsync()
    {
        if (!Info.B("modified")) return true;
        var d = new ContentDialog
        {
            XamlRoot = Root.XamlRoot, Title = "Save changes to the report?", Content = "Your changes are lost if you don't save them.",
            PrimaryButtonText = "Save", SecondaryButtonText = "Don't save", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Primary,
        };
        var r = await d.ShowAsync();
        if (r == ContentDialogResult.Primary) return await SaveAsync(false);
        return r == ContentDialogResult.Secondary;
    }

    async Task OpenDialogAsync()
    {
        if (!await ConfirmDiscardAsync()) return;
        if (await PickOpenAsync(".dive") is { } path) Open(path);
    }

    void Open(string path)
    {
        if (Run("open", new { path }) == null) return;
        ShowPage(0);
        Say($"Opened {Path.GetFileName(path)}");
    }

    async Task<bool> SaveAsync(bool ask)
    {
        var path = Info.S("path");
        if (ask || path.Length == 0)
        {
            path = await PickSaveAsync(Info.S("name"), ".dive", "DataDive report") ?? "";
            if (path.Length == 0) return false;
        }
        if (Run("save", new { path }) == null) return false;
        Say("Saved");
        return true;
    }

    async Task GetDataAsync()
    {
        var p = new FileOpenPicker { SuggestedStartLocation = PickerLocationId.DocumentsLibrary };
        foreach (var t in new[] { ".csv", ".tsv", ".txt" }) p.FileTypeFilter.Add(t);
        WinRT.Interop.InitializeWithWindow.Initialize(p, Hwnd);
        var files = await p.PickMultipleFilesAsync();
        if (files.Count > 0) ImportCsv(files.Select(f => f.Path).ToList());
    }

    void ImportCsv(List<string> paths)
    {
        var arr = new JsonArray();
        foreach (var p in paths) arr.Add(p);
        if (Run("import_csv", new JsonObject { ["paths"] = arr }) is not { } d) return;
        var added = d.A("added").Items().Select(x => x.Str()).ToList();
        if (added.Count > 0) Show(Screen.Data, added[^1]);
        Say("Loaded: " + string.Join(", ", added));
    }

    async Task ImportLayoutAsync()
    {
        if (await PickOpenAsync(".pbix") is not { } path) return;
        if (Run("import_pbix", new { path }) is { } d)
        {
            ShowPage((int)d.D("first"));
            Say(d.S("message"));
        }
    }

    async Task ExportPngAsync()
    {
        Show(Screen.Report);
        var path = await PickSaveAsync(Page.S("name"), ".png", "PNG picture");
        if (path == null) return;
        await SavePngAsync(_report.PageElement, path);
        Say("Exported");
    }

    static async Task SavePngAsync(UIElement element, string path)
    {
        var rtb = new RenderTargetBitmap();
        await rtb.RenderAsync(element);
        var pixels = await rtb.GetPixelsAsync();
        using var stream = new InMemoryRandomAccessStream();
        var enc = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, stream);
        enc.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, (uint)rtb.PixelWidth, (uint)rtb.PixelHeight, 96, 96, pixels.ToArray());
        await enc.FlushAsync();
        stream.Seek(0);
        var bytes = new byte[stream.Size];
        using (var reader = new DataReader(stream)) { await reader.LoadAsync((uint)stream.Size); reader.ReadBytes(bytes); }
        Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(path))!);
        await File.WriteAllBytesAsync(path, bytes);
    }

    async void OnClosing(AppWindow sender, AppWindowClosingEventArgs args)
    {
        if (_closeConfirmed || !Info.B("modified")) return;
        args.Cancel = true;
        if (await ConfirmDiscardAsync())
        {
            _closeConfirmed = true;
            Close();
        }
    }

    // ---------- drag and drop ----------

    void Root_DragOver(object sender, DragEventArgs e)
    {
        if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
        e.AcceptedOperation = DataPackageOperation.Copy;
        e.DragUIOverride.Caption = "Open report or get data";
    }

    async void Root_Drop(object sender, DragEventArgs e)
    {
        if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
        var paths = (await e.DataView.GetStorageItemsAsync()).Select(i => i.Path).ToList();
        if (paths.FirstOrDefault(p => p.EndsWith(".dive", StringComparison.OrdinalIgnoreCase)) is { } dive)
        {
            if (await ConfirmDiscardAsync()) Open(dive);
            return;
        }
        var csv = paths.Where(p => new[] { ".csv", ".tsv", ".txt" }.Any(x => p.EndsWith(x, StringComparison.OrdinalIgnoreCase))).ToList();
        if (csv.Count == 0) Say("Drop a .dive report or a CSV file", false);
        else ImportCsv(csv);
    }

    // ---------- toast ----------

    public void Say(string text, bool ok = true)
    {
        ToastText.Text = text;
        ToastIcon.Glyph = ok ? "" : "";
        ToastIcon.Foreground = (Brush)Application.Current.Resources[ok ? "SystemFillColorSuccessBrush" : "SystemFillColorCriticalBrush"];
        ToastBar.Visibility = Visibility.Visible;
        Microsoft.UI.Xaml.Automation.Peers.FrameworkElementAutomationPeer.FromElement(ToastText)?
            .RaiseNotificationEvent(Microsoft.UI.Xaml.Automation.Peers.AutomationNotificationKind.Other,
                Microsoft.UI.Xaml.Automation.Peers.AutomationNotificationProcessing.ImportantMostRecent, text, "toast");
        _toastTimer?.Stop();
        _toastTimer = DispatcherQueue.CreateTimer();
        _toastTimer.Interval = TimeSpan.FromSeconds(ok ? 3 : 6);
        _toastTimer.Tick += (t, _) => { ToastBar.Visibility = Visibility.Collapsed; t.Stop(); };
        _toastTimer.Start();
    }

    // ---------- screenshot test mode ----------

    public void ShowInBackground()
    {
        AppWindow.Show(false);
        SetWindowPos(Hwnd, new IntPtr(1), 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010);
    }

    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);

    /// --screenshot: DATADIVE_VIEW (report, data, model, measure, fields), DATADIVE_PAGE, DATADIVE_SELECT.
    async Task CaptureAsync(string path)
    {
        await Task.Delay(500);
        string Env(string k) => Environment.GetEnvironmentVariable(k) ?? "";
        if (int.TryParse(Env("DATADIVE_PAGE"), out var p)) ShowPage(p);
        if (int.TryParse(Env("DATADIVE_SELECT"), out var s) && Page.A("visuals").Count > s) Select((long)Page.A("visuals")[s]!["visual"].D("id"));
        UIElement target = Root;
        switch (Env("DATADIVE_VIEW"))
        {
            case "data": if (Info.A("tables").Items().FirstOrDefault() is { } t) Show(Screen.Data, t.S("name")); break;
            case "model": Show(Screen.Model); break;
            case "fields": _inspector.ShowFields(); break;
            case "measure":
                _ = MeasureDialog.ShowAsync(this, 0);
                break;
        }
        await Task.Delay(1800);
        if (Env("DATADIVE_VIEW") == "measure" && VisualTreeHelper.GetOpenPopupsForXamlRoot(Root.XamlRoot).FirstOrDefault()?.Child is UIElement popup)
            target = popup;
        Root.Background = (Brush)Application.Current.Resources["SolidBackgroundFillColorBaseBrush"];
        await Task.Delay(300);
        await SavePngAsync(target, path);
        Application.Current.Exit();
    }
}
