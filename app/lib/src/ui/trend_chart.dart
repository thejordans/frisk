import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../rust/third_party/frisk_core/app/view.dart';
import 'widgets.dart';

/// A chart of one thing over days: what was measured (columns or dots) in the soft
/// green, what smooths it as a line in the deep one, and the goal dashed. Tap, drag
/// or hover to read a day; the button shows the same numbers as a table.
class TrendChart extends StatefulWidget {
  const TrendChart({
    super.key,
    required this.name,
    required this.data,
    required this.valueName,
    required this.format,
    required this.dayLabel,
    this.smoothName,
    this.goal,
    this.goalLabel,
    this.dots = false,
    this.allLabels = false,
    this.height = 170,
  });

  /// What it shows, for screen readers.
  final String name;
  final List<TrendColumn> data;
  final String valueName;
  final String? smoothName;
  final String Function(double) format;
  final String Function(String day) dayLabel;
  final double? goal;
  final String? goalLabel;

  /// Dots on an axis that fits them, instead of columns from zero.
  final bool dots;

  /// A label under every slot (weekdays), not just some.
  final bool allLabels;
  final double height;

  @override
  State<TrendChart> createState() => _TrendChartState();
}

class _TrendChartState extends State<TrendChart> {
  int? _at;
  bool _table = false;

  @override
  void didUpdateWidget(TrendChart old) {
    super.didUpdateWidget(old);
    if (old.data != widget.data) _at = null;
  }

  void _point(double x, double width) {
    final n = widget.data.length;
    final plot = width - _Painter.left;
    final i = ((x - _Painter.left) / plot * n).floor().clamp(0, n - 1);
    if (i != _at) setState(() => _at = i);
  }

  String _say(TrendColumn d) => [
    widget.dayLabel(d.day),
    '${widget.valueName.toLowerCase()} ${d.value == null ? '–' : widget.format(d.value!)}',
    if (widget.smoothName != null && d.smooth != null)
      '${widget.smoothName!.toLowerCase()} ${widget.format(d.smooth!)}',
  ].join(' · ');

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final at = _at;
    final smooth = widget.smoothName;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Expanded(
              child: at != null && !_table
                  ? Text(
                      _say(widget.data[at]),
                      style: context.small.copyWith(
                        color: context.colors.onSurface,
                        fontWeight: FontWeight.w600,
                      ),
                    )
                  : Wrap(
                      spacing: 14,
                      runSpacing: 2,
                      children: [
                        _Key(widget.valueName, context.frisk.carbs),
                        if (smooth != null)
                          _Key(smooth, context.colors.primary, line: true),
                      ],
                    ),
            ),
            IconButton(
              icon: Icon(_table ? Icons.bar_chart : Icons.table_rows_outlined),
              iconSize: 20,
              color: context.frisk.muted,
              tooltip: _table ? l.asChart : l.asTable,
              onPressed: () => setState(() => _table = !_table),
            ),
          ],
        ),
        if (_table)
          _Table(widget)
        else
          LayoutBuilder(
            builder: (context, box) => Semantics(
              label: '${widget.name}. ${l.trChartHelp}',
              child: MouseRegion(
                onHover: (e) => _point(e.localPosition.dx, box.maxWidth),
                onExit: (_) => setState(() => _at = null),
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTapDown: (e) => _point(e.localPosition.dx, box.maxWidth),
                  onHorizontalDragUpdate: (e) =>
                      _point(e.localPosition.dx, box.maxWidth),
                  child: CustomPaint(
                    size: Size(box.maxWidth, widget.height),
                    painter: _Painter(
                      widget,
                      at: at,
                      soft: context.frisk.carbs,
                      strong: context.colors.primary,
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
    children: [
      Container(
        width: line ? 14 : 9,
        height: line ? 2.5 : 9,
        decoration: BoxDecoration(
          color: color,
          borderRadius: BorderRadius.circular(2),
        ),
      ),
      const SizedBox(width: 6),
      Flexible(child: Text(name, style: context.small)),
    ],
  );
}

/// The same numbers, newest first; slots with nothing are left out.
class _Table extends StatelessWidget {
  const _Table(this.c);
  final TrendChart c;

  @override
  Widget build(BuildContext context) {
    final rows = c.data.where((d) => d.value != null).toList();
    if (!c.allLabels) rows.setAll(0, rows.reversed.toList());
    TableRow row(List<String> cells, {bool head = false}) => TableRow(
      children: [
        for (final (i, t) in cells.indexed)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 4),
            child: Text(
              t,
              textAlign: i == 0 ? TextAlign.start : TextAlign.end,
              style: head ? context.small : context.text.bodyMedium,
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
                  c.valueName,
                  ?c.smoothName,
                ], head: true),
                for (final d in rows)
                  row([
                    c.dayLabel(d.day),
                    c.format(d.value!),
                    if (c.smoothName != null)
                      d.smooth == null ? '' : c.format(d.smooth!),
                  ]),
              ],
            ),
          ),
        ),
        if (c.goalLabel != null) Text(c.goalLabel!, style: context.small),
      ],
    );
  }
}

class _Painter extends CustomPainter {
  _Painter(
    this.c, {
    required this.at,
    required this.soft,
    required this.strong,
    required this.line,
    required this.ink,
    required this.surface,
    required this.text,
    required this.scaler,
  });

  final TrendChart c;
  final int? at;
  final Color soft, strong, line, ink, surface;
  final TextStyle text;
  final TextScaler scaler;

  /// Room for the numbers beside, and the days under.
  static const left = 42.0;
  static const _under = 20.0, _over = 14.0;

  TextPainter _text(String s) => TextPainter(
    text: TextSpan(text: s, style: text),
    textDirection: TextDirection.ltr,
    // the axis has the room it has; the table grows with the text size
    textScaler: scaler.clamp(maxScaleFactor: 1.2),
  )..layout();

  /// 1, 2, 2,5 or 5 times a power of ten.
  static double _step(double range) {
    final raw = range / 3;
    final p = math.pow(10, (math.log(raw) / math.ln10).floor()).toDouble();
    for (final m in [1, 2, 2.5, 5]) {
      if (raw <= m * p) return m * p;
    }
    return 10 * p;
  }

  @override
  void paint(Canvas canvas, Size size) {
    final data = c.data;
    final all = [
      for (final d in data) ...[?d.value, if (c.smoothName != null) ?d.smooth],
    ];
    if (all.isEmpty) return;
    final goal = c.goal;
    var low = c.dots ? all.reduce(math.min) : 0.0;
    var high = all.reduce(math.max);
    // the goal belongs in the picture, unless it would flatten everything else
    if (goal != null) {
      if (!c.dots || (goal >= low - 1 && goal <= high + 1)) {
        low = math.min(low, goal);
        high = math.max(high, goal);
      }
    }
    if (high - low < 1) {
      final mid = (high + low) / 2;
      (low, high) = c.dots ? (mid - 0.5, mid + 0.5) : (0, math.max(high, 1));
    }
    final step = _step(high - low);
    low = (low / step).floor() * step;
    high = (high / step).ceil() * step;

    final bottom = size.height - _under;
    final slot = (size.width - left) / data.length;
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
    final widest = data.fold<double>(
      0,
      (w, d) => c.allLabels ? 0 : math.max(w, _text(c.dayLabel(d.day)).width),
    );
    final every = c.allLabels ? 1 : math.max(1, ((widest + 18) / slot).ceil());
    for (var i = data.length - 1; i >= 0; i -= every) {
      final t = _text(c.dayLabel(data[i].day));
      final dx = (x(i) - t.width / 2).clamp(left - 8, size.width - t.width);
      if (i < data.length - 1 && !c.allLabels && dx < left) continue;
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

    if (!c.dots) {
      final w = math.min(24.0, slot - (slot > 6 ? 2 : slot * 0.2));
      for (final (i, d) in data.indexed) {
        if (d.value == null || d.value! <= 0) continue;
        final top = y(d.value!);
        final r = Radius.circular(math.min(4, w / 3));
        canvas.drawRRect(
          RRect.fromRectAndCorners(
            Rect.fromLTRB(x(i) - w / 2, top, x(i) + w / 2, bottom),
            topLeft: r,
            topRight: r,
          ),
          Paint()..color = soft,
        );
      }
    }

    if (goal != null && goal >= low && goal <= high) {
      final p = Paint()
        ..color = ink
        ..strokeWidth = 1.5;
      for (var dx = left; dx < size.width; dx += 10) {
        canvas.drawLine(
          Offset(dx, y(goal)),
          Offset(math.min(dx + 6, size.width), y(goal)),
          p,
        );
      }
      if (c.goalLabel != null) {
        final t = _text(c.goalLabel!);
        final at = Offset(size.width - t.width - 2, y(goal) - t.height - 2);
        // readable over the columns too
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            (at & t.size).inflate(2),
            const Radius.circular(4),
          ),
          Paint()..color = surface.withValues(alpha: 0.85),
        );
        t.paint(canvas, at);
      }
    }

    if (c.smoothName != null) {
      final path = Path();
      var started = false;
      Offset? only;
      for (final (i, d) in data.indexed) {
        if (d.smooth == null) continue;
        final p = Offset(x(i), y(d.smooth!));
        started ? path.lineTo(p.dx, p.dy) : path.moveTo(p.dx, p.dy);
        only = started ? null : p;
        started = true;
      }
      if (only != null) {
        canvas.drawCircle(only, 3, Paint()..color = strong);
      }
      canvas.drawPath(
        path,
        Paint()
          ..color = strong
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2
          ..strokeCap = StrokeCap.round
          ..strokeJoin = StrokeJoin.round,
      );
    }

    if (c.dots) {
      final r = slot < 5 ? 2.5 : 4.0;
      for (final (i, d) in data.indexed) {
        if (d.value == null) continue;
        final p = Offset(x(i), y(d.value!));
        canvas.drawCircle(p, r + 1.5, Paint()..color = surface);
        canvas.drawCircle(p, r, Paint()..color = soft);
      }
    }
  }

  @override
  bool shouldRepaint(_Painter old) =>
      old.c != c || old.at != at || old.soft != soft || old.scaler != scaler;
}
