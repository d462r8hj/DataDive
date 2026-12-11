// Right-hand inspector: page settings, visual settings (fields and format) and the field list.
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace DataDive;

public sealed class Inspector : Grid
{
    readonly MainWindow _w;
    readonly SelectorBar _tabs = new();
    readonly SelectorBarItem _formatTab = new() { Text = "Format", IsSelected = true, Icon = new FontIcon { Glyph = "" } };
    readonly SelectorBarItem _fieldsTab = new() { Text = "Fields", Icon = new FontIcon { Glyph = "" } };
    readonly StackPanel _settings = new() { Spacing = 6, Padding = new Thickness(14, 8, 14, 20) };
    readonly StackPanel _fields = new() { Spacing = 0, Padding = new Thickness(8, 0, 8, 12) };
    readonly ScrollViewer _settingsScroll, _fieldsScroll;
    readonly TextBox _search = new() { PlaceholderText = "Search fields", Margin = new Thickness(10, 4, 10, 6) };
    readonly Grid _fieldsPage = new();
    bool _building;

    public Inspector(MainWindow w)
    {
        _w = w;
        RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        RowDefinitions.Add(new RowDefinition());
        _tabs.Items.Add(_formatTab);
        _tabs.Items.Add(_fieldsTab);
        _tabs.SelectionChanged += (_, _) => ShowTab();
        Children.Add(_tabs);
        _settingsScroll = new ScrollViewer { Content = _settings };
        _fieldsScroll = new ScrollViewer { Content = _fields };
        _fieldsPage.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        _fieldsPage.RowDefinitions.Add(new RowDefinition());
        _fieldsPage.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        _fieldsPage.Children.Add(_search);
        SetRow(_fieldsScroll, 1);
        _fieldsPage.Children.Add(_fieldsScroll);
        var hint = new TextBlock { Text = "Click a field to add it to the selected visual or take it out.", TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 6, 12, 10), Style = (Style)Application.Current.Resources["CaptionTextBlockStyle"], Foreground = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"] };
        SetRow(hint, 2);
        _fieldsPage.Children.Add(hint);
        SetRow(_settingsScroll, 1);
        SetRow(_fieldsPage, 1);
        Children.Add(_settingsScroll);
        Children.Add(_fieldsPage);
        _search.TextChanged += (_, _) => FillFields();
        ShowTab();
    }

    void ShowTab()
    {
        var fields = _tabs.SelectedItem == _fieldsTab;
        _settingsScroll.Visibility = fields ? Visibility.Collapsed : Visibility.Visible;
        _fieldsPage.Visibility = fields ? Visibility.Visible : Visibility.Collapsed;
    }

    public void ShowFields()
    {
        _tabs.SelectedItem = _fieldsTab;
        ShowTab();
    }

    public void Build()
    {
        _building = true;
        _settings.Children.Clear();
        if (_w.SelectedVisual is { } r) VisualSettings(r);
        else PageSettings();
        FillFields();
        _building = false;
    }

    // ---------- helpers ----------

    static TextBlock Heading(string text) => new() { Text = text, Style = (Style)Application.Current.Resources["BodyStrongTextBlockStyle"], Margin = new Thickness(0, 14, 0, 2) };

    static TextBlock Hint(string text) => new() { Text = text, TextWrapping = TextWrapping.Wrap, Foreground = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"], Style = (Style)Application.Current.Resources["CaptionTextBlockStyle"] };

    /// A label on the left, a control on the right.
    static Grid Row(string label, FrameworkElement control)
    {
        var g = new Grid { ColumnSpacing = 12, MinHeight = 36 };
        g.ColumnDefinitions.Add(new ColumnDefinition());
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        g.Children.Add(new TextBlock { Text = label, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis });
        control.VerticalAlignment = VerticalAlignment.Center;
        SetColumn(control, 1);
        AutomationProperties.SetName(control, label);
        g.Children.Add(control);
        return g;
    }

    ComboBox Combo(IEnumerable<string> items, int selected, Action<int> changed)
    {
        var c = new ComboBox { MinWidth = 140 };
        foreach (var i in items) c.Items.Add(i);
        c.SelectedIndex = selected;
        c.SelectionChanged += (_, _) => { if (!_building && c.SelectedIndex >= 0) changed(c.SelectedIndex); };
        return c;
    }

    ToggleSwitch Toggle(bool on, Action<bool> changed)
    {
        var t = new ToggleSwitch { IsOn = on, OnContent = "", OffContent = "", MinWidth = 0 };
        t.Toggled += (_, _) => { if (!_building) changed(t.IsOn); };
        return t;
    }

    /// A text box that applies on Enter or when it loses the focus.
    static TextBox Entry(string text, string placeholder, Action<string> apply)
    {
        var t = new TextBox { Text = text, PlaceholderText = placeholder, MinWidth = 160 };
        var last = text;
        void Apply() { if (t.Text != last) { last = t.Text; apply(t.Text); } }
        t.KeyDown += (_, e) => { if (e.Key == Windows.System.VirtualKey.Enter) { e.Handled = true; Apply(); } };
        t.LostFocus += (_, _) => Apply();
        return t;
    }

    // ---------- page ----------

    void PageSettings()
    {
        var info = _w.Info;
        _settings.Children.Add(Heading("Page"));
        _settings.Children.Add(Row("Name", Entry(_w.Page.S("name"), "Page name", name => _w.Run("page_rename", new { index = _w.PageIndex, name }))));
        _settings.Children.Add(Row("Dark page", Toggle(info.B("dark_page"), on => _w.Run("settings", new { dark_page = on }))));
        var pals = _w.Types.A("palettes").Items().Select(p => p.S("name")).ToList();
        _settings.Children.Add(Row("Colors", Combo(pals, (int)info.D("palette"), i => _w.Run("settings", new { palette = i }))));
        _settings.Children.Add(Row("Currency symbol", Entry(info.S("currency"), "€", c => _w.Run("settings", new { currency = c }))));
        var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Margin = new Thickness(0, 8, 0, 0) };
        var dup = new Button { Content = "Duplicate page" };
        dup.Click += (_, _) => { if (_w.Run("page_duplicate", new { index = _w.PageIndex }) is { } d) _w.ShowPage((int)d.D("index")); };
        var del = new Button { Content = "Delete page", IsEnabled = info.A("pages").Count > 1 };
        del.Click += (_, _) => { if (_w.Run("page_remove", new { index = _w.PageIndex }) is { } d) _w.ShowPage((int)d.D("index")); };
        actions.Children.Add(dup);
        actions.Children.Add(del);
        _settings.Children.Add(actions);

        _settings.Children.Add(Heading("Add a visual"));
        var grid = new VariableSizedWrapGrid { Orientation = Orientation.Horizontal, ItemWidth = 98, ItemHeight = 64, MaximumRowsOrColumns = 3 };
        foreach (var k in _w.Types.A("kinds").Items())
        {
            var kind = k.S("value");
            var b = new Button
            {
                HorizontalAlignment = HorizontalAlignment.Stretch, VerticalAlignment = VerticalAlignment.Stretch, Margin = new Thickness(2),
                Content = new StackPanel { Spacing = 4, Children = { new FontIcon { Glyph = KindGlyph(kind), FontSize = 18 }, new TextBlock { Text = k.S("label"), FontSize = 11, TextTrimming = TextTrimming.CharacterEllipsis, HorizontalAlignment = HorizontalAlignment.Center } } },
            };
            ToolTipService.SetToolTip(b, k.S("label"));
            AutomationProperties.SetName(b, k.S("label"));
            b.Click += (_, _) => _w.AddVisual(kind);
            grid.Children.Add(b);
        }
        _settings.Children.Add(grid);
        _settings.Children.Add(Hint("Select a visual on the page to change its fields and format, or click a field to start a new chart."));
    }

    public static string KindGlyph(string kind) => kind switch
    {
        "ColumnChart" => "",
        "BarChart" => "",
        "LineChart" => "",
        "AreaChart" => "",
        "Donut" => "",
        "Card" => "",
        "Table" => "",
        "Slicer" => "",
        "TextBox" => "",
        _ => "",
    };

    // ---------- visual ----------

    void VisualSettings(JsonObject r)
    {
        var v = r["visual"]!;
        var kind = v.S("kind");
        var id = v.D("id");
        var kinds = _w.Types.A("kinds").Items().ToList();
        _settings.Children.Add(Heading("Visual"));
        _settings.Children.Add(Row("Type", Combo(kinds.Select(k => k.S("label")), kinds.FindIndex(k => k.S("value") == kind), i => _w.UpdateVisual(x => x["kind"] = kinds[i].S("value")))));
        var tables = _w.Info.A("tables").Items().ToList();
        var measures = _w.Info.A("measures").Items().ToList();
        switch (kind)
        {
            case "TextBox":
                _settings.Children.Add(Heading("Text"));
                var tb = new TextBox { Text = v.S("text"), AcceptsReturn = true, TextWrapping = TextWrapping.Wrap, MinHeight = 90 };
                AutomationProperties.SetName(tb, "Text");
                _settings.Children.Add(tb);
                var apply = new Button { Content = "Apply", Margin = new Thickness(0, 4, 0, 0) };
                apply.Click += (_, _) => _w.UpdateVisual(x => x["text"] = tb.Text);
                _settings.Children.Add(apply);
                break;
            case "Slicer":
                _settings.Children.Add(Heading("Field"));
                _settings.Children.Add(FieldButton(v["category"], "Choose field", tables, (t, c) => _w.UpdateVisual(x => { x["category"] = new JsonObject { ["table"] = t, ["column"] = c }; x["slicer_sel"] = new JsonArray(); })));
                if (v.A("slicer_sel").Count > 0)
                {
                    var clear = new Button { Content = "Clear selection", Margin = new Thickness(0, 4, 0, 0) };
                    clear.Click += (_, _) => _w.OnPage("slicer_clear", new JsonObject { ["id"] = id });
                    _settings.Children.Add(clear);
                }
                break;
            case "Card":
                _settings.Children.Add(Heading("Value"));
                ValueWells(v, tables, measures);
                break;
            case "Table":
                _settings.Children.Add(Heading("Columns"));
                var cols = v.A("columns").Items().ToList();
                for (int i = 0; i < cols.Count; i++)
                {
                    var idx = i;
                    _settings.Children.Add(Row($"{cols[i].S("table")} / {cols[i].S("column")}", RemoveButton(() => _w.UpdateVisual(x => { if (x["columns"] is JsonArray a && idx < a.Count) a.RemoveAt(idx); }))));
                }
                _settings.Children.Add(FieldButton(null, "Add column", tables, (t, c) => _w.UpdateVisual(x =>
                {
                    if (x["columns"] is not JsonArray a) { a = new JsonArray(); x["columns"] = a; }
                    if (!a.Items().Any(f => f.S("table") == t && f.S("column") == c)) a.Add(new JsonObject { ["table"] = t, ["column"] = c });
                })));
                _settings.Children.Add(Heading("Values"));
                ValueWells(v, tables, measures);
                break;
            default:
                _settings.Children.Add(Heading("Category"));
                _settings.Children.Add(FieldButton(v["category"], "Choose field", tables, (t, c) => _w.UpdateVisual(x => x["category"] = new JsonObject { ["table"] = t, ["column"] = c })));
                _settings.Children.Add(Heading("Values"));
                ValueWells(v, tables, measures);
                break;
        }
        if (v.S("note").Length > 0) _settings.Children.Add(Hint("Imported layout: " + v.S("note")));
        if (kind != "TextBox") Format(r, v, kind);

        _settings.Children.Add(Heading("Position"));
        foreach (var (label, key) in new[] { ("X", "x"), ("Y", "y"), ("Width", "w"), ("Height", "h") })
        {
            var nb = new NumberBox { Value = Math.Round(v.D(key)), Minimum = 0, Maximum = 1280, SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Compact, SmallChange = 1, LargeChange = 10, MinWidth = 120 };
            nb.ValueChanged += (_, e) =>
            {
                if (_building || double.IsNaN(e.NewValue)) return;
                var a = new JsonObject { ["id"] = id };
                a[key] = e.NewValue;
                _w.OnPage("visual_move", a);
            };
            _settings.Children.Add(Row(label, nb));
        }
        var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Margin = new Thickness(0, 10, 0, 0) };
        var dupB = new Button { Content = "Duplicate" };
        dupB.Click += (_, _) => { if (_w.OnPage("visual_duplicate", new JsonObject { ["id"] = id }) is { } d) _w.Select((long)d.D("id")); };
        var delB = new Button { Content = "Delete" };
        delB.Click += (_, _) => { _w.Selected = null; _w.OnPage("visual_remove", new JsonObject { ["id"] = id }); };
        actions.Children.Add(dupB);
        actions.Children.Add(delB);
        _settings.Children.Add(actions);
    }

    void Format(JsonObject r, JsonNode v, string kind)
    {
        _settings.Children.Add(Heading("Format"));
        _settings.Children.Add(Row("Title", Toggle(v.B("show_title"), on => _w.UpdateVisual(x => x["show_title"] = on))));
        if (v.B("show_title"))
            _settings.Children.Add(Row("Title text", Entry(v.S("title"), r.S("title_hint"), t => _w.UpdateVisual(x => x["title"] = t))));
        if (kind is "ColumnChart" or "BarChart" or "LineChart" or "AreaChart")
            _settings.Children.Add(Row("Data labels", Toggle(v.B("labels"), on => _w.UpdateVisual(x => x["labels"] = on))));
        if (kind is not ("Card" or "Slicer"))
        {
            _settings.Children.Add(Row("Sort by first value", Toggle(v.B("sort_by_value"), on => _w.UpdateVisual(x => x["sort_by_value"] = on))));
            if (v.B("sort_by_value"))
                _settings.Children.Add(Row("Order", Combo(new[] { "Ascending", "Descending" }, v.B("sort_desc") ? 1 : 0, i => _w.UpdateVisual(x => x["sort_desc"] = i == 1))));
            var top = new NumberBox { Value = v.D("top_n"), Minimum = 0, Maximum = 500, SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Compact, MinWidth = 120, PlaceholderText = "all" };
            top.ValueChanged += (_, e) => { if (!_building && !double.IsNaN(e.NewValue)) _w.UpdateVisual(x => x["top_n"] = (long)e.NewValue); };
            _settings.Children.Add(Row("Show top N (0: all)", top));
        }
        var formats = _w.Types.A("formats").Items().ToList();
        var values = v.A("values").Items().ToList();
        for (int i = 0; i < values.Count; i++)
        {
            var idx = i;
            _settings.Children.Add(Row(values[i].S("label"), Combo(formats.Select(f => f.S("label")), Math.Max(0, formats.FindIndex(f => f.S("value") == values[i].S("fmt"))),
                k => _w.UpdateVisual(x => { if (x["values"] is JsonArray a && idx < a.Count && a[idx] is JsonObject o) o["fmt"] = formats[k].S("value"); }))));
        }
        if (kind != "Table")
        {
            var pal = _w.Types.A("palettes").Items().ElementAtOrDefault((int)_w.Info.D("palette"))?.A("colors").Items().Select(c => c.Str()).ToList() ?? new();
            var sw = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 3 };
            for (int i = 0; i < pal.Count; i++)
            {
                var idx = i;
                var selected = (int)v.D("color_offset") % 8 == i;
                var b = new Button
                {
                    Width = 20, Height = 20, Padding = new Thickness(0), MinWidth = 0, MinHeight = 0, CornerRadius = new CornerRadius(4),
                    Background = Colors.Brush(pal[i]), BorderThickness = new Thickness(selected ? 2 : 0),
                    BorderBrush = (Brush)Application.Current.Resources["TextFillColorPrimaryBrush"],
                };
                AutomationProperties.SetName(b, $"Color {i + 1}");
                ToolTipService.SetToolTip(b, $"Color {i + 1}");
                b.Click += (_, _) => _w.UpdateVisual(x => x["color_offset"] = idx);
                sw.Children.Add(b);
            }
            _settings.Children.Add(Row("Color", sw));
        }
    }

    Button RemoveButton(Action a)
    {
        var b = new Button { Content = new FontIcon { Glyph = "", FontSize = 12 }, Padding = new Thickness(6), Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), BorderThickness = new Thickness(0) };
        ToolTipService.SetToolTip(b, "Remove");
        AutomationProperties.SetName(b, "Remove");
        b.Click += (_, _) => a();
        return b;
    }

    /// A button with a menu of every table and its columns.
    static DropDownButton FieldButton(JsonNode? current, string placeholder, List<JsonNode> tables, Action<string, string> pick)
    {
        var label = current is JsonObject ? $"{current.S("table")} / {current.S("column")}" : placeholder;
        var menu = new MenuFlyout();
        foreach (var t in tables)
        {
            var sub = new MenuFlyoutSubItem { Text = t.S("name") };
            foreach (var c in t.A("columns").Items())
            {
                var (tn, cn) = (t.S("name"), c.S("name"));
                var item = new MenuFlyoutItem { Text = cn, Icon = new FontIcon { Glyph = c.B("numeric") ? "" : "" } };
                item.Click += (_, _) => pick(tn, cn);
                sub.Items.Add(item);
            }
            menu.Items.Add(sub);
        }
        var b = new DropDownButton { Content = label, Flyout = menu, HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left };
        AutomationProperties.SetName(b, placeholder);
        return b;
    }

    /// The values of a visual: aggregation (column sums) or measure name with a remove button, then "Add value".
    void ValueWells(JsonNode v, List<JsonNode> tables, List<JsonNode> measures)
    {
        var id = v.D("id");
        var values = v.A("values").Items().ToList();
        for (int i = 0; i < values.Count; i++)
        {
            var idx = i;
            JsonNode? info = null;
            try { info = Core.Call("value_info", new { formula = values[i].S("formula") }); } catch (CoreException) { }
            var g = new Grid { ColumnSpacing = 6, MinHeight = 36 };
            g.ColumnDefinitions.Add(new ColumnDefinition());
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            if (info is JsonObject)
            {
                g.Children.Add(new TextBlock { Text = $"{info.S("column")}  ·  {info.S("table")}", VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis });
                var opts = info.A("options").Items().ToList();
                var combo = Combo(opts.Select(o => o.S("label")), opts.FindIndex(o => o.S("value") == info.S("agg")), k => _w.OnPage("value_agg", new JsonObject { ["id"] = id, ["value"] = idx, ["agg"] = opts[k].S("value") }));
                combo.MinWidth = 100;
                AutomationProperties.SetName(combo, "Aggregation");
                SetColumn(combo, 1);
                g.Children.Add(combo);
            }
            else
            {
                g.Children.Add(new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, VerticalAlignment = VerticalAlignment.Center, Children = { new FontIcon { Glyph = "", FontSize = 12 }, new TextBlock { Text = values[i].S("label"), TextTrimming = TextTrimming.CharacterEllipsis } } });
            }
            var rm = RemoveButton(() => _w.OnPage("value_remove", new JsonObject { ["id"] = id, ["value"] = idx }));
            SetColumn(rm, 2);
            g.Children.Add(rm);
            _settings.Children.Add(g);
        }
        var menu = new MenuFlyout();
        if (measures.Count > 0)
        {
            var ms = new MenuFlyoutSubItem { Text = "Measures" };
            foreach (var m in measures)
            {
                var name = m.S("name");
                var item = new MenuFlyoutItem { Text = name };
                item.Click += (_, _) => _w.OnPage("value_add", new JsonObject { ["id"] = id, ["measure"] = name });
                ms.Items.Add(item);
            }
            menu.Items.Add(ms);
        }
        foreach (var t in tables)
        {
            var sub = new MenuFlyoutSubItem { Text = t.S("name") };
            foreach (var c in t.A("columns").Items())
            {
                var (tn, cn) = (t.S("name"), c.S("name"));
                var item = new MenuFlyoutItem { Text = cn };
                item.Click += (_, _) => _w.OnPage("value_add", new JsonObject { ["id"] = id, ["table"] = tn, ["column"] = cn });
                sub.Items.Add(item);
            }
            menu.Items.Add(sub);
        }
        _settings.Children.Add(new DropDownButton { Content = "Add value", Flyout = menu, Margin = new Thickness(0, 4, 0, 0) });
    }

    // ---------- field list ----------

    /// Every table with its columns, then the measures. Ticks show what the selected visual uses;
    /// a click adds or removes it (or starts a new visual).
    void FillFields()
    {
        _fields.Children.Clear();
        var q = _search.Text.Trim().ToLowerInvariant();
        var r = _w.SelectedVisual;
        var usedFields = r?["uses"].A("fields").Items().Select(f => (f[0].Str(), f[1].Str())).ToHashSet() ?? new();
        var usedMeasures = r?["uses"].A("measures").Items().Select(m => m.Str()).ToHashSet() ?? new();
        CheckBox Check(string label, bool on, Action toggle)
        {
            var c = new CheckBox { Content = label, IsChecked = on, Margin = new Thickness(8, 0, 0, 0), MinHeight = 30, Padding = new Thickness(6, 0, 0, 0) };
            c.Click += (_, _) => toggle();
            return c;
        }
        foreach (var t in _w.Info.A("tables").Items())
        {
            var tname = t.S("name");
            var cols = t.A("columns").Items().Where(c => q.Length == 0 || c.S("name").ToLowerInvariant().Contains(q)).ToList();
            if (cols.Count == 0 && q.Length > 0) continue;
            var panel = new StackPanel();
            foreach (var c in cols)
            {
                var cname = c.S("name");
                var row = new Grid();
                row.ColumnDefinitions.Add(new ColumnDefinition());
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                row.Children.Add(Check(cname, usedFields.Contains((tname, cname)), () =>
                {
                    var a = new JsonObject { ["table"] = tname, ["column"] = cname };
                    if (_w.Selected is long sid) a["id"] = sid;
                    if (_w.OnPage("field_toggle", a) is { } d) _w.Select((long)d.D("id"));
                }));
                var ty = new TextBlock { Text = c.B("numeric") ? "#" : "Aa", Foreground = (Brush)Application.Current.Resources["TextFillColorTertiaryBrush"], VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 6, 0) };
                SetColumn(ty, 1);
                row.Children.Add(ty);
                panel.Children.Add(row);
            }
            var exp = new Expander
            {
                Header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { new FontIcon { Glyph = "", FontSize = 14 }, new TextBlock { Text = tname }, new TextBlock { Text = t.L("rows").ToString("N0"), Foreground = (Brush)Application.Current.Resources["TextFillColorTertiaryBrush"] } } },
                Content = panel, IsExpanded = true, HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Stretch, Margin = new Thickness(0, 4, 0, 0),
            };
            AutomationProperties.SetName(exp, tname);
            _fields.Children.Add(exp);
        }
        var measures = _w.Info.A("measures").Items().ToList();
        var shown = measures.Select((m, i) => (m, i)).Where(x => q.Length == 0 || x.m.S("name").ToLowerInvariant().Contains(q)).ToList();
        if (shown.Count == 0) return;
        var mp = new StackPanel();
        foreach (var (m, i) in shown)
        {
            var name = m.S("name");
            var row = new Grid();
            row.ColumnDefinitions.Add(new ColumnDefinition());
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            var check = Check(name, usedMeasures.Contains(name), () =>
            {
                var a = new JsonObject { ["name"] = name };
                if (_w.Selected is long sid) a["id"] = sid;
                if (_w.OnPage("measure_toggle", a) is { } d) _w.Select((long)d.D("id"));
            });
            ToolTipService.SetToolTip(check, m.S("formula"));
            row.Children.Add(check);
            var edit = new Button { Content = new FontIcon { Glyph = "", FontSize = 12 }, Padding = new Thickness(6), Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), BorderThickness = new Thickness(0) };
            ToolTipService.SetToolTip(edit, "Edit measure");
            AutomationProperties.SetName(edit, $"Edit measure {name}");
            var idx = i;
            edit.Click += async (_, _) => await MeasureDialog.ShowAsync(_w, idx);
            SetColumn(edit, 1);
            row.Children.Add(edit);
            mp.Children.Add(row);
        }
        _fields.Children.Add(new Expander
        {
            Header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { new FontIcon { Glyph = "", FontSize = 14 }, new TextBlock { Text = "Measures" } } },
            Content = mp, IsExpanded = true, HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Stretch, Margin = new Thickness(0, 4, 0, 0),
        });
    }
}
