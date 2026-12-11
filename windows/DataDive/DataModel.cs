// Data view (rows of a table), model view (diagram, relationships, measures) and the measure editor.
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;

namespace DataDive;

static class Res
{
    public static Brush B(string key) => (Brush)Application.Current.Resources[key];
    public static Style S(string key) => (Style)Application.Current.Resources[key];
}

// ---------------------------------------------------------------- data

public sealed class DataView : Grid
{
    const int PageRows = 200;
    readonly MainWindow _w;
    readonly ScrollViewer _scroll = new() { HorizontalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollMode = ScrollMode.Auto };
    readonly TextBlock _status = new() { VerticalAlignment = VerticalAlignment.Center };
    readonly Button _prev = new() { Content = new FontIcon { Glyph = "", FontSize = 12 } };
    readonly Button _next = new() { Content = new FontIcon { Glyph = "", FontSize = 12 } };
    string _table = "";
    int _offset;

    public DataView(MainWindow w)
    {
        _w = w;
        RowDefinitions.Add(new RowDefinition());
        RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        Children.Add(_scroll);
        var bar = new Grid { Padding = new Thickness(16, 8, 16, 8), ColumnSpacing = 8, BorderThickness = new Thickness(0, 1, 0, 0), BorderBrush = Res.B("DividerStrokeColorDefaultBrush") };
        bar.ColumnDefinitions.Add(new ColumnDefinition());
        bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        _status.Foreground = Res.B("TextFillColorSecondaryBrush");
        bar.Children.Add(_status);
        var remove = new Button { Content = "Remove table" };
        remove.Click += async (_, _) =>
        {
            var d = new ContentDialog
            {
                XamlRoot = XamlRoot, Title = $"Remove table “{_table}”?", Content = "Visuals that use it show a message until you pick other fields. You can undo this.",
                PrimaryButtonText = "Remove", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Close,
            };
            if (await d.ShowAsync() == ContentDialogResult.Primary) _w.Run("table_remove", new { table = _table });
        };
        SetColumn(remove, 1);
        bar.Children.Add(remove);
        ToolTipService.SetToolTip(_prev, "Previous rows");
        AutomationProperties.SetName(_prev, "Previous rows");
        ToolTipService.SetToolTip(_next, "Next rows");
        AutomationProperties.SetName(_next, "Next rows");
        _prev.Click += (_, _) => { _offset = Math.Max(0, _offset - PageRows); Load(); };
        _next.Click += (_, _) => { _offset += PageRows; Load(); };
        SetColumn(_prev, 2);
        SetColumn(_next, 3);
        bar.Children.Add(_prev);
        bar.Children.Add(_next);
        SetRow(bar, 1);
        Children.Add(bar);
    }

    public void Show(string table)
    {
        if (table != _table) { _table = table; _offset = 0; }
        Load();
    }

    void Load()
    {
        JsonNode? d;
        try { d = Core.Call("table_rows", new { table = _table, offset = _offset, limit = PageRows }); }
        catch (CoreException e) { _status.Text = e.Message; return; }
        var total = (int)d.D("total");
        var off = (int)d.D("offset");
        var cols = d.A("columns").Items().ToList();
        var rows = d.A("rows").Items().ToList();
        var grid = new Grid { Margin = new Thickness(16, 4, 16, 12) };
        for (int i = 0; i < cols.Count; i++) grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        for (int i = 0; i < cols.Count; i++)
        {
            var num = cols[i].B("numeric");
            var h = new TextBlock { Text = $"{(num ? "#" : "Aa")}  {cols[i].S("name")}", FontWeight = Microsoft.UI.Text.FontWeights.SemiBold, Margin = new Thickness(10, 6, 10, 6), TextAlignment = num ? TextAlignment.Right : TextAlignment.Left, HorizontalAlignment = num ? HorizontalAlignment.Right : HorizontalAlignment.Left };
            SetColumn(h, i);
            grid.Children.Add(h);
        }
        for (int r = 0; r < rows.Count; r++)
        {
            grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            if (r % 2 == 1)
            {
                var stripe = new Rectangle { Fill = Res.B("SubtleFillColorSecondaryBrush") };
                SetRow(stripe, r + 1);
                SetColumnSpan(stripe, Math.Max(1, cols.Count));
                grid.Children.Add(stripe);
            }
            var cells = rows[r] as JsonArray ?? new JsonArray();
            for (int i = 0; i < cols.Count; i++)
            {
                var num = cols[i].B("numeric");
                var t = new TextBlock { Text = i < cells.Count ? cells[i].Str() : "", Margin = new Thickness(10, 3, 10, 3), MaxWidth = 320, TextTrimming = TextTrimming.CharacterEllipsis, IsTextSelectionEnabled = true, HorizontalAlignment = num ? HorizontalAlignment.Right : HorizontalAlignment.Left };
                SetRow(t, r + 1);
                SetColumn(t, i);
                grid.Children.Add(t);
            }
        }
        _scroll.Content = grid;
        var end = Math.Min(off + rows.Count, total);
        _status.Text = $"{_table}: rows {(total == 0 ? 0 : off + 1)}–{end} of {total:N0}, {cols.Count} columns";
        _prev.IsEnabled = off > 0;
        _next.IsEnabled = end < total;
    }
}

// ---------------------------------------------------------------- model

public sealed class ModelView : Grid
{
    const double BoxW = 190, RowH = 20, HeadH = 30;
    readonly MainWindow _w;
    readonly Canvas _diagram = new();
    readonly Viewbox _box;
    readonly StackPanel _side = new() { Spacing = 6, Padding = new Thickness(16, 8, 16, 20) };

    public ModelView(MainWindow w)
    {
        _w = w;
        ColumnDefinitions.Add(new ColumnDefinition());
        ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(400) });
        Background = Res.B("SolidBackgroundFillColorTertiaryBrush");
        _box = new Viewbox { Stretch = Stretch.Uniform, StretchDirection = StretchDirection.DownOnly, Margin = new Thickness(20), Child = _diagram, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top };
        AutomationProperties.SetName(_diagram, "Model diagram: drag tables to arrange them");
        Children.Add(_box);
        var scroll = new ScrollViewer { Content = _side, Background = Res.B("LayerFillColorDefaultBrush"), BorderThickness = new Thickness(1, 0, 0, 0), BorderBrush = Res.B("DividerStrokeColorDefaultBrush") };
        SetColumn(scroll, 1);
        Children.Add(scroll);
    }

    static double BoxH(JsonNode t) => HeadH + 8 + t.A("columns").Count * RowH;

    public void Build()
    {
        DrawDiagram();
        BuildSide();
    }

    void DrawDiagram()
    {
        _diagram.Children.Clear();
        var tables = _w.Info.A("tables").Items().ToList();
        var pos = tables.ToDictionary(t => t.S("name"), t => new Point(t["pos"]?[0].D() ?? 0, t["pos"]?[1].D() ?? 0));
        double mw = 1, mh = 1;
        foreach (var t in tables) { var p = pos[t.S("name")]; mw = Math.Max(mw, p.X + BoxW); mh = Math.Max(mh, p.Y + BoxH(t)); }
        _diagram.Width = mw + 10;
        _diagram.Height = mh + 10;
        double ColY(JsonNode t, string col)
        {
            var i = t.A("columns").Items().ToList().FindIndex(c => c.S("name") == col);
            return pos[t.S("name")].Y + HeadH + 4 + Math.Max(0, i) * RowH + RowH / 2;
        }
        var lines = new List<(Microsoft.UI.Xaml.Shapes.Path Path, string From, string To, JsonNode Rel)>();
        foreach (var r in _w.Info.A("relationships").Items())
        {
            var path = new Microsoft.UI.Xaml.Shapes.Path { Stroke = Res.B("AccentFillColorDefaultBrush"), StrokeThickness = 1.6, IsHitTestVisible = false };
            _diagram.Children.Add(path);
            lines.Add((path, r.S("from_table"), r.S("to_table"), r));
        }
        void Route()
        {
            foreach (var (path, from, to, r) in lines)
            {
                if (!pos.ContainsKey(from) || !pos.ContainsKey(to)) continue;
                var ft = tables.First(t => t.S("name") == from);
                var tt = tables.First(t => t.S("name") == to);
                var right = pos[to].X > pos[from].X;
                var a = new Point(pos[from].X + (right ? BoxW : 0), ColY(ft, r.S("from_col")));
                var b = new Point(pos[to].X + (right ? 0 : BoxW), ColY(tt, r.S("to_col")));
                var mid = (a.X + b.X) / 2;
                var fig = new PathFigure { StartPoint = a };
                fig.Segments.Add(new BezierSegment { Point1 = new Point(mid, a.Y), Point2 = new Point(mid, b.Y), Point3 = b });
                var g = new PathGeometry();
                g.Figures.Add(fig);
                path.Data = g;
            }
        }
        Route();
        foreach (var t in tables)
        {
            var name = t.S("name");
            var panel = new StackPanel();
            panel.Children.Add(new Border
            {
                Height = HeadH, Background = Res.B("AccentFillColorSecondaryBrush"), Padding = new Thickness(10, 0, 10, 0), CornerRadius = new CornerRadius(6, 6, 0, 0),
                Child = new TextBlock { Text = name, FontWeight = Microsoft.UI.Text.FontWeights.SemiBold, VerticalAlignment = VerticalAlignment.Center, Foreground = Res.B("TextOnAccentFillColorPrimaryBrush") },
            });
            var cols = new StackPanel { Padding = new Thickness(10, 4, 10, 4) };
            foreach (var c in t.A("columns").Items())
                cols.Children.Add(new StackPanel
                {
                    Orientation = Orientation.Horizontal, Spacing = 8, Height = RowH,
                    Children = { new TextBlock { Text = c.B("numeric") ? "#" : "Aa", Width = 18, FontSize = 11, Foreground = Res.B("TextFillColorTertiaryBrush"), VerticalAlignment = VerticalAlignment.Center }, new TextBlock { Text = c.S("name"), FontSize = 12, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis, MaxWidth = BoxW - 50 } },
                });
            panel.Children.Add(cols);
            var box = new Border
            {
                Width = BoxW, Child = panel, CornerRadius = new CornerRadius(6), BorderThickness = new Thickness(1),
                BorderBrush = Res.B("CardStrokeColorDefaultBrush"), Background = Res.B("CardBackgroundFillColorDefaultBrush"),
                ManipulationMode = ManipulationModes.TranslateX | ManipulationModes.TranslateY,
            };
            AutomationProperties.SetName(box, $"Table {name}");
            Canvas.SetLeft(box, pos[name].X);
            Canvas.SetTop(box, pos[name].Y);
            box.ManipulationDelta += (_, e) =>
            {
                var p = pos[name];
                pos[name] = new Point(Math.Max(0, p.X + e.Delta.Translation.X), Math.Max(0, p.Y + e.Delta.Translation.Y));
                Canvas.SetLeft(box, pos[name].X);
                Canvas.SetTop(box, pos[name].Y);
                Route();
            };
            box.ManipulationCompleted += (_, _) => _w.Run("table_move", new { table = name, x = pos[name].X, y = pos[name].Y });
            _diagram.Children.Add(box);
        }
    }

    void BuildSide()
    {
        _side.Children.Clear();
        TextBlock Heading(string t) => new() { Text = t, Style = Res.S("BodyStrongTextBlockStyle"), Margin = new Thickness(0, 14, 0, 4) };
        Button Icon(string glyph, string tip, Action a)
        {
            var b = new Button { Content = new FontIcon { Glyph = glyph, FontSize = 13 }, Padding = new Thickness(6), Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), BorderThickness = new Thickness(0), VerticalAlignment = VerticalAlignment.Center };
            ToolTipService.SetToolTip(b, tip);
            AutomationProperties.SetName(b, tip);
            b.Click += (_, _) => a();
            return b;
        }
        Grid Line(string title, string sub, params Button[] buttons)
        {
            var g = new Grid { Padding = new Thickness(12, 6, 6, 6), CornerRadius = new CornerRadius(6), Background = Res.B("CardBackgroundFillColorDefaultBrush"), BorderBrush = Res.B("CardStrokeColorDefaultBrush"), BorderThickness = new Thickness(1) };
            g.ColumnDefinitions.Add(new ColumnDefinition());
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            g.Children.Add(new StackPanel { Children = { new TextBlock { Text = title, TextTrimming = TextTrimming.CharacterEllipsis }, new TextBlock { Text = sub, FontSize = 12, Foreground = Res.B("TextFillColorSecondaryBrush"), TextTrimming = TextTrimming.CharacterEllipsis, FontFamily = new FontFamily("Cascadia Mono, Consolas") } } });
            var bs = new StackPanel { Orientation = Orientation.Horizontal };
            foreach (var b in buttons) bs.Children.Add(b);
            SetColumn(bs, 1);
            g.Children.Add(bs);
            return g;
        }
        _side.Children.Add(Heading("Relationships"));
        var rels = _w.Info.A("relationships").Items().ToList();
        if (rels.Count == 0) _side.Children.Add(new TextBlock { Text = "No relationships yet", Foreground = Res.B("TextFillColorSecondaryBrush") });
        for (int i = 0; i < rels.Count; i++)
        {
            var idx = i;
            var r = rels[i];
            _side.Children.Add(Line($"{r.S("from_table")}[{r.S("from_col")}]", $"→ {r.S("to_table")}[{r.S("to_col")}]", Icon("", "Remove relationship", () => _w.Run("relationship_remove", new { index = idx }))));
        }
        _side.Children.Add(Heading("New relationship"));
        var cols = _w.Info.A("tables").Items().SelectMany(t => t.A("columns").Items().Select(c => (T: t.S("name"), C: c.S("name")))).ToList();
        var many = new ComboBox { Header = "Many side", HorizontalAlignment = HorizontalAlignment.Stretch };
        var one = new ComboBox { Header = "One side", HorizontalAlignment = HorizontalAlignment.Stretch };
        foreach (var (t, c) in cols) { many.Items.Add($"{t}[{c}]"); one.Items.Add($"{t}[{c}]"); }
        if (cols.Count > 0) many.SelectedIndex = 0;
        if (cols.Count > 1) one.SelectedIndex = 1;
        var add = new Button { Content = "Add relationship", Margin = new Thickness(0, 4, 0, 0) };
        add.Click += (_, _) =>
        {
            if (many.SelectedIndex < 0 || one.SelectedIndex < 0) return;
            var (ft, fc) = cols[many.SelectedIndex];
            var (tt, tc) = cols[one.SelectedIndex];
            _w.Run("relationship_add", new { from_table = ft, from_col = fc, to_table = tt, to_col = tc });
        };
        _side.Children.Add(many);
        _side.Children.Add(one);
        _side.Children.Add(add);
        _side.Children.Add(new TextBlock { Text = "Each row of the many side (e.g. Sales) points to one row of the one side (e.g. Products). Columns with the same name are linked automatically when you get data.", TextWrapping = TextWrapping.Wrap, Style = Res.S("CaptionTextBlockStyle"), Foreground = Res.B("TextFillColorSecondaryBrush") });

        _side.Children.Add(Heading("Measures"));
        var measures = _w.Info.A("measures").Items().ToList();
        for (int i = 0; i < measures.Count; i++)
        {
            var idx = i;
            _side.Children.Add(Line(measures[i].S("name"), measures[i].S("formula"),
                Icon("", "Edit measure", async () => await MeasureDialog.ShowAsync(_w, idx)),
                Icon("", "Delete measure", () => _w.Run("measure_remove", new { index = idx }))));
        }
        var nm = new Button { Content = "New measure …", Margin = new Thickness(0, 4, 0, 0) };
        nm.Click += async (_, _) => await MeasureDialog.ShowAsync(_w, null);
        _side.Children.Add(nm);
    }
}

// ---------------------------------------------------------------- measure editor

public static class MeasureDialog
{
    static readonly (string, string)[] Functions =
    {
        ("SUM(Table[Column])", "Adds up a column"), ("AVERAGE(Table[Column])", "Mean of a column"),
        ("MIN / MAX(Table[Column])", "Smallest / largest value"), ("COUNT(Table[Column])", "Number of values"),
        ("DISTINCTCOUNT(Table[Column])", "Number of different values"), ("COUNTROWS(Table)", "Number of rows"),
        ("DIVIDE(a, b)", "a / b, empty when b is 0"), ("[Measure]", "Use another measure"), ("+ − × ÷ ( )", "Arithmetic"),
    };

    /// Edit a measure (index) or create one (null).
    public static async Task ShowAsync(MainWindow w, int? index)
    {
        var measures = w.Info.A("measures").Items().ToList();
        var m = index is int i && i < measures.Count ? measures[i] : new JsonObject { ["name"] = "", ["formula"] = "", ["fmt"] = "Number" };
        var formats = w.Types.A("formats").Items().ToList();
        var name = new TextBox { Header = "Name", Text = m.S("name") };
        var fmt = new ComboBox { Header = "Format", MinWidth = 200 };
        foreach (var f in formats) fmt.Items.Add(f.S("label"));
        fmt.SelectedIndex = Math.Max(0, formats.FindIndex(f => f.S("value") == m.S("fmt")));
        var formula = new TextBox { Text = m.S("formula"), AcceptsReturn = true, TextWrapping = TextWrapping.Wrap, MinHeight = 110, FontFamily = new FontFamily("Cascadia Mono, Consolas"), IsSpellCheckEnabled = false };
        AutomationProperties.SetName(formula, "Formula");
        var result = new TextBlock { TextWrapping = TextWrapping.Wrap, Foreground = Res.B("TextFillColorSecondaryBrush") };
        void Check()
        {
            if (formula.Text.Trim().Length == 0) { result.Text = "Type a formula, for example SUM(Sales[Revenue])"; return; }
            var fv = fmt.SelectedIndex >= 0 ? formats[fmt.SelectedIndex].S("value") : "Number";
            try
            {
                var r = Core.Call("measure_check", new { formula = formula.Text, fmt = fv });
                result.Text = r.B("ok") ? $"✓ Result: {r.S("text")}" : $"⚠ {r.S("error")}";
            }
            catch (CoreException e) { result.Text = "⚠ " + e.Message; }
        }
        formula.TextChanged += (_, _) => Check();
        fmt.SelectionChanged += (_, _) => Check();
        Check();
        var funcs = new Grid { ColumnSpacing = 16, RowSpacing = 4 };
        funcs.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        funcs.ColumnDefinitions.Add(new ColumnDefinition());
        for (int k = 0; k < Functions.Length; k++)
        {
            funcs.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            var a = new TextBlock { Text = Functions[k].Item1, FontFamily = new FontFamily("Cascadia Mono, Consolas"), IsTextSelectionEnabled = true };
            var b = new TextBlock { Text = Functions[k].Item2, Foreground = Res.B("TextFillColorSecondaryBrush") };
            Grid.SetRow(a, k); Grid.SetRow(b, k); Grid.SetColumn(b, 1);
            funcs.Children.Add(a); funcs.Children.Add(b);
        }
        var content = new StackPanel
        {
            Spacing = 12, Width = 440,
            Children = { name, fmt, new TextBlock { Text = "Formula", Margin = new Thickness(0, 0, 0, -8) }, formula, result, new Expander { Header = "Functions", Content = funcs, HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Stretch } },
        };
        var d = new ContentDialog
        {
            XamlRoot = w.XamlRootOf, Title = index != null ? "Edit measure" : "New measure", Content = new ScrollViewer { Content = content },
            PrimaryButtonText = "Save", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Primary,
        };
        if (index != null) d.SecondaryButtonText = "Delete";
        d.PrimaryButtonClick += (_, e) =>
        {
            var fv = fmt.SelectedIndex >= 0 ? formats[fmt.SelectedIndex].S("value") : "Number";
            var args = new JsonObject { ["name"] = name.Text, ["formula"] = formula.Text, ["fmt"] = fv };
            if (index != null) args["index"] = index;
            try { Core.Call("measure_save", args); }
            catch (CoreException ex) { result.Text = "⚠ " + ex.Message; e.Cancel = true; }
        };
        var r = await d.ShowAsync();
        if (r == ContentDialogResult.Secondary && index != null) w.Run("measure_remove", new { index });
        else if (r == ContentDialogResult.Primary) w.Refresh();
    }
}
