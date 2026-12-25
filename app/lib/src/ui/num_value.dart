import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import 'widgets.dart';

/// A number in a form with what it was: a field not touched keeps the exact stored
/// value, not the rounded one shown.
class NumValue {
  NumValue(this.was) : c = TextEditingController(text: numText(was));
  double? was;
  final TextEditingController c;

  /// Another stored value, in place of what is typed.
  void set(double? v) {
    was = v;
    c.text = numText(v);
  }

  /// False when something is typed that isn't a number.
  bool get ok => c.text.trim().isEmpty || core.readNumber(text: c.text) != null;
  double? get value =>
      c.text == numText(was) ? was : core.readNumber(text: c.text);
}
