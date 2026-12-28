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

  /// When in the day.
  static const _hour = 17;

  /// After how many days, and the day that was chosen: "4 2026-12-26".
  static Future<(int, DateTime)?> _kept() async {
    final v = (await choice(key: _key))?.split(' ');
    if (v == null || v.length != 2) return null;
    final days = int.tryParse(v[0]);
    return days == null ? null : (days, dayOf(v[1]));
  }

  static Future<int?> after() async => (await _kept())?.$1;

  static Future<void> set(int? days) async {
    // another number of days counts from the same day
    final since = (await _kept())?.$2;
    final day = since == null ? today() : dayText(since);
    await setChoice(key: _key, value: days == null ? null : '$days $day');
    if (days != null) await Signals.allow();
    await plan();
  }

  /// When to say it: so many days after `from`, and then only as often again, however many
  /// times the app is opened in between.
  static DateTime at(int days, DateTime from, DateTime now) {
    DateTime after(DateTime d) =>
        DateTime(d.year, d.month, d.day + days, _hour);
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
      _from((await _kept())?.$2 ?? dayOf(today()));

  /// Tells the phone again: when the app starts, and when one leaves it.
  static Future<void> plan() async {
    if (!possible) return;
    final kept = await _kept();
    if (kept == null) return Signals.remind(null, '', '');
    final l = Language.words;
    await Signals.remind(
      at(kept.$1, await _from(kept.$2), DateTime.now()),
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
  bool _on = false;

  /// The day last trained.
  DateTime? _last;

  /// The phone lets Frisk say something.
  bool _may = true;

  int? get _days => switch (int.tryParse(_text.text.trim())) {
    final n? when n >= 1 && n <= _most => n,
    _ => null,
  };

  @override
  void initState() {
    super.initState();
    _read();
  }

  Future<void> _read() async {
    final days = await Reminder.after();
    final last = await Reminder.from();
    if (!mounted) return;
    setState(() {
      _on = days != null;
      if (days != null) _text.text = '$days';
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
    super.dispose();
  }

  Future<void> _set() async {
    setState(() {});
    // what can't be is not kept: the last one that could still holds
    if (_on && _days == null) return;
    await Reminder.set(_on ? _days : null);
    if (_on) await _ask();
  }

  void _step(int by) {
    _text.text = '${((_days ?? 4) + by).clamp(1, _most)}';
    _set();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final days = _days;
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
          const SizedBox(height: 10),
          Text(
            days == null
                ? l.reminderRange
                : l.reminderNext(
                    longDay(
                      l,
                      dayText(
                        Reminder.at(
                          days,
                          _last ?? DateTime.now(),
                          DateTime.now(),
                        ),
                      ),
                    ),
                  ),
            style: days == null
                ? context.small.copyWith(color: context.frisk.danger)
                : context.small,
          ),
          if (!_may) Notice(l.notAllowed, error: true),
        ],
      ],
    );
  }
}
