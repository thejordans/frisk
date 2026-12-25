import 'dart:math' as math;

import 'package:intl/intl.dart' show NumberFormat;
import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import 'widgets.dart';

/// "+0,3", "−120", "±0"
String signed(double v, {int digits = 0}) {
  final f = NumberFormat(digits == 0 ? '#,##0' : '#,##0.${'0' * digits}');
  final s = f.format(v.abs());
  if (s == f.format(0)) return '±$s';
  return '${v > 0 ? '+' : '−'}$s';
}

/// "71,5", "90"
String n1(double v) => NumberFormat('#,##0.#').format(v);

/// A card: what it is, its figure, a line about it, and the rest.
class TrendCard extends StatelessWidget {
  const TrendCard({
    super.key,
    required this.title,
    this.figure,
    this.info,
    this.lines = const [],
    this.children = const [],
  });

  final String title;
  final String? figure;

  /// How it is worked out: behind a small i.
  final String? info;
  final List<String> lines;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 14),
    child: Panel(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.end,
            spacing: 12,
            children: [
              Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Flexible(
                    child: Semantics(
                      header: true,
                      child: Text(
                        title,
                        style: context.text.titleSmall!.copyWith(fontSize: 19),
                      ),
                    ),
                  ),
                  if (info != null) Info(title, info!, low: true),
                ],
              ),
              if (figure != null)
                Text(
                  figure!,
                  style: context.text.titleSmall!.copyWith(fontSize: 21),
                ),
              const SizedBox(width: double.infinity),
            ],
          ),
          for (final line in lines)
            Padding(
              padding: const EdgeInsets.only(top: 2),
              child: Text(line, style: context.small),
            ),
          if (children.isNotEmpty) const SizedBox(height: 12),
          ...children,
        ],
      ),
    ),
  );
}

/// How a chart is shown.
enum ChartKind { average, line, columns, table }

class ChartSeries {
  const ChartSeries(this.name, this.values, {this.color});
  final String name;

  /// One per slot; null: nothing that day.
  final List<double?> values;

  /// None: the green.
  final Color? color;
}

/// An average against its goal, as a bar; or, without a goal, a figure alone.
class ChartAverage {
  const ChartAverage(
    this.name,
    this.value, {
    this.goal,
    this.unit = '',
    this.color,
    this.text,
  });
  final String name;
  final double? value, goal;
  final String unit;
  final Color? color;

  /// In place of "value / goal unit".
  final String? text;
}

/// A chart of something over days. How each is shown is picked under ⋯ and remembered on
/// this device: Snitt (averages against their goals), Linje, Staplar or Tabell. The trend is dashed in
/// a line, dotted columns over the others, a column of its own in the table. Tap, drag or
/// hover to read a day.
class TrendChart extends StatefulWidget {
  const TrendChart({
    super.key,
    required this.id,
    required this.name,
    required this.days,
    required this.series,
    required this.format,
    required this.dayLabel,
    this.trend,
    this.averages = const [],
    this.kind = ChartKind.columns,
    this.stacked = false,
    this.goal,
    this.goalLabel,
    this.fitted = false,
    this.allLabels = false,
    this.height = 180,
  });

  /// Its choice is remembered under this.
  final String id;

  /// What it shows, for screen readers.
  final String name;
  final List<String> days;
  final List<ChartSeries> series;
  final ChartSeries? trend;
  final List<ChartAverage> averages;

  /// Before one is picked.
  final ChartKind kind;

  /// The series make a whole together: columns are put on top of each other.
  final bool stacked;
  final String Function(double) format;
  final String Function(String day) dayLabel;
  final double? goal;
  final String? goalLabel;

  /// An axis that fits what there is, instead of one from zero.
  final bool fitted;

  /// A label under every slot (weekdays), not just some.
  final bool allLabels;
  final double height;

  @override
  State<TrendChart> createState() => _TrendChartState();
}

class _TrendChartState extends State<TrendChart> {
  int? _at;

  ChartKind? _picked;

  String get _key => 'chart_${widget.id}';

  ChartKind get _kind {
    final k = _picked ?? widget.kind;
    return k == ChartKind.average && widget.averages.isEmpty
        ? ChartKind.columns
        : k;
  }

  @override
  void initState() {
    super.initState();
    core.choice(key: _key).then((v) {
      final k = ChartKind.values.where((k) => k.name == v).firstOrNull;
      if (mounted && k != null) setState(() => _picked = k);
    });
  }

  @override
  void didUpdateWidget(TrendChart old) {
    super.didUpdateWidget(old);
    if (old.days.length != widget.days.length) _at = null;
  }

  void _pick(ChartKind k) {
    setState(() {
      _picked = k;
      _at = null;
    });
    core.setChoice(key: _key, value: k.name);
  }

  void _point(double x, double width) {
    final n = widget.days.length;
    final plot = width - _Painter.left;
    final i = ((x - _Painter.left) / plot * n).floor().clamp(0, n - 1);
    if (i != _at) setState(() => _at = i);
  }

  String _say(int i) => [
    widget.dayLabel(widget.days[i]),
    for (final s in widget.series)
      '${s.name.toLowerCase()} ${s.values[i] == null ? '–' : widget.format(s.values[i]!)}',
    if (widget.trend?.values[i] != null)
      '${widget.trend!.name.toLowerCase()} ${widget.format(widget.trend!.values[i]!)}',
  ].join(' · ');

  /// What the colours are.
  Widget _keys(ChartKind kind) => Wrap(
    spacing: 14,
    runSpacing: 2,
    children: [
      for (final s in widget.series)
        _Key(
          s.name,
          s.color ?? context.colors.primary,
          line: kind == ChartKind.line,
        ),
      if (widget.trend != null)
        _Key(widget.trend!.name, context.frisk.muted, line: true),
      if (widget.goalLabel != null)
        _Key(widget.goalLabel!, context.frisk.copper, line: true),
    ],
  );

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final kind = _kind;
    final at = _at;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: Padding(
                padding: const EdgeInsets.only(top: 8),
                child: switch (kind) {
                  ChartKind.average || ChartKind.table => const SizedBox(),
                  _ when at != null => Text(
                    _say(at),
                    style: context.small.copyWith(
                      color: context.colors.onSurface,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  _ => _keys(kind),
                },
              ),
            ),
            Builder(
              builder: (button) => IconButton(
                alignment: Alignment.centerRight,
                padding: EdgeInsets.zero,
                icon: const Icon(Ic.more),
                color: context.frisk.muted,
                tooltip: l.showAs(widget.name),
                onPressed: () => openCmds(button, [
                  for (final (k, icon, name) in [
                    if (widget.averages.isNotEmpty)
                      (ChartKind.average, Ic.bars, l.viewAverage),
                    (ChartKind.line, Ic.chart, l.viewLine),
                    (ChartKind.columns, Ic.columns, l.viewColumns),
                    (ChartKind.table, Ic.table, l.viewTable),
                  ])
                    Cmd(icon, name, () => _pick(k), on: k == kind),
                ]),
              ),
            ),
          ],
        ),
        switch (kind) {
          ChartKind.average => _Averages(widget.averages, widget.format),
          ChartKind.table => _Table(widget),
          _ => Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              LayoutBuilder(
                builder: (context, box) => Semantics(
                  label: '${widget.name}. ${l.trChartHelp}',
                  child: MouseRegion(
                    onHover: (e) => _point(e.localPosition.dx, box.maxWidth),
                    onExit: (_) => setState(() => _at = null),
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTapDown: (e) =>
                          _point(e.localPosition.dx, box.maxWidth),
                      onHorizontalDragUpdate: (e) =>
                          _point(e.localPosition.dx, box.maxWidth),
                      child: CustomPaint(
                        size: Size(box.maxWidth, widget.height),
                        painter: _Painter(
                          widget,
                          lines: kind == ChartKind.line,
                          at: at,
                          green: context.colors.primary,
                          copper: context.frisk.copper,
                          line: context.frisk.line,
                          ink: context.frisk.muted,
                          surface: context.frisk.soft,
                          text: context.small.copyWith(fontSize: 11),
                          scaler: MediaQuery.textScalerOf(context),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        },
      ],
    );
  }
}

class _Key extends StatelessWidget {
  const _Key(this.name, this.color, {this.line = false});
  final String name;
  final Color color;
  final bool line;

  @override
  Widget build(BuildContext context) => Row(
    mainAxisSize: MainAxisSize.min,
    spacing: 6,
    children: [
      Container(
        width: line ? 14 : 10,
        height: line ? 2.5 : 10,
        decoration: BoxDecoration(
          color: color,
          borderRadius: BorderRadius.circular(line ? 2 : 3),
        ),
      ),
      Flexible(child: Text(name, style: context.small)),
    ],
  );
}

class _Averages extends StatelessWidget {
  const _Averages(this.rows, this.format);
  final List<ChartAverage> rows;
  final String Function(double) format;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      for (final r in rows)
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 6),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 6,
            children: [
              Row(
                children: [
                  Expanded(child: Text(r.name)),
                  Text(
                    r.text ??
                        (r.value == null
                            ? '–'
                            : '${format(r.value!)}${r.goal == null ? '' : ' / ${format(r.goal!)}'} ${r.unit}'
                                  .trim()),
                    style: context.text.titleSmall!.copyWith(fontSize: 16),
                  ),
                ],
              ),
              if ((r.goal ?? 0) > 0)
                Meter((r.value ?? 0) / r.goal!, color: r.color),
            ],
          ),
        ),
    ],
  );
}

/// The same numbers, newest first; slots with nothing are left out.
class _Table extends StatelessWidget {
  const _Table(this.c);
  final TrendChart c;

  @override
  Widget build(BuildContext context) {
    var rows = [
      for (var i = 0; i < c.days.length; i++)
        if (c.series.any((s) => s.values[i] != null)) i,
    ];
    if (!c.allLabels) rows = rows.reversed.toList();
    TableRow row(List<String> cells, {bool head = false}) => TableRow(
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: context.frisk.line)),
      ),
      children: [
        for (final (i, t) in cells.indexed)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 6),
            child: Text(
              t,
              textAlign: i == 0 ? TextAlign.start : TextAlign.end,
              style: head
                  ? context.small.copyWith(fontWeight: FontWeight.w600)
                  : context.text.bodyMedium!.copyWith(fontSize: 15),
            ),
          ),
      ],
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        ConstrainedBox(
          constraints: const BoxConstraints(maxHeight: 280),
          child: SingleChildScrollView(
            primary: false,
            child: Table(
              children: [
                row([
                  context.l10n.trDayCol,
                  for (final s in c.series) s.name,
                  ?c.trend?.name,
                ], head: true),
                for (final i in rows)
                  row([
                    c.dayLabel(c.days[i]),
                    for (final s in c.series)
                      s.values[i] == null ? '' : c.format(s.values[i]!),
                    if (c.trend != null)
                      c.trend!.values[i] == null
                          ? ''
                          : c.format(c.trend!.values[i]!),
                  ]),
              ],
            ),
          ),
        ),
        if (c.goalLabel != null)
          Padding(
            padding: const EdgeInsets.only(top: 6),
            child: Text(c.goalLabel!, style: context.small),
          ),
      ],
    );
  }
}

class _Painter extends CustomPainter {
  _Painter(
    this.c, {
    required this.lines,
    required this.at,
    required this.green,
    required this.copper,
    required this.line,
    required this.ink,
    required this.surface,
    required this.text,
    required this.scaler,
  });

  final TrendChart c;

  /// Lines, or columns.
  final bool lines;
  final int? at;
  final Color green, copper, line, ink, surface;
  final TextStyle text;
  final TextScaler scaler;

  /// Room for the numbers beside, and the days under.
  static const left = 42.0;
  static const _under = 20.0, _over = 12.0;

  TextPainter _text(String s) => TextPainter(
    text: TextSpan(text: s, style: text),
    textDirection: TextDirection.ltr,
    // the axis has the room it has; the table grows with the text size
    textScaler: scaler.clamp(maxScaleFactor: 1.2),
  )..layout();

  /// 1, 2, 2,5 or 5 times a power of ten.
  static double _step(double range) {
    final raw = range / 4;
    final p = math.pow(10, (math.log(raw) / math.ln10).floor()).toDouble();
    for (final m in [1, 2, 2.5, 5]) {
      if (raw <= m * p) return m * p;
    }
    return 10 * p;
  }

  @override
  void paint(Canvas canvas, Size size) {
    final n = c.days.length;
    final trend = c.trend;
    final stacked = c.stacked && !lines;
    final all = <double>[
      if (stacked)
        for (var i = 0; i < n; i++)
          c.series.fold(0.0, (a, s) => a + (s.values[i] ?? 0))
      else
        for (final s in c.series) ...s.values.nonNulls,
      if (trend != null) ...trend.values.nonNulls,
    ];
    if (all.isEmpty) return;
    final goal = c.goal;
    var low = c.fitted ? all.reduce(math.min) : 0.0;
    var high = all.reduce(math.max);
    // the goal belongs in the picture, unless it would flatten everything else
    if (goal != null) {
      if (!c.fitted || (goal >= low - 1 && goal <= high + 1)) {
        low = math.min(low, goal);
        high = math.max(high, goal);
      }
    }
    if (high - low < 1) {
      final mid = (high + low) / 2;
      (low, high) = c.fitted ? (mid - 0.5, mid + 0.5) : (0, math.max(high, 1));
    }
    final step = _step(high - low);
    low = (low / step).floor() * step;
    high = (high / step).ceil() * step;

    final bottom = size.height - _under;
    final slot = (size.width - left) / n;
    double x(int i) => left + slot * (i + 0.5);
    double y(double v) => bottom - (v - low) / (high - low) * (bottom - _over);

    final hair = Paint()
      ..color = line
      ..strokeWidth = 1;
    for (var v = low; v <= high + step / 2; v += step) {
      canvas.drawLine(Offset(left, y(v)), Offset(size.width, y(v)), hair);
      final t = _text(c.format(v));
      t.paint(canvas, Offset(left - 8 - t.width, y(v) - t.height / 2));
    }

    // the days under, from the newest back, as many as fit
    final widest = c.days.fold<double>(
      0,
      (w, d) => c.allLabels ? 0 : math.max(w, _text(c.dayLabel(d)).width),
    );
    final every = c.allLabels ? 1 : math.max(1, ((widest + 18) / slot).ceil());
    for (var i = n - 1; i >= 0; i -= every) {
      final t = _text(c.dayLabel(c.days[i]));
      final dx = (x(i) - t.width / 2).clamp(left - 8, size.width - t.width);
      if (i < n - 1 && !c.allLabels && dx < left) continue;
      t.paint(canvas, Offset(dx.toDouble(), bottom + 5));
    }

    if (at != null) {
      canvas.drawRect(
        Rect.fromLTRB(
          x(at!) - math.max(slot / 2, 1),
          _over,
          x(at!) + math.max(slot / 2, 1),
          bottom,
        ),
        Paint()..color = ink.withValues(alpha: 0.14),
      );
    }

    if (!lines) {
      final w = math.min(26.0, slot - (slot > 6 ? 2 : slot * 0.2));
      final r = Radius.circular(math.min(4, w / 3));
      for (var i = 0; i < n; i++) {
        var from = 0.0;
        for (final (k, s) in c.series.indexed) {
          final v = s.values[i];
          if (v == null || v <= 0) continue;
          final to = stacked ? from + v : v;
          final last = !stacked || k == c.series.length - 1;
          canvas.drawRRect(
            RRect.fromRectAndCorners(
              Rect.fromLTRB(
                x(i) - w / 2,
                y(math.max(to, low)),
                x(i) + w / 2,
                y(math.max(from, low)) - (from > 0 ? 1 : 0),
              ),
              topLeft: last ? r : Radius.zero,
              topRight: last ? r : Radius.zero,
            ),
            Paint()..color = s.color ?? green.withValues(alpha: 0.85),
          );
          if (stacked) from = to;
        }
        // the average over the days before, drawn around them
        final t = trend?.values[i];
        if (t != null && t > low) {
          _dashed(
            canvas,
            Path()..addRRect(
              RRect.fromRectAndCorners(
                Rect.fromLTRB(x(i) - w / 2, y(t), x(i) + w / 2, bottom),
                topLeft: r,
                topRight: r,
              ),
            ),
            Paint()
              ..color = ink
              ..style = PaintingStyle.stroke
              ..strokeWidth = 1,
            2.5,
          );
        }
      }
    }

    if (goal != null && goal >= low && goal <= high) {
      canvas.drawLine(
        Offset(left, y(goal)),
        Offset(size.width, y(goal)),
        Paint()
          ..color = copper
          ..strokeWidth = 1.6,
      );
    }

    if (lines) {
      if (trend != null) {
        final (path, _) = _path(trend.values, x, y);
        _dashed(
          canvas,
          path,
          Paint()
            ..color = ink
            ..style = PaintingStyle.stroke
            ..strokeWidth = 1.8,
          5,
        );
      }
      for (final s in c.series) {
        final color = s.color ?? green;
        final (path, points) = _path(s.values, x, y);
        canvas.drawPath(
          path,
          Paint()
            ..color = color
            ..style = PaintingStyle.stroke
            ..strokeWidth = 2.2
            ..strokeCap = StrokeCap.round
            ..strokeJoin = StrokeJoin.round,
        );
        final r = slot < 5 ? 0.0 : 3.2;
        for (final p in points) {
          if (r == 0 && points.length > 1) break;
          canvas.drawCircle(p, r + 1.6, Paint()..color = surface);
          canvas.drawCircle(p, math.max(r, 3), Paint()..color = color);
        }
      }
    }
  }

  (Path, List<Offset>) _path(
    List<double?> values,
    double Function(int) x,
    double Function(double) y,
  ) {
    final points = [
      for (final (i, v) in values.indexed)
        if (v != null) Offset(x(i), y(v)),
    ];
    final path = Path();
    for (final (i, p) in points.indexed) {
      i == 0 ? path.moveTo(p.dx, p.dy) : path.lineTo(p.dx, p.dy);
    }
    return (path, points);
  }

  void _dashed(Canvas canvas, Path path, Paint paint, double dash) {
    for (final m in path.computeMetrics()) {
      for (var d = 0.0; d < m.length; d += dash * 2) {
        canvas.drawPath(m.extractPath(d, d + dash), paint);
      }
    }
  }

  @override
  bool shouldRepaint(_Painter old) =>
      old.c != c ||
      old.at != at ||
      old.lines != lines ||
      old.green != green ||
      old.scaler != scaler;
}
