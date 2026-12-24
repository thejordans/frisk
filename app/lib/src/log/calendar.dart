import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// The day (or days) shown, with a calendar that drops down from it.
class CalendarButton extends StatefulWidget {
  const CalendarButton({
    super.key,
    required this.label,
    required this.from,
    required this.to,
    this.onDay,
    this.onDays,
  });
  final String label, from, to;
  final ValueChanged<String>? onDay;

  /// The days between two taps, up to today and at most a year.
  final void Function(String from, String to)? onDays;

  @override
  State<CalendarButton> createState() => _CalendarButtonState();
}

class _CalendarButtonState extends State<CalendarButton> {
  final _menu = MenuController();

  @override
  Widget build(BuildContext context) {
    final width = (MediaQuery.sizeOf(context).width - 32).clamp(0.0, 340.0);
    // it takes the width there is, so what drops down can be put in the middle under it
    return LayoutBuilder(
      builder: (context, box) => MenuAnchor(
        alignmentOffset: Offset((box.maxWidth - width) / 2, 4),
        controller: _menu,
        onOpen: () => setState(() {}),
        onClose: () => setState(() {}),
        style: MenuStyle(
          backgroundColor: WidgetStatePropertyAll(context.frisk.soft),
          elevation: const WidgetStatePropertyAll(10),
          padding: const WidgetStatePropertyAll(EdgeInsets.all(10)),
          shape: WidgetStatePropertyAll(
            RoundedRectangleBorder(
              borderRadius: radius,
              side: BorderSide(color: context.frisk.line),
            ),
          ),
        ),
        menuChildren: [
          SizedBox(
            width: width - 20,
            child: _Calendar(
              from: widget.from,
              to: widget.to,
              range: widget.onDays != null,
              onDay: (d) {
                _menu.close();
                widget.onDay?.call(d);
              },
              onDays: (a, b) {
                _menu.close();
                widget.onDays?.call(a, b);
              },
            ),
          ),
        ],
        builder: (context, menu, _) => Center(
          heightFactor: 1,
          child: TextButton.icon(
            key: const ValueKey('calendar'),
            onPressed: () => menu.isOpen ? menu.close() : menu.open(),
            iconAlignment: IconAlignment.end,
            style: TextButton.styleFrom(
              foregroundColor: context.colors.onSurface,
              backgroundColor: menu.isOpen ? context.frisk.surface : null,
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
            ),
            icon: Icon(
              menu.isOpen ? Ic.chevronUp : Ic.chevronDown,
              color: context.frisk.muted,
            ),
            label: Text(
              widget.label,
              style: context.text.titleMedium,
              semanticsLabel: '${context.l10n.pickDay}: ${widget.label}',
            ),
          ),
        ),
      ),
    );
  }
}

/// A month with a dot for each day logged: how it stood against the goal, counted
/// the way the profile says.
class _Calendar extends StatefulWidget {
  const _Calendar({
    required this.from,
    required this.to,
    required this.range,
    required this.onDay,
    required this.onDays,
  });
  final String from, to;
  final bool range;
  final ValueChanged<String> onDay;
  final void Function(String, String) onDays;

  @override
  State<_Calendar> createState() => _CalendarState();
}

class _CalendarState extends State<_Calendar> {
  late DateTime _month = dayOf('${widget.to.substring(0, 7)}-01');

  /// The first of two taps.
  String? _first;

  void _move(int months) => setState(
    () => _month = DateTime(_month.year, _month.month + months, 1, 12),
  );

  void _tap(String day) {
    if (!widget.range) return widget.onDay(day);
    final first = _first;
    if (first == null) return setState(() => _first = day);
    var (a, b) = first.compareTo(day) < 0 ? (first, day) : (day, first);
    // the trends show a year at most: the later days win
    final year = dayText(dayOf(b).subtract(const Duration(days: 365)));
    if (a.compareTo(year) < 0) a = year;
    widget.onDays(a, b);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final month = dayText(_month).substring(0, 7);
    final now = today();
    final last = month.compareTo(now.substring(0, 7)) >= 0;
    final title = DateFormat('MMMM yyyy').format(_month);
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Row(
          children: [
            IconButton(
              icon: const Icon(Ic.chevronLeft),
              tooltip: l.previousMonth,
              onPressed: () => _move(-1),
            ),
            Expanded(
              child: Text(
                title[0].toUpperCase() + title.substring(1),
                textAlign: TextAlign.center,
                style: context.text.titleSmall!.copyWith(fontSize: 16),
              ),
            ),
            IconButton(
              icon: const Icon(Ic.chevronRight),
              tooltip: l.nextMonth,
              onPressed: last ? null : () => _move(1),
            ),
          ],
        ),
        ExcludeSemantics(
          child: Row(
            children: [
              for (final d in weekdayLetters())
                Expanded(
                  child: Text(
                    d,
                    textAlign: TextAlign.center,
                    style: context.small.copyWith(fontWeight: FontWeight.w700),
                  ),
                ),
            ],
          ),
        ),
        const SizedBox(height: 4),
        Loader<CalendarView>(
          watch: month,
          load: () => core.calendar(month: month, today: now),
          loading: const SizedBox(height: 330),
          builder: (context, c) => Column(
            children: [
              // six rows always, so the arrows stay put from month to month
              for (var w = 0; w < 6; w++)
                SizedBox(
                  height: 48,
                  child: w * 7 >= c.days.length
                      ? null
                      : Row(
                          children: [
                            for (final d in c.days.skip(w * 7).take(7))
                              Expanded(child: _day(context, d, now)),
                          ],
                        ),
                ),
              const SizedBox(height: 8),
              _legend(context, c),
            ],
          ),
        ),
        if (!widget.range)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: FilledButton(
              style: FilledButton.styleFrom(
                backgroundColor: context.colors.primaryContainer,
                foregroundColor: context.colors.primary,
                minimumSize: const Size(0, 36),
              ),
              onPressed: () => _tap(now),
              child: Text(l.today),
            ),
          ),
      ],
    );
  }

  Widget _day(BuildContext context, CalendarDay d, String now) {
    final l = context.l10n;
    final off = d.day.compareTo(now) > 0;
    final first = _first;
    final on = first != null
        ? d.day == first
        : d.day.compareTo(widget.from) >= 0 && d.day.compareTo(widget.to) <= 0;
    final end = first != null || d.day == widget.from || d.day == widget.to;
    final kcal = d.kcal;
    final isToday = d.day == now;
    return Semantics(
      button: true,
      selected: on,
      enabled: !off,
      label: [
        DateFormat('EEEE d MMMM').format(dayOf(d.day)),
        if (kcal != null) l.kcalValue(n0(kcal)),
        if (d.dot != null) _dotName(l, d.dot!, null),
      ].join(', '),
      excludeSemantics: true,
      onTap: off ? null : () => _tap(d.day),
      child: InkWell(
        key: ValueKey(d.day),
        borderRadius: radius,
        onTap: off ? null : () => _tap(d.day),
        child: Container(
          color: on && widget.range ? context.colors.primaryContainer : null,
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Container(
                width: 34,
                height: 34,
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: isToday ? context.colors.primary : null,
                  border: on && end && !isToday
                      ? Border.all(color: context.colors.primary, width: 2)
                      : null,
                ),
                child: Text(
                  '${int.parse(d.day.substring(8))}',
                  style: context.text.titleSmall!.copyWith(
                    fontSize: 16,
                    fontWeight: isToday ? FontWeight.w800 : FontWeight.w600,
                    color: isToday
                        ? context.colors.onPrimary
                        : !d.inMonth
                        ? context.frisk.muted.withValues(alpha: 0.6)
                        : off
                        ? context.frisk.muted
                        : null,
                  ),
                ),
              ),
              const SizedBox(height: 2),
              _Mark(d.dot),
            ],
          ),
        ),
      ),
    );
  }

  Widget _legend(BuildContext context, CalendarView c) {
    final l = context.l10n;
    if (_first != null) return Text(l.pickEnd, style: context.small);
    final goal = c.goal;
    final dots = switch (c.tracking) {
      'balance' => const ['within', 'mid', 'over'],
      _ when goal == null => const ['logged'],
      _ => const ['within', 'over'],
    };
    return Wrap(
      spacing: 16,
      runSpacing: 4,
      alignment: WrapAlignment.center,
      children: [
        for (final d in dots)
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              _Mark(d),
              const SizedBox(width: 6),
              Text(_dotName(l, d, c), style: context.small),
            ],
          ),
      ],
    );
  }

  /// With the calendar: as its legend says it, numbers too.
  String _dotName(L10n l, String dot, CalendarView? c) {
    if (c?.tracking == 'balance') {
      return switch (dot) {
        'within' => l.calGood,
        'mid' => l.calMid,
        _ => l.calLow,
      };
    }
    return switch (dot) {
      'within' => l.calWithin,
      'mid' => l.calMid,
      'over' when c == null => l.kcalOver,
      'over' => l.calOver(
        c!.tracking == 'points'
            ? l.calPoints(n0(c.goal ?? 0))
            : l.kcalValue(n0(c.goal ?? 0)),
      ),
      _ => l.calLogged,
    };
  }
}

/// M T O T F L S, or as the language has them.
List<String> weekdayLetters() => [
  for (var d = 1; d <= 7; d++)
    DateFormat('EEEEE').format(DateTime(2024, 1, d)).toUpperCase(),
];

/// Balans halfway is a ring, so it can't be mistaken for a full green dot.
class _Mark extends StatelessWidget {
  const _Mark(this.dot);
  final String? dot;

  @override
  Widget build(BuildContext context) => Container(
    width: 7,
    height: 7,
    decoration: BoxDecoration(
      shape: BoxShape.circle,
      color: switch (dot) {
        'within' || 'logged' => context.colors.primary,
        'over' => context.frisk.copper,
        _ => null,
      },
      border: dot == 'mid'
          ? Border.all(color: context.colors.primary, width: 1.6)
          : null,
    ),
  );
}
