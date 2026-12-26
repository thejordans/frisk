import 'package:flutter_test/flutter_test.dart';
import 'package:frisk/src/training/reminder.dart';

void main() {
  test('the reminder comes after so many days, and then only as often', () {
    final last = DateTime(2026, 12, 20, 12);
    DateTime at(DateTime now) => Reminder.at(4, last, now);
    // however many times the app is opened before
    expect(at(DateTime(2026, 12, 20, 18)), DateTime(2026, 12, 24, 17));
    expect(at(DateTime(2026, 12, 24, 16, 59)), DateTime(2026, 12, 24, 17));
    // it has been said: not the next day too
    expect(at(DateTime(2026, 12, 24, 17)), DateTime(2026, 12, 28, 17));
    expect(at(DateTime(2026, 12, 25)), DateTime(2026, 12, 28, 17));
    expect(at(DateTime(2027, 1, 2)), DateTime(2027, 1, 5, 17));
    // the clock is five over the change to summer time too
    expect(
      Reminder.at(3, DateTime(2027, 3, 27, 12), DateTime(2027, 3, 27, 13)),
      DateTime(2027, 3, 30, 17),
    );
  });
}
