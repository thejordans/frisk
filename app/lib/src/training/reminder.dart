import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../language.dart';
import '../rust/api/app.dart' show choice, setChoice;
import '../rust/api/training.dart' as core;
import '../ui/widgets.dart';
import 'signals.dart';

/// "It has been a while": said by the phone when one hasn't trained for so many days. Only a
/// phone can say it with the app closed.
class Reminder {
  Reminder._();
  static final possible = Platform.isIOS || Platform.isAndroid;
  static const _key = 'training_reminder';

  /// When in the day, in minutes after midnight, until one has chosen: at five.
  static const usual = 17 * 60;

  /// After how many days, when in the day, and the day that was chosen: "4 2026-12-26 17:00".
  static Future<({int days, int time, DateTime since})?> kept() async {
    final v = (await choice(key: _key))?.split(' ');
    if (v == null || v.length < 2) return null;
    final days = int.tryParse(v[0]);
    if (days == null) return null;
    final time = v.length > 2 ? core.timeOfDay(text: v[2]) : null;
    return (days: days, time: time ?? usual, since: dayOf(v[1]));
  }

  /// "17:00"
  static String clock(int time) {
    String two(int n) => '$n'.padLeft(2, '0');
    return '${two(time ~/ 60)}:${two(time % 60)}';
  }

  static Future<void> set(int? days, {int time = usual}) async {
    // another number of days counts from the same day
    final since = (await kept())?.since;
    final day = since == null ? today() : dayText(since);
    await setChoice(
      key: _key,
      value: days == null ? null : '$days $day ${clock(time)}',
    );
    if (days != null) await Signals.allow();
    await plan();
  }

  /// When to say it: so many days after `from`, and then only as often again, however many
  /// times the app is opened in between.
  static DateTime at(int days, int time, DateTime from, DateTime now) {
    DateTime after(DateTime d) =>
        DateTime(d.year, d.month, d.day + days, time ~/ 60, time % 60);
    var t = after(from);
    while (!t.isAfter(now)) {
      t = after(t);
    }
    return t;
  }

  /// The day it counts from: the one trained last, but not one before it was chosen, so that
  /// it isn't said at once to one who turns it on after a long time without.
  static Future<DateTime> _from(DateTime chosen) async {
    final last = await core.lastTrained();
    final trained = last == null ? chosen : dayOf(last);
    return trained.isAfter(chosen) ? trained : chosen;
  }

  /// The same for one who is choosing.
  static Future<DateTime> from() async =>
      _from((await kept())?.since ?? dayOf(today()));

  /// Tells the phone again: when the app starts, and when one leaves it.
  static Future<void> plan() async {
    if (!possible) return;
    final k = await kept();
    if (k == null) return Signals.remind(null, '', '');
    final l = Language.words;
    await Signals.remind(
      at(k.days, k.time, await _from(k.since), DateTime.now()),
      l.reminderTitle,
      l.reminderBody,
    );
  }
}

Future<void> openReminder(BuildContext context) => showAppSheet<void>(
  context,
  (_) => const _Form(),
  title: context.l10n.reminder,
  width: 420,
);

class _Form extends StatefulWidget {
  const _Form();

  @override
  State<_Form> createState() => _FormState();
}

class _FormState extends State<_Form> {
  /// The most that means something: a year.
  static const _most = 365;

  final _text = TextEditingController(text: '4');
  final _clock = TextEditingController(text: Reminder.clock(Reminder.usual));
  bool _on = false;

  /// The day last trained.
  DateTime? _last;

  /// The phone lets Frisk say something.
  bool _may = true;

  int? get _days => switch (int.tryParse(_text.text.trim())) {
    final n? when n >= 1 && n <= _most => n,
    _ => null,
  };

  int? get _time => core.timeOfDay(text: _clock.text);

  @override
  void initState() {
    super.initState();
    _read();
  }

  Future<void> _read() async {
    final kept = await Reminder.kept();
    final last = await Reminder.from();
    if (!mounted) return;
    setState(() {
      _on = kept != null;
      if (kept != null) {
        _text.text = '${kept.days}';
        _clock.text = Reminder.clock(kept.time);
      }
      _last = last;
    });
    if (_on) await _ask();
  }

  Future<void> _ask() async {
    final may = await Signals.allowed();
    if (mounted) setState(() => _may = may);
  }

  @override
  void dispose() {
    _text.dispose();
    _clock.dispose();
    super.dispose();
  }

  Future<void> _set() async {
    setState(() {});
    // what can't be is not kept: the last one that could still holds
    if (_on && (_days == null || _time == null)) return;
    await Reminder.set(_on ? _days : null, time: _time ?? Reminder.usual);
    if (_on) await _ask();
  }

  void _step(int by) {
    _text.text = '${((_days ?? 4) + by).clamp(1, _most)}';
    _set();
  }

  /// To the next half hour, round the clock.
  void _later(int by) {
    const step = 30, day = 24 * 60;
    final t = _time ?? Reminder.usual;
    final to = by > 0 ? t ~/ step + 1 : (t / step).ceil() - 1;
    _clock.text = Reminder.clock(to * step % day);
    _set();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final days = _days, time = _time;
    final wrong = days == null
        ? l.reminderRange
        : time == null
        ? l.reminderTimeWrong
        : null;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        CheckRow(
          l.reminderOn,
          help: l.reminderHelp,
          on: _on,
          onChanged: (on) {
            _on = on;
            if (_days == null) _text.text = '4';
            if (_time == null) _clock.text = Reminder.clock(Reminder.usual);
            _set();
          },
        ),
        if (_on) ...[
          const SizedBox(height: 18),
          AmountRow(
            label: l.reminderAfter,
            controller: _text,
            units: [(null, l.reminderDays(days ?? 2))],
            onChanged: _set,
            onStep: _step,
          ),
          const SizedBox(height: 14),
          AmountRow(
            key: const ValueKey('time'),
            label: l.reminderTime,
            controller: _clock,
            onChanged: _set,
            onStep: _later,
          ),
          const SizedBox(height: 10),
          Text(
            wrong ??
                l.reminderNext(
                  longDay(
                    l,
                    dayText(
                      Reminder.at(
                        days!,
                        time!,
                        _last ?? DateTime.now(),
                        DateTime.now(),
                      ),
                    ),
                  ),
                  Reminder.clock(time),
                ),
            style: wrong != null
                ? context.small.copyWith(color: context.frisk.danger)
                : context.small,
          ),
          if (!_may) Notice(l.notAllowed, error: true),
        ],
      ],
    );
  }
}
