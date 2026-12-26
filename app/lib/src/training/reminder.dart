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
    await setChoice(key: _key, value: days == null ? null : '$days ${today()}');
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

  /// Tells the phone again: when the app starts, and when one leaves it.
  static Future<void> plan() async {
    if (!possible) return;
    final kept = await _kept();
    if (kept == null) return Signals.remind(null, '', '');
    final (days, chosen) = kept;
    final last = await core.lastTrained();
    // not at once for one who turns it on after a long time without
    final trained = last == null ? chosen : dayOf(last);
    final l = Language.words;
    await Signals.remind(
      at(days, trained.isAfter(chosen) ? trained : chosen, DateTime.now()),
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
  int? _days;

  @override
  void initState() {
    super.initState();
    Reminder.after().then((d) {
      if (mounted) setState(() => _days = d);
    });
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 14,
      children: [
        Text(l.reminderHelp),
        Chips(
          children: [
            for (final d in [null, 3, 4, 5, 7, 14])
              Pick(
                d == null ? l.reminderOff : l.afterDays('$d'),
                on: _days == d,
                onTap: () {
                  setState(() => _days = d);
                  Reminder.set(d);
                },
              ),
          ],
        ),
      ],
    );
  }
}
