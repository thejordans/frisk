import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// Picks a day in the log's calendar.
Future<String?> pickDay(BuildContext context, String day) =>
    showAppSheet<String>(context, (context) => _Calendar(from: day, to: day));

/// Picks the days between two taps, up to today and at most a year.
Future<(String, String)?> pickDays(
  BuildContext context,
  String from,
  String to,
) => showAppSheet<(String, String)>(
  context,
  (context) => _Calendar(from: from, to: to, range: true),
);

/// A month with a dot for each day logged: how it stood against the goal, counted
/// the way the profile says.
class _Calendar extends StatefulWidget {
  const _Calendar({required this.from, required this.to, this.range = false});
  final String from, to;
  final bool range;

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
    if (!widget.range) return Navigator.pop(context, day);
    final first = _first;
    if (first == null) return setState(() => _first = day);
    var (a, b) = first.compareTo(day) < 0 ? (first, day) : (day, first);
    // the trends show a year at most: the later days win
    final year = dayText(dayOf(b).subtract(const Duration(days: 365)));
    if (a.compareTo(year) < 0) a = year;
    Navigator.pop(context, (a, b));
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final month = dayText(_month).substring(0, 7);
    final now = today();
    final last = widget.range && month.compareTo(now.substring(0, 7)) >= 0;
    final title = DateFormat('MMMM yyyy', 'sv').format(_month);
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              IconButton(
                icon: const Icon(Icons.chevron_left),
                tooltip: l.previousMonth,
                onPressed: () => _move(-1),
              ),
              Expanded(
                child: Text(
                  title[0].toUpperCase() + title.substring(1),
                  textAlign: TextAlign.center,
                  style: context.text.titleMedium,
                ),
              ),
              IconButton(
                icon: const Icon(Icons.chevron_right),
                tooltip: l.nextMonth,
                onPressed: last ? null : () => _move(1),
              ),
            ],
          ),
          ExcludeSemantics(
            child: Row(
              children: [
                for (final d in weekdayLetters)
                  Expanded(
                    child: Text(
                      d,
                      textAlign: TextAlign.center,
                      style: context.small,
                    ),
                  ),
              ],
            ),
          ),
          const SizedBox(height: 4),
          Loader<CalendarView>(
            watch: month,
            load: () => core.calendar(month: month, today: now),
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
          if (!widget.range && widget.to != now)
            TextButton(onPressed: () => _tap(now), child: Text(l.today)),
        ],
      ),
    );
  }

  Widget _day(BuildContext context, CalendarDay d, String now) {
    final l = context.l10n;
    final off = widget.range && d.day.compareTo(now) > 0;
    final first = _first;
    final on = first != null
        ? d.day == first
        : d.day.compareTo(widget.from) >= 0 && d.day.compareTo(widget.to) <= 0;
    final kcal = d.kcal;
    return Semantics(
      button: true,
      selected: on,
      enabled: !off,
      label: [
        DateFormat('EEEE d MMMM', 'sv').format(dayOf(d.day)),
        if (kcal != null) l.kcalValue(n0(kcal)),
        if (d.dot != null) _dotName(l, d.dot!, null),
      ].join(', '),
      excludeSemantics: true,
      onTap: off ? null : () => _tap(d.day),
      child: InkWell(
        key: ValueKey(d.day),
        borderRadius: BorderRadius.circular(12),
        onTap: off ? null : () => _tap(d.day),
        child: Container(
          margin: const EdgeInsets.all(1),
          decoration: BoxDecoration(
            color: on ? context.colors.primaryContainer : null,
            border: d.day == now
                ? Border.all(color: context.colors.primary)
                : null,
            borderRadius: BorderRadius.circular(12),
          ),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Text(
                '${int.parse(d.day.substring(8))}',
                style: context.text.bodyMedium!.copyWith(
                  color: off || !d.inMonth ? context.frisk.muted : null,
                  fontWeight: on ? FontWeight.w800 : null,
                ),
              ),
              const SizedBox(height: 3),
              _Dot(d.dot),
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
              _Dot(d),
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

const weekdayLetters = ['M', 'T', 'O', 'T', 'F', 'L', 'S'];

/// Told apart by shape as well as colour: over the goal is a ring.
class _Dot extends StatelessWidget {
  const _Dot(this.dot);
  final String? dot;

  @override
  Widget build(BuildContext context) => Container(
    width: 8,
    height: 8,
    decoration: BoxDecoration(
      shape: BoxShape.circle,
      color: switch (dot) {
        'within' => context.colors.primary,
        'mid' => context.frisk.carbs,
        'logged' => context.frisk.muted,
        _ => null,
      },
      border: dot == 'over'
          ? Border.all(color: context.frisk.copper, width: 2.5)
          : null,
    ),
  );
}
