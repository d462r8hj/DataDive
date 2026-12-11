// The report page: a 1280 × 720 canvas in a Viewbox. Visuals are drawn with XAML shapes and text;
// click selects, cross-filters or toggles slicer values; drag moves, the corner handle resizes.
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;

namespace DataDive;

/// What a click on a part of a visual does.
sealed record Hit(int? Category, string? Choice);

public sealed class ReportView : Grid
{
    const double W = 1280, H = 720;
    readonly MainWindow _w;
    readonly Canvas _page = new() { Width = W, Height = H };
    public UIElement PageElement => _page;

    // dragging
    long _dragId;
    bool _resizing, _moved, _pressed;
    Point _start;
    Hit? _hit;
    FrameworkElement? _dragElement;
    UIElement? _captured;
    Rect _origin;

    public ReportView(MainWindow w)
    {
        _w = w;
        Background = (Brush)Application.Current.Resources["SolidBackgroundFillColorTertiaryBrush"];
        var box = new Viewbox { Stretch = Stretch.Uniform, Margin = new Thickness(16), Child = _page };
        Children.Add(box);
        AutomationProperties.SetName(_page, "Report page");
        _page.PointerPressed += (_, e) =>
        {
            if (ReferenceEquals(e.OriginalSource, _page)) _w.Select(null);
        };
    }

    public void Build()
    {
        _page.Children.Clear();
        var page = _w.Page;
        var th = page["theme"];
        _page.Background = Colors.Brush(th.S("bg"));
        foreach (var r in page.A("visuals").Items())
        {
            var v = r["visual"]!;
            var id = (long)v.D("id");
            var element = DrawVisual(r, th);
            Canvas.SetLeft(element, v.D("x"));
            Canvas.SetTop(element, v.D("y"));
            element.Width = v.D("w");
            element.Height = v.D("h");
            element.Tag = id;
            AutomationProperties.SetName(element, r.S("title").Length > 0 ? r.S("title") : v.S("kind"));
            element.PointerPressed += (s, e) => Pressed(id, (FrameworkElement)s, e, false);
            element.PointerMoved += Moved;
            element.PointerReleased += Released;
            element.PointerCaptureLost += (_, _) => _pressed = false;
            _page.Children.Add(element);
            if (_w.Selected == id)
            {
                var accent = Colors.Brush("#0F766E");
                var outline = new Rectangle { Stroke = accent, StrokeThickness = 2, RadiusX = 6, RadiusY = 6, Width = v.D("w") + 4, Height = v.D("h") + 4, IsHitTestVisible = false };
                Canvas.SetLeft(outline, v.D("x") - 2);
                Canvas.SetTop(outline, v.D("y") - 2);
                _page.Children.Add(outline);
                var handle = new Rectangle { Fill = accent, Width = 12, Height = 12 };
                Canvas.SetLeft(handle, v.D("x") + v.D("w") - 6);
                Canvas.SetTop(handle, v.D("y") + v.D("h") - 6);
                handle.PointerPressed += (s, e) => Pressed(id, element, e, true);
                handle.PointerMoved += Moved;
                handle.PointerReleased += Released;
                _page.Children.Add(handle);
            }
        }
    }

    void Pressed(long id, FrameworkElement element, PointerRoutedEventArgs e, bool resize)
    {
        if (!e.GetCurrentPoint(_page).Properties.IsLeftButtonPressed) return;
        e.Handled = true;
        _pressed = true;
        _dragId = id;
        _resizing = resize;
        _moved = false;
        _start = e.GetCurrentPoint(_page).Position;
        _dragElement = element;
        _origin = new Rect(Canvas.GetLeft(element), Canvas.GetTop(element), element.Width, element.Height);
        _hit = null;
        for (var o = e.OriginalSource as DependencyObject; o != null && o != element; o = VisualTreeHelper.GetParent(o))
            if (o is FrameworkElement { Tag: Hit h }) { _hit = h; break; }
        _captured = (UIElement)e.OriginalSource;
        _captured.CapturePointer(e.Pointer);
    }

    void Moved(object sender, PointerRoutedEventArgs e)
    {
        if (!_pressed || _dragElement == null) return;
        var p = e.GetCurrentPoint(_page).Position;
        double dx = p.X - _start.X, dy = p.Y - _start.Y;
        if (!_moved && Math.Abs(dx) + Math.Abs(dy) < 4) return;
        _moved = true;
        if (_resizing)
        {
            _dragElement.Width = Math.Max(40, _origin.Width + dx);
            _dragElement.Height = Math.Max(24, _origin.Height + dy);
        }
        else
        {
            Canvas.SetLeft(_dragElement, _origin.X + dx);
            Canvas.SetTop(_dragElement, _origin.Y + dy);
        }
    }

    void Released(object sender, PointerRoutedEventArgs e)
    {
        if (!_pressed) return;
        _pressed = false;
        e.Handled = true;
        _captured?.ReleasePointerCaptures();
        var id = _dragId;
        _w.Selected = id;
        if (_moved && _dragElement != null)
        {
            var args = new JsonObject { ["id"] = id };
            if (_resizing) { args["w"] = _dragElement.Width; args["h"] = _dragElement.Height; }
            else { args["x"] = Canvas.GetLeft(_dragElement); args["y"] = Canvas.GetTop(_dragElement); }
            _w.OnPage("visual_move", args);
            return;
        }
        if (_hit?.Category is int i) _w.OnPage("cross", new JsonObject { ["id"] = id, ["index"] = i });
        else if (_hit?.Choice is string c) _w.OnPage("slicer_toggle", new JsonObject { ["id"] = id, ["value"] = c });
        else _w.Refresh();
    }

    // ------------------------------------------------------------ drawing

    static TextBlock Text(string text, double size, string color, bool bold = false, TextAlignment align = TextAlignment.Left, double width = double.NaN)
    {
        var t = new TextBlock
        {
            Text = text, FontSize = Math.Max(6, size), Foreground = Colors.Brush(color), TextTrimming = TextTrimming.CharacterEllipsis,
            TextAlignment = align, IsHitTestVisible = false, TextWrapping = TextWrapping.NoWrap,
        };
        if (bold) t.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
        if (!double.IsNaN(width)) t.Width = Math.Max(1, width);
        return t;
    }

    static void Put(Canvas c, FrameworkElement e, double x, double y)
    {
        Canvas.SetLeft(e, x);
        Canvas.SetTop(e, y);
        c.Children.Add(e);
    }

    /// Text centred vertically on y; for Right/Center alignment x is the right edge / the centre.
    static void Label(Canvas c, string text, double size, string color, double x, double y, TextAlignment align = TextAlignment.Left, double width = 200, bool bold = false)
    {
        var t = Text(text, size, color, bold, align, width);
        var left = align switch { TextAlignment.Right => x - width, TextAlignment.Center => x - width / 2, _ => x };
        Put(c, t, left, y - size * 0.68);
    }

    static double TextWidth(string text, double size) => text.Length * size * 0.56;

    FrameworkElement DrawVisual(JsonNode r, JsonNode? th)
    {
        var v = r["visual"]!;
        var kind = v.S("kind");
        double w = v.D("w"), h = v.D("h");
        var root = new Grid { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
        if (kind == "TextBox")
        {
            root.Children.Add(new TextBlock
            {
                Text = v.S("text"), FontSize = Math.Clamp(h * 0.42, 12, 34), Foreground = Colors.Brush(th.S("text")),
                TextWrapping = TextWrapping.Wrap, Margin = new Thickness(4), IsHitTestVisible = false,
            });
            return root;
        }
        var card = new Border
        {
            Background = Colors.Brush(th.S("card")), BorderBrush = Colors.Brush(th.S("border")), BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(6),
        };
        root.Children.Add(card);
        const double pad = 8;
        double top = pad;
        var c = new Canvas { Width = w, Height = h };
        root.Children.Add(c);
        if (v.B("show_title") && r.S("title").Length > 0)
        {
            Label(c, r.S("title"), 12, th.S("text"), pad, top + 7, TextAlignment.Left, w - 2 * pad, true);
            top += 18;
        }
        var body = new Rect(pad, top, Math.Max(1, w - 2 * pad), Math.Max(1, h - pad - top));
        c.Clip = new RectangleGeometry { Rect = new Rect(0, 0, w, h) };
        var d = r["data"];
        if (d?["error"] is JsonValue)
        {
            Placeholder(c, th, body, d.S("error"));
            return root;
        }
        switch (kind)
        {
            case "Card": DrawCard(c, th, d, body); break;
            case "Table": DrawTable(c, th, d, body); break;
            case "Slicer": DrawSlicer(c, th, r, body); break;
            case "Donut": DrawDonut(c, th, r, body); break;
            default: DrawAxisChart(c, th, r, kind, body); break;
        }
        return root;
    }

    static void Placeholder(Canvas c, JsonNode? th, Rect b, string msg)
    {
        var t = new TextBlock { Text = msg, FontSize = 11, Foreground = Colors.Brush(th.S("sub")), TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Center, Width = b.Width - 8, IsHitTestVisible = false };
        Put(c, t, b.X + 4, b.Y + b.Height / 2 - 10);
    }

    static void DrawCard(Canvas c, JsonNode? th, JsonNode? d, Rect b)
    {
        var card = d?["card"];
        var text = card.S("text");
        var size = Math.Max(12, Math.Min(b.Height * 0.42, b.Width * 0.2));
        while (size > 10 && TextWidth(text, size) > b.Width - 8) size -= 1;
        Label(c, text, size, th.S("text"), b.X + b.Width / 2, b.Y + b.Height / 2 - 6, TextAlignment.Center, b.Width, true);
        Label(c, card.S("label"), 11, th.S("sub"), b.X + b.Width / 2, b.Bottom - 7, TextAlignment.Center, b.Width);
    }

    static void DrawTable(Canvas c, JsonNode? th, JsonNode? d, Rect b)
    {
        var headers = d.A("headers").Items().Select(x => x.Str()).ToList();
        var numeric = d.A("numeric_cols").Items().Select(x => x is JsonValue jv && jv.TryGetValue<bool>(out var bb) && bb).ToList();
        var rows = d.A("rows").Items().Select(r => (r as JsonArray ?? new JsonArray()).Select(x => x.Str()).ToList()).ToList();
        const double fs = 11;
        var widths = headers.Select((hd, i) =>
        {
            var m = TextWidth(hd, fs) + 16;
            foreach (var row in rows.Take(40)) m = Math.Max(m, TextWidth(i < row.Count ? row[i] : "", fs) + 16);
            return Math.Min(220, m);
        }).ToList();
        var total = widths.Sum();
        if (total > 0)
        {
            if (total > b.Width) widths = widths.Select(x => x * b.Width / total).ToList();
            else widths = widths.Select(x => x + (b.Width - total) / Math.Max(1, widths.Count)).ToList();
        }
        const double rh = 22, hh = 26;
        Put(c, new Rectangle { Width = b.Width, Height = hh, Fill = Colors.Brush(th.S("grid"), 0.7), IsHitTestVisible = false }, b.X, b.Y);
        void Row(List<string> cells, double top, double height, bool bold)
        {
            double x = b.X;
            for (int i = 0; i < cells.Count && i < widths.Count; i++)
            {
                var cw = widths[i];
                if (i < numeric.Count && numeric[i]) Label(c, cells[i], fs, th.S("text"), x + cw - 6, top + height / 2, TextAlignment.Right, cw - 10, bold);
                else Label(c, cells[i], fs, th.S("text"), x + 6, top + height / 2, TextAlignment.Left, cw - 10, bold);
                x += cw;
            }
        }
        Row(headers, b.Y, hh, true);
        for (int i = 0; i < rows.Count; i++)
        {
            var top = b.Y + hh + i * rh;
            if (top > b.Bottom) break;
            if (i % 2 == 1) Put(c, new Rectangle { Width = b.Width, Height = rh, Fill = Colors.Brush(th.S("grid"), 0.4), IsHitTestVisible = false }, b.X, top);
            Row(rows[i], top, rh, false);
        }
    }

    static void DrawSlicer(Canvas c, JsonNode? th, JsonNode r, Rect b)
    {
        var sel = r["visual"].A("slicer_sel").Items().Select(x => x.Str()).ToHashSet();
        var color = r.A("colors").Items().FirstOrDefault().Str();
        if (color.Length == 0) color = "#1FB5A3";
        const double rh = 22;
        var choices = r["data"].A("choices").Items().Select(x => x.Str()).ToList();
        for (int i = 0; i < choices.Count; i++)
        {
            var top = b.Y + i * rh;
            if (top > b.Bottom) break;
            var on = sel.Contains(choices[i]);
            // the whole row is the click target
            var row = new Grid { Width = b.Width, Height = rh, Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), Tag = new Hit(null, choices[i]) };
            var box = new Border
            {
                Width = 12, Height = 12, CornerRadius = new CornerRadius(2), HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(2, 0, 0, 0),
                Background = on ? Colors.Brush(color) : null, BorderBrush = Colors.Brush(on ? color : th.S("sub")), BorderThickness = new Thickness(1), IsHitTestVisible = false,
                Child = on ? new FontIcon { Glyph = "", FontSize = 9, Foreground = new SolidColorBrush(Microsoft.UI.Colors.White) } : null,
            };
            row.Children.Add(box);
            var t = Text(choices[i], 11.5, sel.Count == 0 || on ? th.S("text") : th.S("sub"), width: b.Width - 24);
            t.Margin = new Thickness(20, 0, 0, 0);
            t.VerticalAlignment = VerticalAlignment.Center;
            row.Children.Add(t);
            Put(c, row, b.X, top);
        }
    }

    static void DrawDonut(Canvas c, JsonNode? th, JsonNode r, Rect b)
    {
        var d = r["data"];
        var labels = d.A("labels").Items().Select(x => x.Str()).ToList();
        var s0 = d.A("series").Items().FirstOrDefault();
        var vals = s0.A("values").Select(x => Math.Max(0, x.D())).ToList();
        var total = vals.Sum();
        if (total <= 0) { Placeholder(c, th, b, "No positive values to show"); return; }
        var colors = r.A("colors").Items().Select(x => x.Str()).ToList();
        if (colors.Count == 0) colors.Add("#888888");
        int? selected = r["selected"] is JsonValue sv && sv.TryGetValue<long>(out var si) ? (int)si : null;
        var legendW = Math.Min(b.Width * 0.42, 150);
        double cx = b.X + (b.Width - legendW) / 2, cy = b.Y + b.Height / 2;
        var ro = Math.Max(8, Math.Min(b.Width - legendW, b.Height) / 2 - 4);
        var ri = ro * 0.6;
        var a = -Math.PI / 2;
        for (int i = 0; i < vals.Count; i++)
        {
            var sweep = vals[i] / total * 2 * Math.PI;
            if (sweep <= 0) continue;
            var path = new Microsoft.UI.Xaml.Shapes.Path
            {
                Fill = Colors.Brush(colors[i % colors.Count], selected != null && selected != i ? 0.35 : 1),
                Data = Ring(cx, cy, ro, ri, a, Math.Min(sweep, 2 * Math.PI - 0.0001)),
                Tag = new Hit(i, null),
            };
            c.Children.Add(path);
            a += sweep;
        }
        var fmt = s0?["fmt"]?.DeepClone();
        string totalText;
        try { totalText = Core.Call("format_number", new JsonObject { ["value"] = total, ["fmt"] = fmt }).Str(); } catch (CoreException) { totalText = ""; }
        Label(c, totalText, 12, th.S("text"), cx, cy, TextAlignment.Center, ri * 1.8, true);
        var lx = b.Right - legendW + 6;
        for (int i = 0; i < labels.Count && i < 12; i++)
        {
            var ly = b.Y + 8 + i * 16;
            Put(c, new Ellipse { Width = 7, Height = 7, Fill = Colors.Brush(colors[i % colors.Count]), IsHitTestVisible = false }, lx, ly - 3.5);
            var pct = $"{(i < vals.Count ? vals[i] : 0) / total * 100:0}%";
            var hit = new Grid { Width = legendW - 6, Height = 16, Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), Tag = new Hit(i, null) };
            Put(c, hit, lx, ly - 8);
            Label(c, $"{labels[i]}  {pct}", 10, th.S("sub"), lx + 11, ly, TextAlignment.Left, legendW - 18);
        }
    }

    static Geometry Ring(double cx, double cy, double ro, double ri, double a0, double sweep)
    {
        Point P(double r, double a) => new(cx + r * Math.Cos(a), cy + r * Math.Sin(a));
        var large = sweep > Math.PI;
        var fig = new PathFigure { StartPoint = P(ro, a0), IsClosed = true, IsFilled = true };
        fig.Segments.Add(new ArcSegment { Point = P(ro, a0 + sweep), Size = new Size(ro, ro), IsLargeArc = large, SweepDirection = SweepDirection.Clockwise });
        fig.Segments.Add(new LineSegment { Point = P(ri, a0 + sweep) });
        fig.Segments.Add(new ArcSegment { Point = P(ri, a0), Size = new Size(ri, ri), IsLargeArc = large, SweepDirection = SweepDirection.Counterclockwise });
        var g = new PathGeometry();
        g.Figures.Add(fig);
        return g;
    }

    static void DrawAxisChart(Canvas c, JsonNode? th, JsonNode r, string kind, Rect b)
    {
        var d = r["data"];
        var labels = d.A("labels").Items().Select(x => x.Str()).ToList();
        var series = d.A("series").Items().ToList();
        if (labels.Count == 0 || series.Count == 0) { Placeholder(c, th, b, "No data for the current filters"); return; }
        var horizontal = kind == "BarChart";
        var line = kind is "LineChart" or "AreaChart";
        var colors = r.A("colors").Items().Select(x => x.Str()).ToList();
        if (colors.Count == 0) colors.Add("#888888");
        int? selected = r["selected"] is JsonValue sv && sv.TryGetValue<long>(out var si) ? (int)si : null;
        var showLabels = r["visual"].B("labels");
        var axis = d?["axis"];
        double lo = axis.D("min"), hi = Math.Max(axis.D("max"), axis.D("min") + 1e-9);
        var ticks = axis.A("ticks").Items().Select(t => (Value: t.D("value"), Label: t.S("label"))).ToList();
        const double fs = 9.5;
        int n = labels.Count;
        var multi = series.Count > 1;
        var legendH = multi ? 16.0 : 0;
        if (multi)
        {
            double lx = b.X;
            for (int i = 0; i < series.Count; i++)
            {
                Put(c, new Ellipse { Width = 7, Height = 7, Fill = Colors.Brush(colors[i % colors.Count]), IsHitTestVisible = false }, lx, b.Y + 3.5);
                var name = series[i].S("name");
                Label(c, name, fs, th.S("sub"), lx + 11, b.Y + 7, TextAlignment.Left, 140);
                lx += Math.Min(140, TextWidth(name, fs)) + 26;
            }
        }
        var valW = ticks.Select(t => TextWidth(t.Label, fs)).DefaultIfEmpty(0).Max();
        var catW = labels.Select(l => TextWidth(l, fs)).DefaultIfEmpty(0).Max();
        double left = horizontal ? Math.Min(catW, b.Width * 0.32) + 8 : valW + 8;
        double bottom = horizontal ? 16 : 18;
        var plot = new Rect(b.X + left, b.Y + legendH + 4, Math.Max(10, b.Width - left - 4), Math.Max(10, b.Height - legendH - bottom - 4));
        double Pos(double v)
        {
            var f = (v - lo) / (hi - lo);
            return horizontal ? plot.X + f * plot.Width : plot.Bottom - f * plot.Height;
        }
        foreach (var (value, label) in ticks)
        {
            var p = Pos(value);
            var gl = horizontal
                ? new Line { X1 = p, X2 = p, Y1 = plot.Y, Y2 = plot.Bottom }
                : new Line { X1 = plot.X, X2 = plot.Right, Y1 = p, Y2 = p };
            gl.Stroke = Colors.Brush(th.S("grid"));
            gl.StrokeThickness = 1;
            gl.IsHitTestVisible = false;
            c.Children.Add(gl);
            if (horizontal) Label(c, label, fs, th.S("sub"), p, plot.Bottom + 8, TextAlignment.Center, 60);
            else Label(c, label, fs, th.S("sub"), plot.X - 4, p, TextAlignment.Right, left);
        }
        var band = (horizontal ? plot.Height : plot.Width) / n;
        var step = horizontal ? Math.Max(1, (int)Math.Ceiling(12 / band)) : Math.Max(1, (int)Math.Ceiling((catW + 8) / band));
        for (int i = 0; i < n; i++)
        {
            var mid = i * band + band / 2;
            if (i % step == 0)
            {
                if (horizontal) Label(c, labels[i], fs, th.S("sub"), plot.X - 4, plot.Y + mid, TextAlignment.Right, left - 8);
                else Label(c, labels[i], fs, th.S("sub"), plot.X + mid, plot.Bottom + 9, TextAlignment.Center, band * step);
            }
            // invisible band: the click target for this category
            var target = new Rectangle { Fill = new SolidColorBrush(Microsoft.UI.Colors.Transparent), Tag = new Hit(i, null) };
            if (horizontal) { target.Width = plot.Width; target.Height = band; Put(c, target, plot.X, plot.Y + i * band); }
            else { target.Width = band; target.Height = plot.Height; Put(c, target, plot.X + i * band, plot.Y); }
        }
        var zero = Pos(Math.Clamp(0, lo, hi));
        for (int si2 = 0; si2 < series.Count; si2++)
        {
            var col = colors[si2 % colors.Count];
            var vals = series[si2].A("values").Select(x => x is JsonValue jv && (jv.TryGetValue<double>(out _) || jv.TryGetValue<long>(out _)) ? x.D() : (double?)null).ToList();
            var texts = series[si2].A("text").Select(x => x.Str()).ToList();
            if (line)
            {
                var pts = vals.Select((v, i) => v is double dv ? new Point(plot.X + i * band + band / 2, Pos(dv)) : (Point?)null).Where(p => p != null).Select(p => p!.Value).ToList();
                if (pts.Count == 0) continue;
                if (kind == "AreaChart")
                {
                    var poly = new Polygon { Fill = Colors.Brush(col, 0.25), IsHitTestVisible = false };
                    poly.Points.Add(new Point(pts[0].X, zero));
                    foreach (var p in pts) poly.Points.Add(p);
                    poly.Points.Add(new Point(pts[^1].X, zero));
                    c.Children.Add(poly);
                }
                var pl = new Polyline { Stroke = Colors.Brush(col), StrokeThickness = 2, StrokeLineJoin = PenLineJoin.Round, IsHitTestVisible = false };
                foreach (var p in pts) pl.Points.Add(p);
                c.Children.Add(pl);
                if (selected is int s && s < vals.Count && vals[s] is double sv2)
                    Put(c, new Ellipse { Width = 8, Height = 8, Fill = Colors.Brush(col), IsHitTestVisible = false }, plot.X + s * band + band / 2 - 4, Pos(sv2) - 4);
                if (showLabels)
                    for (int i = 0; i < vals.Count; i++)
                        if (vals[i] is double dv && i < texts.Count)
                            Label(c, texts[i], fs, th.S("sub"), plot.X + i * band + band / 2, Pos(dv) - 8, TextAlignment.Center, 80);
            }
            else
            {
                var inner = band * 0.7;
                var bw = inner / series.Count;
                for (int i = 0; i < vals.Count; i++)
                {
                    if (vals[i] is not double dv) continue;
                    var off = i * band + (band - inner) / 2 + si2 * bw;
                    var p = Pos(dv);
                    double a = Math.Min(zero, p), z = Math.Max(zero, p);
                    var bar = new Rectangle { Fill = Colors.Brush(col, selected != null && selected != i ? 0.35 : 1), Tag = new Hit(i, null) };
                    if (horizontal) { bar.Width = Math.Max(1, z - a); bar.Height = bw * 0.95; Put(c, bar, a, plot.Y + off); }
                    else { bar.Width = bw * 0.95; bar.Height = Math.Max(1, z - a); Put(c, bar, plot.X + off, a); }
                    if (showLabels && i < texts.Count)
                    {
                        if (horizontal) Label(c, texts[i], fs, th.S("sub"), p + 4, plot.Y + off + bw / 2, TextAlignment.Left, 80);
                        else Label(c, texts[i], fs, th.S("sub"), plot.X + off + bw / 2, p - 7, TextAlignment.Center, 80);
                    }
                }
            }
        }
    }
}
