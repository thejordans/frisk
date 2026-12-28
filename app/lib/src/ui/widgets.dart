import 'dart:async';

import 'package:flutter/foundation.dart' show ValueListenable;
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../../l10n/l10n.dart';
import '../rust/api/app.dart' as core;
import 'frame.dart';
import 'theme.dart';

export '../../l10n/l10n.dart';
export 'cmds.dart';
export 'frame.dart';
export 'photo.dart';
export 'theme.dart';

extension Texts on BuildContext {
  L10n get l10n => L10n.of(this);
}

// ---------------------------------------------------------------- data on screen

/// Says that something in the database changed, so what is shown reads it again.
class Changes extends ChangeNotifier {
  Changes._();
  static final instance = Changes._();
  void bump() => notifyListeners();
}

/// Says something at the bottom, in place of what was there: a message (and its
/// "Ångra") must not wait for older ones to finish.
void say(
  ScaffoldMessengerState messenger,
  String text, {
  SnackBarAction? action,
}) => messenger
  ..clearSnackBars()
  ..showSnackBar(SnackBar(content: Text(text), action: action, persist: false));

/// Runs a change and tells every screen, or says what was wrong with it.
/// Returns whether it went well.
Future<bool> change(BuildContext context, Future<void> Function() run) async {
  final messenger = ScaffoldMessenger.of(context);
  final l = context.l10n;
  try {
    await run();
    Changes.instance.bump();
    return true;
  } catch (e) {
    say(messenger, problem(l, e));
    return false;
  }
}

/// Takes something away at once and says so, with "Ångra". `kind`: see the core's
/// `take_away`. `leave`: closes the page first, which must not try to show what is gone.
Future<void> takeAway(
  BuildContext context,
  String kind,
  String id,
  String said, {
  bool leave = false,
}) async {
  final l = context.l10n;
  final messenger = ScaffoldMessenger.of(context);
  if (leave) Navigator.pop(context);
  final int number;
  try {
    number = await core.takeAway(kind: kind, id: id);
  } catch (e) {
    return say(messenger, problem(l, e));
  }
  Changes.instance.bump();
  say(
    messenger,
    said,
    action: SnackBarAction(
      label: l.undo,
      onPressed: () async {
        await core.undo(number: number);
        Changes.instance.bump();
      },
    ),
  );
}

/// The core's refusals in words ("bad data: servings" and the like).
String problem(L10n l, Object e) {
  final s = e.toString();
  const start = 'bad data: ';
  final i = s.indexOf(start);
  if (i < 0) return s.contains('file:') ? l.errFile : l.errorGeneric;
  final what = s
      .substring(i + start.length)
      .split(RegExp(r'[^a-zA-Z_ ]'))
      .first;
  return switch (what.trim()) {
    'amount' => l.errAmount,
    'photo' => l.errPhoto,
    'newer' => l.errNewer,
    'unreachable' => l.errUnreachable,
    'code' => l.errCode,
    'invitation' => l.errInvitation,
    'oneself' => l.errOneself,
    'known_otherwise' => l.errKnownOtherwise,
    'sync_folder' => l.errSyncFolder,
    'title' || 'name' => l.errTitle,
    'servings' => l.errServings,
    'name_taken' => l.errNameTaken,
    'place' => l.errPlace,
    'parts' => l.errParts,
    'tool_name' => l.errToolName,
    'target' => l.errProfile,
    'parts_loop' => l.errPartsLoop,
    'parts_values' => l.errPartsValues,
    'parent_loop' => l.errParentLoop,
    'grocery_taken' => l.errGroceryTaken,
    'in_use' => l.groceryUsedHelp,
    'barcode' => l.errBarcode,
    'barcode_taken' => l.errBarcodeTaken,
    'no_weight' => l.errNoWeight,
    'no_values' => l.errNoValues,
    'kcal' => l.errKcal,
    'values' || 'weight' => l.errValues,
    'aim' => l.errAim,
    'link' => l.errLink,
    'already training' => l.errTraining,
    'minutes' => l.errMinutes,
    'height' || 'birth_date' || 'goal' || 'plan' || 'profile' => l.errProfile,
    final w when w.startsWith('not a Frisk file') => l.errFile,
    _ => l.errorGeneric,
  };
}

/// Shows what `load` gives, and loads again when the data (or `watch`) changes,
/// keeping what was there meanwhile so nothing blinks.
class Loader<T> extends StatefulWidget {
  const Loader({
    super.key,
    required this.load,
    required this.builder,
    this.watch,
    this.loading = const SizedBox(height: 120),
  });

  /// Shown until there is something.
  final Widget loading;
  final Future<T> Function() load;
  final Widget Function(BuildContext, T) builder;
  final Object? watch;

  @override
  State<Loader<T>> createState() => _LoaderState<T>();
}

class _LoaderState<T> extends State<Loader<T>> {
  T? _value;
  bool _has = false;
  Object? _error;
  int _turn = 0;

  @override
  void initState() {
    super.initState();
    Changes.instance.addListener(_load);
    _load();
  }

  @override
  void didUpdateWidget(Loader<T> old) {
    super.didUpdateWidget(old);
    if (old.watch != widget.watch) _load();
  }

  @override
  void dispose() {
    Changes.instance.removeListener(_load);
    super.dispose();
  }

  Future<void> _load() async {
    // only the latest answer counts: typing fast must not end on an old search
    final turn = ++_turn;
    try {
      final v = await widget.load();
      if (!mounted || turn != _turn) return;
      setState(() {
        _value = v;
        _has = true;
        _error = null;
      });
    } catch (e) {
      if (mounted && turn == _turn) setState(() => _error = e);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (_error != null) {
      return Empty(
        icon: Ic.alert,
        title: context.l10n.errorTitle,
        help: problem(context.l10n, _error!),
        action: OutlinedButton(
          onPressed: _load,
          child: Text(context.l10n.tryAgain),
        ),
      );
    }
    if (!_has) return widget.loading;
    return widget.builder(context, _value as T);
  }
}

// ---------------------------------------------------------------- days and numbers

/// "2026-12-22", as the core writes days.
String dayText(DateTime d) => DateFormat('yyyy-MM-dd').format(d);

/// The day at noon, so adding days never trips over summer time.
DateTime dayOf(String s) => DateTime.parse('${s}T12:00:00');

String today() => dayText(DateTime.now());

String dayName(L10n l, String day) {
  final now = dayOf(today());
  return switch (dayOf(day).difference(now).inHours / 24) {
    > -0.6 && < 0.6 => l.today,
    > -1.6 && < -0.4 => l.yesterday,
    > 0.4 && < 1.6 => l.tomorrow,
    _ => _capital(DateFormat('EEE d MMM').format(dayOf(day))),
  };
}

/// "Idag", "Igår", or "tisdag 15 december".
String longDay(L10n l, String day) =>
    [l.today, l.yesterday].contains(dayName(l, day))
    ? dayName(l, day)
    : DateFormat('EEEE d MMMM').format(dayOf(day));

String shortDay(String day) => DateFormat('d MMM').format(dayOf(day));
String _capital(String s) => s[0].toUpperCase() + s.substring(1);

/// "1 250"
String n0(num v) => NumberFormat('#,##0').format(v.round());

/// A number for a text field: "2,5"; nothing for null.
String numText(double? v) {
  if (v == null) return '';
  final s = (v * 100).round() / 100;
  final text = s == s.roundToDouble() ? s.toInt().toString() : '$s';
  return Intl.defaultLocale == 'sv' ? text.replaceAll('.', ',') : text;
}

String mealName(L10n l, String key) => switch (key) {
  'breakfast' => l.breakfast,
  'lunch' => l.lunch,
  'dinner' => l.dinner,
  _ => l.snack,
};

// ---------------------------------------------------------------- building blocks

class Panel extends StatelessWidget {
  const Panel({
    super.key,
    required this.child,
    this.padding = const EdgeInsets.all(18),
  });

  final Widget child;
  final EdgeInsets padding;

  @override
  Widget build(BuildContext context) => Container(
    width: double.infinity,
    padding: padding,
    decoration: BoxDecoration(color: context.frisk.soft, borderRadius: radius),
    child: child,
  );
}

/// The name of a part of a page or a sheet.
class Heading extends StatelessWidget {
  const Heading(this.text, {super.key, this.trailing, this.top = 24});

  final String text;
  final Widget? trailing;
  final double top;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.only(top: top, bottom: 8),
    child: Row(
      children: [
        Expanded(
          child: Semantics(
            header: true,
            child: Text(text, style: context.text.titleMedium),
          ),
        ),
        ?trailing,
      ],
    ),
  );
}

/// The small green capitals over a part of a list ("SALSA").
class Kicker extends StatelessWidget {
  const Kicker(this.text, {super.key, this.color});
  final String text;
  final Color? color;

  @override
  Widget build(BuildContext context) => Semantics(
    header: true,
    child: Text(
      text.toUpperCase(),
      semanticsLabel: text,
      style: context.text.labelSmall!.copyWith(
        fontSize: 13,
        fontWeight: FontWeight.w800,
        letterSpacing: 1,
        color: color ?? context.colors.primary,
      ),
    ),
  );
}

/// What a page says when there is nothing on it.
class Empty extends StatelessWidget {
  const Empty({
    super.key,
    required this.icon,
    required this.title,
    this.help,
    this.action,
  });

  final IconData icon;
  final String title;
  final String? help;
  final Widget? action;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(vertical: 48, horizontal: 24),
    child: Column(
      children: [
        Icon(icon, size: 40, color: context.frisk.muted),
        const SizedBox(height: 12),
        Text(
          title,
          style: context.text.titleMedium,
          textAlign: TextAlign.center,
        ),
        if (help != null) ...[
          const SizedBox(height: 4),
          Text(help!, style: context.muted, textAlign: TextAlign.center),
        ],
        if (action != null) ...[const SizedBox(height: 16), action!],
      ],
    ),
  );
}

/// Something to know, in the flow of a page or a sheet.
class Notice extends StatelessWidget {
  const Notice(this.text, {super.key, this.error = false, this.action});
  final String text;
  final bool error;
  final Widget? action;

  @override
  Widget build(BuildContext context) => Container(
    width: double.infinity,
    margin: const EdgeInsets.only(top: 10),
    padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
    decoration: BoxDecoration(
      color: error
          ? Color.alphaBlend(
              context.frisk.danger.withValues(alpha: 0.14),
              context.colors.surface,
            )
          : context.colors.primaryContainer,
      borderRadius: radius,
    ),
    child: Wrap(
      crossAxisAlignment: WrapCrossAlignment.center,
      spacing: 8,
      children: [
        Text(text, style: context.text.bodyMedium!.copyWith(fontSize: 15)),
        ?action,
      ],
    ),
  );
}

/// A small label in a pill, in capitals: a category, "Veckomeny". One with `onTap`
/// leads somewhere.
class Tag extends StatelessWidget {
  const Tag(
    this.text, {
    super.key,
    this.icon,
    this.soft = false,
    this.onTap,
    this.plain = false,
  });
  final String text;
  final IconData? icon;

  /// Quieter: a fact and not a category.
  final bool soft;

  /// Written as it is, not in capitals.
  final bool plain;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final color = soft ? context.frisk.muted : context.colors.primary;
    final body = Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: ShapeDecoration(
        color: soft ? context.frisk.soft : context.colors.primaryContainer,
        shape: const StadiumBorder(),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 5,
        children: [
          if (icon != null) Icon(icon, size: 13, color: color),
          Flexible(
            child: Text(
              plain ? text : text.toUpperCase(),
              semanticsLabel: text,
              // a sentence takes the lines it needs
              overflow: plain ? null : TextOverflow.ellipsis,
              style: context.text.labelSmall!.copyWith(
                color: color,
                fontSize: plain ? 13 : null,
                letterSpacing: plain ? 0 : null,
              ),
            ),
          ),
        ],
      ),
    );
    return onTap == null
        ? body
        : Semantics(
            button: true,
            child: InkWell(
              customBorder: const StadiumBorder(),
              onTap: onTap,
              child: body,
            ),
          );
  }
}

/// "Näringsrik" (green) or "Unna dig" (copper), in an outlined pill.
class Mark extends StatelessWidget {
  const Mark(this.text, {super.key, this.treat = false});
  final String text;
  final bool treat;

  @override
  Widget build(BuildContext context) {
    final color = treat ? context.frisk.copper : context.colors.primary;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 1),
      decoration: ShapeDecoration(
        shape: StadiumBorder(
          side: BorderSide(color: color.withValues(alpha: 0.5)),
        ),
      ),
      child: Text(
        text,
        style: context.text.labelSmall!.copyWith(
          fontSize: 10.5,
          letterSpacing: 0.4,
          color: color,
        ),
      ),
    );
  }
}

/// The colours of the plants in something, as dots.
class ColorDots extends StatelessWidget {
  const ColorDots(this.keys, {super.key, this.size = 9});

  /// red | orange | green | purple | white
  final List<String> keys;
  final double size;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Semantics(
      label: keys.map((k) => plantColor(l, k)).join(', '),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 3,
        children: [
          for (final k in keys)
            Container(
              width: size,
              height: size,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: FriskColors.plants[k],
                border: Border.all(
                  color: context.colors.onSurface.withValues(alpha: 0.25),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

/// One plant colour; a dashed-looking ring when it is missing.
class ColorDot extends StatelessWidget {
  const ColorDot(this.color, {super.key, this.on = true, this.size = 12});
  final String? color;
  final bool on;
  final double size;

  @override
  Widget build(BuildContext context) => Container(
    width: size,
    height: size,
    decoration: BoxDecoration(
      shape: BoxShape.circle,
      color: on ? FriskColors.plants[color] ?? context.frisk.line : null,
      border: Border.all(
        color: on
            ? context.colors.onSurface.withValues(alpha: 0.25)
            : context.frisk.muted,
      ),
    ),
  );
}

String plantColor(L10n l, String key) => switch (key) {
  'red' => l.colorRed,
  'orange' => l.colorOrange,
  'green' => l.colorGreen,
  'purple' => l.colorPurple,
  _ => l.colorWhite,
};

/// A thin bar, 0–1; copper when over.
class Meter extends StatelessWidget {
  const Meter(this.share, {super.key, this.color, this.over = false});

  final double share;
  final Color? color;
  final bool over;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: ClipRRect(
      borderRadius: BorderRadius.circular(99),
      child: LinearProgressIndicator(
        value: share.isFinite ? share.clamp(0, 1) : 0,
        minHeight: 8,
        borderRadius: BorderRadius.circular(99),
        backgroundColor: context.frisk.line,
        color: over ? context.frisk.copper : color ?? context.colors.primary,
      ),
    ),
  );
}

/// A label over a control, and a hint under it.
class Field extends StatelessWidget {
  const Field(this.label, {super.key, required this.child, this.hint});
  final String label;
  final Widget child;
  final String? hint;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      ExcludeSemantics(
        child: Text(
          label,
          style: context.text.titleSmall!.copyWith(fontSize: 14),
        ),
      ),
      const SizedBox(height: 6),
      Semantics(label: label, child: child),
      if (hint != null) ...[
        const SizedBox(height: 6),
        Text(hint!, style: context.small),
      ],
    ],
  );
}

/// A field to write in, with its label above it.
class TextBox extends StatelessWidget {
  const TextBox({
    super.key,
    required this.controller,
    this.label,
    this.hint,
    this.help,
    this.autofocus = false,
    this.onChanged,
    this.onSubmitted,
    this.focusNode,
    this.keyboard,
    this.minLines,
    this.maxLines = 1,
    this.capitals = TextCapitalization.sentences,
    this.action,
    this.suffix,
  });

  final TextEditingController controller;
  final String? label, hint, help;
  final bool autofocus;
  final ValueChanged<String>? onChanged, onSubmitted;
  final FocusNode? focusNode;
  final TextInputType? keyboard;
  final int? minLines, maxLines;
  final TextCapitalization capitals;
  final TextInputAction? action;
  final Widget? suffix;

  @override
  Widget build(BuildContext context) {
    final field = TextField(
      controller: controller,
      focusNode: focusNode,
      autofocus: autofocus,
      onChanged: onChanged,
      onSubmitted: onSubmitted,
      keyboardType: keyboard,
      minLines: minLines,
      maxLines: maxLines,
      textCapitalization: capitals,
      textInputAction: action,
      decoration: InputDecoration(hintText: hint, suffixIcon: suffix),
    );
    return label == null ? field : Field(label!, hint: help, child: field);
  }
}

/// The pill to search in.
class SearchField extends StatelessWidget {
  const SearchField({
    super.key,
    required this.controller,
    required this.hint,
    required this.onChanged,
    this.autofocus = false,
    this.focusNode,
    this.onSubmitted,
    this.trailing,
  });

  final TextEditingController controller;
  final String hint;

  /// At the end while nothing is typed (reading a barcode).
  final Widget? trailing;
  final ValueChanged<String> onChanged;
  final ValueChanged<String>? onSubmitted;
  final bool autofocus;
  final FocusNode? focusNode;

  @override
  Widget build(BuildContext context) {
    OutlineInputBorder pill(Color c) => OutlineInputBorder(
      borderRadius: BorderRadius.circular(99),
      borderSide: BorderSide(color: c, width: 1.5),
    );
    return TextField(
      controller: controller,
      focusNode: focusNode,
      autofocus: autofocus,
      onChanged: onChanged,
      onSubmitted: onSubmitted,
      textInputAction: TextInputAction.search,
      style: context.text.bodyMedium,
      decoration: InputDecoration(
        hintText: hint,
        enabledBorder: pill(context.frisk.line),
        focusedBorder: pill(context.colors.primary),
        contentPadding: const EdgeInsets.symmetric(vertical: 13),
        prefixIcon: Padding(
          padding: const EdgeInsets.only(left: 17, right: 10),
          // a field makes its icons smaller, if not told
          child: Icon(Ic.search, size: 20, color: context.frisk.muted),
        ),
        prefixIconConstraints: const BoxConstraints(),
        suffixIcon: ValueListenableBuilder(
          valueListenable: controller,
          builder: (context, v, _) => v.text.isEmpty
              ? trailing ?? const SizedBox(width: 16)
              : IconButton(
                  icon: const Icon(Ic.close),
                  tooltip: context.l10n.clearSearch,
                  onPressed: () {
                    controller.clear();
                    onChanged('');
                  },
                ),
        ),
        suffixIconConstraints: const BoxConstraints(),
      ),
    );
  }
}

class NumberField extends StatelessWidget {
  const NumberField({
    super.key,
    required this.controller,
    required this.label,
    this.autofocus = false,
    this.onChanged,
    this.hint,
    this.dot,
  });

  final TextEditingController controller;
  final String label;
  final String? hint;
  final bool autofocus;
  final ValueChanged<String>? onChanged;

  /// The colour of what it is about, before the label (protein, fat …).
  final Color? dot;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      ExcludeSemantics(
        child: Row(
          spacing: 6,
          children: [
            if (dot != null) Dot(dot!),
            Expanded(
              child: Text(
                label,
                style: context.text.titleSmall!.copyWith(fontSize: 14),
              ),
            ),
          ],
        ),
      ),
      const SizedBox(height: 6),
      Semantics(
        label: label,
        child: TextField(
          key: ValueKey(label),
          controller: controller,
          autofocus: autofocus,
          onChanged: onChanged,
          keyboardType: const TextInputType.numberWithOptions(decimal: true),
          decoration: InputDecoration(hintText: hint),
        ),
      ),
    ],
  );
}

/// The small square before a part of the energy.
class Dot extends StatelessWidget {
  const Dot(this.color, {super.key});
  final Color color;

  @override
  Widget build(BuildContext context) => Container(
    width: 10,
    height: 10,
    decoration: BoxDecoration(
      color: color,
      borderRadius: BorderRadius.circular(3),
    ),
  );
}

/// One of many to choose from a menu.
class Select<T> extends StatelessWidget {
  const Select({
    super.key,
    required this.value,
    required this.options,
    required this.onChanged,
    this.pill = false,
  });
  final T value;
  final List<(T, String)> options;
  final ValueChanged<T> onChanged;

  /// Rounded and as wide as its words: beside other things, not in a form.
  final bool pill;

  @override
  Widget build(BuildContext context) {
    final known = options.any((o) => o.$1 == value);
    return Container(
      constraints: const BoxConstraints(minHeight: 46),
      padding: const EdgeInsets.only(left: 14, right: 10),
      decoration: BoxDecoration(
        color: context.frisk.surface,
        border: Border.all(color: context.frisk.line, width: 1.5),
        borderRadius: BorderRadius.circular(pill ? 99 : 10),
      ),
      child: DropdownButtonHideUnderline(
        child: DropdownButton<T>(
          value: known ? value : null,
          isExpanded: !pill,
          isDense: true,
          borderRadius: radius,
          dropdownColor: context.frisk.surface,
          menuMaxHeight: 420,
          padding: const EdgeInsets.symmetric(vertical: 10),
          style: context.text.bodyMedium,
          icon: Padding(
            padding: const EdgeInsets.only(left: 6),
            child: Icon(Ic.chevronDown, size: 16, color: context.frisk.muted),
          ),
          // what is chosen is never cut: a little smaller when it is long
          selectedItemBuilder: pill
              ? null
              : (_) => [
                  for (final (_, name) in options)
                    FittedBox(
                      fit: BoxFit.scaleDown,
                      alignment: AlignmentDirectional.centerStart,
                      child: Text(name),
                    ),
                ],
          items: [
            for (final (v, name) in options)
              DropdownMenuItem(
                value: v,
                child: Text(name, overflow: TextOverflow.ellipsis),
              ),
          ],
          onChanged: (v) => onChanged(v as T),
        ),
      ),
    );
  }
}

/// Switches what is shown: Dag / Trender.
class Segmented<T> extends StatelessWidget {
  const Segmented({
    super.key,
    required this.value,
    required this.options,
    required this.onChanged,
  });
  final T value;
  final List<(T, String)> options;
  final ValueChanged<T> onChanged;

  @override
  Widget build(BuildContext context) => FittedBox(
    fit: BoxFit.scaleDown,
    alignment: Alignment.centerLeft,
    child: Container(
      padding: const EdgeInsets.all(2),
      decoration: ShapeDecoration(
        color: context.frisk.surface,
        shape: StadiumBorder(
          side: BorderSide(color: context.frisk.line, width: 1.5),
        ),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final (v, name) in options)
            Semantics(
              button: true,
              selected: v == value,
              child: InkWell(
                customBorder: const StadiumBorder(),
                onTap: () => onChanged(v),
                child: Container(
                  constraints: const BoxConstraints(minHeight: 34),
                  padding: const EdgeInsets.symmetric(
                    horizontal: 13,
                    vertical: 7,
                  ),
                  decoration: ShapeDecoration(
                    color: v == value ? context.colors.primaryContainer : null,
                    shape: const StadiumBorder(),
                  ),
                  child: Text(
                    name,
                    style: context.text.labelMedium!.copyWith(
                      color: v == value
                          ? context.colors.primary
                          : context.frisk.muted,
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    ),
  );
}

/// A round green button with − or +.
class RoundStep extends StatelessWidget {
  const RoundStep({
    super.key,
    required this.icon,
    required this.label,
    required this.onTap,
    this.size = 32,
  });
  final IconData icon;
  final String label;
  final VoidCallback? onTap;
  final double size;

  @override
  Widget build(BuildContext context) => IconButton(
    icon: Icon(icon),
    iconSize: size < 40 ? size * 0.57 : size * 0.5,
    tooltip: label,
    onPressed: onTap,
    padding: EdgeInsets.zero,
    constraints: BoxConstraints.tightFor(width: size, height: size),
    style: IconButton.styleFrom(
      backgroundColor: context.colors.primaryContainer,
      foregroundColor: context.colors.primary,
      minimumSize: Size.square(size),
    ),
  );
}

/// "− 4 portioner +"
class Counter extends StatelessWidget {
  const Counter({
    super.key,
    required this.value,
    required this.label,
    required this.onLess,
    required this.onMore,
    this.small = false,
  });
  final String value, label;
  final VoidCallback? onLess, onMore;
  final bool small;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    Widget step(IconData icon, String label, VoidCallback? onTap) =>
        GestureDetector(
          // a finger may land on the edge round it as well
          behavior: HitTestBehavior.opaque,
          excludeFromSemantics: true,
          onTap: onTap,
          child: Padding(
            padding: EdgeInsets.all(small ? 3 : 5),
            child: RoundStep(
              icon: icon,
              label: label,
              onTap: onTap,
              size: small ? 28 : 32,
            ),
          ),
        );
    return DecoratedBox(
      decoration: ShapeDecoration(
        color: context.frisk.surface,
        shape: StadiumBorder(side: BorderSide(color: context.frisk.line)),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          step(Ic.minusBold, l.less, onLess),
          ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 26),
            child: Text(
              value,
              textAlign: TextAlign.center,
              style: context.even(
                context.text.titleSmall!.copyWith(
                  fontSize: small ? 15 : 17,
                  fontWeight: FontWeight.w800,
                ),
              ),
            ),
          ),
          Text(label, style: context.small.copyWith(fontSize: small ? 13 : 14)),
          const SizedBox(width: 3),
          step(Ic.plusBold, l.more, onMore),
        ],
      ),
    );
  }
}

/// How much: − a number + and its unit.
class AmountRow extends StatelessWidget {
  const AmountRow({
    super.key,
    required this.controller,
    required this.onChanged,
    required this.onStep,
    this.label,
    this.unit,
    this.units = const [],
    this.onUnit,
    this.clearable = false,
  });
  final TextEditingController controller;
  final VoidCallback onChanged;

  /// −1 or 1.
  final ValueChanged<int> onStep;
  final String? label;
  final String? unit;

  /// What to choose between: the stored word and how it is shown.
  final List<(String?, String)> units;
  final ValueChanged<String?>? onUnit;
  final bool clearable;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(label ?? l.amount, style: context.small),
        const SizedBox(height: 8),
        LayoutBuilder(builder: (context, box) => _row(context, box.maxWidth)),
      ],
    );
  }

  Widget _row(BuildContext context, double width) {
    final l = context.l10n;
    // on the smallest phones the number gets what room there is
    final tight = width < 320 && units.length > 1;
    final size = tight ? 44.0 : 48.0;
    return Row(
      spacing: tight ? 5 : 8,
      children: [
        RoundStep(
          icon: Ic.minusBold,
          label: l.less,
          size: size,
          onTap: () => onStep(-1),
        ),
        Expanded(
          child: TextField(
            key: const ValueKey('amount'),
            controller: controller,
            onChanged: (_) => onChanged(),
            textAlign: TextAlign.center,
            keyboardType: const TextInputType.numberWithOptions(decimal: true),
            style: context.text.bodyLarge!.copyWith(
              fontSize: 20,
              height: 1.2,
              fontWeight: FontWeight.w700,
            ),
            decoration: InputDecoration(
              hintText: '–',
              contentPadding: const EdgeInsets.symmetric(vertical: 12),
              suffixIcon: !clearable
                  ? null
                  : ValueListenableBuilder(
                      valueListenable: controller,
                      builder: (_, v, _) => v.text.isEmpty
                          ? const SizedBox.shrink()
                          : IconButton(
                              icon: const Icon(Ic.close, size: 16),
                              tooltip: l.noAmount,
                              padding: EdgeInsets.zero,
                              constraints: BoxConstraints.tightFor(
                                width: tight ? 26 : 40,
                                height: 44,
                              ),
                              onPressed: () {
                                controller.clear();
                                onChanged();
                              },
                            ),
                    ),
              suffixIconConstraints: const BoxConstraints(),
            ),
          ),
        ),
        RoundStep(
          icon: Ic.plusBold,
          label: l.more,
          size: size,
          onTap: () => onStep(1),
        ),
        if (units.isNotEmpty)
          ConstrainedBox(
            constraints: BoxConstraints(maxWidth: tight ? 88 : 116),
            child: units.length == 1
                ? Text(units.first.$2, style: context.muted)
                : Select<String?>(
                    value: unit,
                    options: units,
                    onChanged: (u) => onUnit?.call(u),
                  ),
          ),
      ],
    );
  }
}

/// Small fields side by side, as many as there is room for.
class FieldGrid extends StatelessWidget {
  const FieldGrid({super.key, required this.children, this.minWidth = 140});

  final List<Widget> children;
  final double minWidth;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      const gap = 12.0;
      // one alone doesn't take the whole row
      final most = children.length.clamp(2, 4);
      final n = ((box.maxWidth + gap) / (minWidth + gap)).floor().clamp(
        1,
        most,
      );
      final w = (box.maxWidth - gap * (n - 1)) / n;
      return Wrap(
        spacing: gap,
        runSpacing: gap,
        children: [for (final c in children) SizedBox(width: w, child: c)],
      );
    },
  );
}

/// Chips on as many rows as they need.
class Chips extends StatelessWidget {
  const Chips({super.key, required this.children});

  final List<Widget> children;

  @override
  Widget build(BuildContext context) =>
      Wrap(spacing: 8, runSpacing: 8, children: children);
}

/// A chip that is chosen or not.
class Pick extends StatelessWidget {
  const Pick(
    this.label, {
    super.key,
    required this.on,
    required this.onTap,
    this.count,
  });
  final String label;
  final bool on;
  final VoidCallback? onTap;
  final int? count;

  @override
  Widget build(BuildContext context) => FilterChip(
    label: count == null
        ? Text(label)
        : Text.rich(
            TextSpan(
              text: label,
              children: [TextSpan(text: '  $count', style: context.small)],
            ),
          ),
    selected: on,
    showCheckmark: false,
    onSelected: onTap == null ? null : (_) => onTap!(),
  );
}

/// A plant's colour, which Balans counts.
class ColorPick extends StatelessWidget {
  const ColorPick({super.key, required this.value, required this.onChanged});
  final String? value;
  final ValueChanged<String?> onChanged;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Field(
      l.colorTitle,
      child: Chips(
        children: [
          for (final c in FriskColors.plants.keys)
            FilterChip(
              avatar: ColorDot(c),
              label: Text(plantColor(l, c)),
              selected: value == c,
              showCheckmark: false,
              onSelected: (on) => onChanged(on ? c : null),
            ),
        ],
      ),
    );
  }
}

/// A row to tap: something found, with a value at the end.
class Hit extends StatelessWidget {
  const Hit({
    super.key,
    required this.title,
    required this.onTap,
    this.detail = '',
    this.value = '',
    this.icon,
    this.accent = false,
    this.goes = false,
    this.leading,
    this.last = false,
  });

  /// The end of a card: without the line under it.
  final bool last;

  /// Leads further in: an arrow at the end.
  final bool goes;
  final String title, detail, value;
  final VoidCallback? onTap;
  final IconData? icon;
  final Widget? leading;

  /// Something to do, and not something found: green, with its icon.
  final bool accent;

  @override
  Widget build(BuildContext context) => InkWell(
    onTap: onTap,
    child: Container(
      constraints: const BoxConstraints(minHeight: 46),
      padding: const EdgeInsets.symmetric(vertical: 10, horizontal: 6),
      decoration: last
          ? null
          : BoxDecoration(
              border: Border(bottom: BorderSide(color: context.frisk.line)),
            ),
      child: Row(
        children: [
          if (leading != null) ...[leading!, const SizedBox(width: 12)],
          if (icon != null) ...[
            Icon(icon, size: 17, color: context.colors.primary),
            const SizedBox(width: 10),
          ],
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  title,
                  style: accent
                      ? context.text.bodyMedium!.copyWith(
                          color: context.colors.primary,
                          fontWeight: FontWeight.w700,
                        )
                      : null,
                ),
                if (detail.isNotEmpty) Text(detail, style: context.small),
              ],
            ),
          ),
          if (value.isNotEmpty) ...[
            const SizedBox(width: 10),
            Text(value, style: context.even(context.small)),
          ],
          if (goes) ...[
            const SizedBox(width: 10),
            Icon(Ic.chevronRight, size: 18, color: context.frisk.muted),
          ],
        ],
      ),
    ),
  );
}

/// A row to choose, with a picture or an icon in a square before it.
class ChoiceRow extends StatelessWidget {
  const ChoiceRow({
    super.key,
    required this.title,
    required this.onTap,
    this.detail = '',
    this.icon,
    this.picture,
    this.trailing,
    this.dashed = false,
  });
  final String title, detail;
  final VoidCallback? onTap;
  final IconData? icon;
  final Widget? picture, trailing;

  /// Something of one's own, and not one of those listed.
  final bool dashed;

  @override
  Widget build(BuildContext context) => InkWell(
    onTap: onTap,
    borderRadius: BorderRadius.circular(10),
    child: Container(
      constraints: const BoxConstraints(minHeight: 60),
      padding: const EdgeInsets.all(6),
      decoration: dashed
          ? BoxDecoration(
              border: Border.all(color: context.frisk.line, width: 1.5),
              borderRadius: BorderRadius.circular(10),
            )
          : null,
      child: Row(
        spacing: 12,
        children: [
          ClipRRect(
            borderRadius: BorderRadius.circular(8),
            child: SizedBox.square(
              dimension: 48,
              child:
                  picture ??
                  ColoredBox(
                    color: context.colors.primaryContainer,
                    child: Icon(icon, size: 20, color: context.colors.primary),
                  ),
            ),
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(title),
                if (detail.isNotEmpty) Text(detail, style: context.small),
              ],
            ),
          ),
          ?trailing,
        ],
      ),
    ),
  );
}

/// Something to tick; with a line about it, in a box of its own.
class CheckRow extends StatelessWidget {
  const CheckRow(
    this.title, {
    super.key,
    required this.on,
    required this.onChanged,
    this.help,
  });
  final String title;
  final String? help;
  final bool on;
  final ValueChanged<bool>? onChanged;

  @override
  Widget build(BuildContext context) {
    final box = help != null;
    return MergeSemantics(
      child: InkWell(
        borderRadius: radius,
        onTap: onChanged == null ? null : () => onChanged!(!on),
        child: Container(
          constraints: const BoxConstraints(minHeight: 44),
          padding: box
              ? const EdgeInsets.fromLTRB(4, 8, 14, 10)
              : EdgeInsets.zero,
          decoration: box
              ? BoxDecoration(
                  color: on ? context.colors.primaryContainer : null,
                  borderRadius: radius,
                  border: Border.all(
                    color: on ? context.colors.primary : context.frisk.line,
                    width: 1.5,
                  ),
                )
              : null,
          child: Row(
            crossAxisAlignment: box
                ? CrossAxisAlignment.start
                : CrossAxisAlignment.center,
            children: [
              SizedBox.square(
                dimension: box ? 36 : 18,
                child: Checkbox(
                  materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  visualDensity: VisualDensity.compact,
                  value: on,
                  onChanged: onChanged == null ? null : (v) => onChanged!(v!),
                ),
              ),
              SizedBox(width: box ? 6 : 10),
              Expanded(
                child: Padding(
                  padding: EdgeInsets.only(top: box ? 5 : 0),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        title,
                        style: context.text.labelLarge!.copyWith(fontSize: 16),
                      ),
                      if (help != null) Text(help!, style: context.small),
                    ],
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// A field with a round + after it: adds what is written.
class AddField extends StatelessWidget {
  const AddField({
    super.key,
    required this.controller,
    required this.hint,
    required this.onAdd,
    this.onChanged,
    this.focusNode,
    this.autofocus = false,
  });
  final TextEditingController controller;
  final String hint;
  final VoidCallback onAdd;
  final ValueChanged<String>? onChanged;
  final FocusNode? focusNode;
  final bool autofocus;

  @override
  Widget build(BuildContext context) {
    OutlineInputBorder line(Color c) => OutlineInputBorder(
      borderRadius: BorderRadius.circular(99),
      borderSide: BorderSide(color: c, width: 1.5),
    );
    return Row(
      spacing: 8,
      children: [
        Expanded(
          child: TextField(
            controller: controller,
            focusNode: focusNode,
            autofocus: autofocus,
            onChanged: onChanged,
            // stays in the field: the next thing, straight away
            onEditingComplete: onAdd,
            textInputAction: TextInputAction.done,
            textCapitalization: TextCapitalization.sentences,
            style: context.text.bodyLarge!.copyWith(height: 1.45),
            decoration: InputDecoration(
              hintText: hint,
              hintStyle: context.text.bodyLarge!.copyWith(
                height: 1.45,
                color: context.frisk.muted,
              ),
              contentPadding: const EdgeInsets.symmetric(
                horizontal: 18,
                vertical: 14,
              ),
              border: line(context.frisk.line),
              enabledBorder: line(context.frisk.line),
              focusedBorder: line(context.colors.primary),
            ),
          ),
        ),
        if (context.narrow)
          IconButton.filled(
            icon: const Icon(Ic.plusBold, size: 22),
            tooltip: context.l10n.add,
            onPressed: onAdd,
            style: IconButton.styleFrom(
              minimumSize: const Size.square(52),
              backgroundColor: context.colors.primary,
              foregroundColor: context.colors.onPrimary,
            ),
          )
        else
          FilledButton.icon(
            onPressed: onAdd,
            style: FilledButton.styleFrom(minimumSize: const Size(0, 52)),
            icon: const Icon(Ic.plusBold),
            label: Text(context.l10n.add),
          ),
      ],
    );
  }
}

/// "idag 11:25", "igår 11:25", "måndag 14 dec."; `seconds` since 1970.
String whenText(L10n l, int seconds) {
  final t = DateTime.fromMillisecondsSinceEpoch(seconds * 1000);
  final time = DateFormat('HH:mm').format(t);
  final day = dayText(t);
  if (day == today()) return l.atTime(time);
  if (day == dayText(dayOf(today()).subtract(const Duration(days: 1)))) {
    return l.atYesterday(time);
  }
  return t.year == DateTime.now().year
      ? DateFormat('d MMM').format(t)
      : DateFormat('d MMM yyyy').format(t);
}

/// The keyboard's height. iOS lets it swing a little below nothing as it goes away.
double keyboardOf(BuildContext context) =>
    MediaQuery.viewInsetsOf(context).bottom.clamp(0, double.infinity);

/// Something to choose or fill in over the page, with a title and a way out: from the
/// bottom on a phone, where a thumb reaches it; a window in the middle on a computer.
/// `scroll: false`: what is in it scrolls by itself (and `tall` says how high it is).
/// `live`: a title that changes as what is in it does. `form`: much may be written in it,
/// so it isn't dragged away or closed by a tap beside it.
///
/// There is never a window on a window: one opened from another becomes a step in it, with
/// a way back to the one before.
Future<T?> showAppSheet<T>(
  BuildContext context,
  WidgetBuilder builder, {
  String? title,
  String? sub,
  ValueListenable<String>? live,
  bool scroll = true,
  bool tall = false,
  bool form = false,
  double width = 520,
}) async {
  final step = _Step(
    builder,
    title: title,
    sub: sub,
    live: live,
    scroll: scroll,
    tall: tall,
    width: width,
  );
  final within = context.getInheritedWidgetOfExactType<_Within>()?.steps;
  if (within != null) {
    within.add(step);
    return await step.done.future as T?;
  }
  final steps = _Steps(step);
  final navigator = Navigator.of(context, rootNavigator: true);
  final themes = InheritedTheme.capture(from: context, to: navigator.context);
  final Object? result = await navigator.push<Object?>(
    context.narrow
        ? _SheetRoute(
            steps,
            form: form,
            capturedThemes: themes,
            barrierLabel: context.l10n.close,
          )
        : _WindowRoute(
            steps,
            form: form,
            themes: themes,
            context: navigator.context,
          ),
  );
  steps.end();
  return result as T?;
}

/// What a window shows, or showed before something was opened from it.
class _Step {
  _Step(
    this.builder, {
    required this.title,
    required this.sub,
    required this.live,
    required this.scroll,
    required this.tall,
    required this.width,
  });
  final WidgetBuilder builder;
  final String? title, sub;
  final ValueListenable<String>? live;
  final bool scroll, tall;
  final double width;
  final key = GlobalKey();
  final done = Completer<Object?>();
}

class _Steps extends ChangeNotifier {
  _Steps(_Step first) : all = [first];
  final List<_Step> all;

  void add(_Step s) {
    all.add(s);
    notifyListeners();
  }

  /// Back to the one before, with what was chosen.
  void back(Object? result) {
    final s = all.removeLast();
    notifyListeners();
    s.done.complete(result);
  }

  /// The window closed: nothing was chosen in what was open.
  void end() {
    for (final s in all.skip(1)) {
      if (!s.done.isCompleted) s.done.complete(null);
    }
  }
}

class _Within extends InheritedWidget {
  const _Within(this.steps, {required super.child});
  final _Steps steps;

  @override
  bool updateShouldNotify(_Within old) => false;
}

/// Closing goes one step back, until there is only the first.
mixin _Stepping on ModalRoute<Object?> {
  _Steps get steps;

  /// Dragged down on a phone, all of it goes: it is on its way out already.
  bool get _inside => steps.all.length > 1 && animation!.value > 0.999;

  @override
  RoutePopDisposition get popDisposition =>
      steps.all.length > 1 ? RoutePopDisposition.pop : super.popDisposition;

  @override
  bool didPop(Object? result) {
    if (!_inside) return super.didPop(result);
    steps.back(result);
    return false;
  }
}

class _SheetRoute extends ModalBottomSheetRoute<Object?> with _Stepping {
  _SheetRoute(
    this.steps, {
    required bool form,
    required super.capturedThemes,
    required super.barrierLabel,
  }) : super(
         builder: (_) => _Window(steps, form: form, low: true),
         isScrollControlled: true,
         useSafeArea: true,
         showDragHandle: false,
         enableDrag: !form,
         isDismissible: !form,
         modalBarrierColor: const Color(0x990B110E),
       );
  @override
  final _Steps steps;
}

class _WindowRoute extends DialogRoute<Object?> with _Stepping {
  _WindowRoute(
    this.steps, {
    required bool form,
    required super.themes,
    required super.context,
  }) : super(
         builder: (_) => _Window(steps, form: form, low: false),
         barrierDismissible: !form,
         barrierColor: const Color(0x990B110E),
       );
  @override
  final _Steps steps;
}

/// A window and its steps: the last shows, those before keep what is in them.
class _Window extends StatelessWidget {
  const _Window(this.steps, {required this.form, required this.low});
  final _Steps steps;
  final bool form;

  /// From the bottom of a phone.
  final bool low;

  @override
  Widget build(BuildContext context) => _Within(
    steps,
    child: ListenableBuilder(
      listenable: steps,
      builder: (context, _) {
        final body = Stack(
          alignment: Alignment.topCenter,
          children: [
            for (final (i, s) in steps.all.indexed)
              Offstage(
                key: s.key,
                offstage: s != steps.all.last,
                child: ExcludeFocus(
                  excluding: s != steps.all.last,
                  child: low
                      ? _low(context, s, first: i == 0)
                      : _middle(context, s, first: i == 0),
                ),
              ),
          ],
        );
        return low
            ? body
            : Dialog(
                insetPadding: const EdgeInsets.all(24),
                clipBehavior: Clip.antiAlias,
                child: body,
              );
      },
    ),
  );

  Widget _inside(_Step s, double bottom, {required bool first}) => Padding(
    padding: EdgeInsets.fromLTRB(20, 0, 12, bottom),
    child: Column(
      mainAxisSize: s.tall ? MainAxisSize.max : MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (s.live == null)
          _SheetHead(s.title, sub: s.sub, first: first)
        else
          ValueListenableBuilder(
            valueListenable: s.live!,
            builder: (_, title, _) => _SheetHead(title, first: first),
          ),
        const SizedBox(height: 10),
        Flexible(
          fit: s.tall ? FlexFit.tight : FlexFit.loose,
          child: Padding(
            padding: const EdgeInsets.only(right: 8),
            child: s.scroll
                ? SingleChildScrollView(child: Builder(builder: s.builder))
                : Builder(builder: s.builder),
          ),
        ),
      ],
    ),
  );

  Widget _low(BuildContext context, _Step s, {required bool first}) {
    final keyboard = keyboardOf(context);
    final safe = MediaQuery.viewPaddingOf(context).bottom;
    final sheet = _inside(
      s,
      20 + (keyboard > 0 ? keyboard : safe),
      first: first,
    );
    final body = Padding(
      padding: EdgeInsets.only(top: form ? 14 : 8),
      child: form
          ? sheet
          : Stack(
              alignment: Alignment.topCenter,
              children: [
                Padding(padding: const EdgeInsets.only(top: 12), child: sheet),
                Container(
                  width: 36,
                  height: 4,
                  decoration: BoxDecoration(
                    color: context.frisk.muted.withValues(alpha: 0.5),
                    borderRadius: BorderRadius.circular(2),
                  ),
                ),
              ],
            ),
    );
    return s.tall
        ? SizedBox(
            height: MediaQuery.sizeOf(context).height * 0.88,
            child: body,
          )
        : body;
  }

  Widget _middle(BuildContext context, _Step s, {required bool first}) =>
      ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: s.width,
          minWidth: s.width.clamp(0, 520),
          maxHeight: (MediaQuery.sizeOf(context).height * 0.86).clamp(200, 760),
        ),
        child: Padding(
          padding: const EdgeInsets.only(top: 12),
          child: _inside(s, 20, first: first),
        ),
      );
}

/// A window's title, and the way out: a cross, or an arrow back to the step before.
class _SheetHead extends StatelessWidget {
  const _SheetHead(this.title, {this.sub, this.first = true});
  final String? title, sub;
  final bool first;

  @override
  Widget build(BuildContext context) => Row(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      if (!first)
        Transform.translate(
          offset: const Offset(-10, 0),
          child: IconButton(
            icon: const Icon(Ic.arrowLeft),
            tooltip: context.l10n.back,
            onPressed: () => Navigator.maybePop(context),
          ),
        ),
      Expanded(
        child: Padding(
          padding: const EdgeInsets.only(top: 8),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (title != null)
                Semantics(
                  header: true,
                  child: Text(title!, style: context.text.titleLarge),
                ),
              if (sub != null) Text(sub!, style: context.small),
            ],
          ),
        ),
      ),
      if (first)
        IconButton(
          icon: const Icon(Ic.close),
          tooltip: context.l10n.close,
          onPressed: () => Navigator.maybePop(context),
        ),
    ],
  );
}

/// Something that belongs beside the page: its filters, or what a recipe is made with.
/// From below on a phone, like everything else; a panel at the right on a computer, where
/// the page still shows. `actions` stay at its bottom.
Future<T?> showBeside<T>(
  BuildContext context, {
  required String title,
  required WidgetBuilder builder,
  WidgetBuilder? actions,
}) => context.narrow
    ? showAppSheet<T>(
        context,
        (context) => Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Flexible(child: SingleChildScrollView(child: builder(context))),
            if (actions != null) ...[
              const SizedBox(height: 14),
              actions(context),
            ],
          ],
        ),
        title: title,
        scroll: false,
      )
    : _sidePanel<T>(context, title: title, builder: builder, actions: actions);

/// "Rensa filter" and "Visa …", at the bottom of what is beside a page.
class BesideActions extends StatelessWidget {
  const BesideActions({super.key, required this.clear, required this.show});

  /// None: there is nothing to clear.
  final VoidCallback? clear;
  final String show;

  @override
  Widget build(BuildContext context) => Row(
    spacing: 10,
    children: [
      Expanded(
        child: OutlinedButton(
          onPressed: clear,
          child: Text(context.l10n.clearFilters),
        ),
      ),
      Expanded(
        child: FilledButton(
          onPressed: () => Navigator.pop(context),
          child: Text(show),
        ),
      ),
    ],
  );
}

Future<T?> _sidePanel<T>(
  BuildContext context, {
  required String title,
  required WidgetBuilder builder,
  required WidgetBuilder? actions,
}) => showGeneralDialog<T>(
  context: Navigator.of(context, rootNavigator: true).context,
  barrierDismissible: true,
  barrierLabel: context.l10n.close,
  barrierColor: const Color(0x990B110E),
  transitionDuration: const Duration(milliseconds: 200),
  transitionBuilder: (context, a, _, child) => SlideTransition(
    position: Tween(
      begin: const Offset(1, 0),
      end: Offset.zero,
    ).animate(CurvedAnimation(parent: a, curve: Curves.easeOutCubic)),
    child: child,
  ),
  pageBuilder: (context, _, _) => Align(
    alignment: Alignment.centerRight,
    child: SizedBox(
      width: MediaQuery.sizeOf(context).width.clamp(0, 400),
      child: Material(
        color: context.frisk.surface,
        child: SafeArea(
          left: false,
          child: Padding(
            padding: EdgeInsets.only(bottom: keyboardOf(context)),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Padding(
                  padding: const EdgeInsets.fromLTRB(20, 10, 12, 10),
                  child: _SheetHead(title),
                ),
                const Divider(),
                Expanded(
                  child: SingleChildScrollView(
                    padding: const EdgeInsets.fromLTRB(20, 14, 20, 24),
                    child: builder(context),
                  ),
                ),
                if (actions != null) ...[
                  const Divider(),
                  Padding(
                    padding: const EdgeInsets.fromLTRB(20, 14, 20, 14),
                    child: actions(context),
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    ),
  ),
);

/// The buttons at the bottom of a sheet, side by side: what it is for, and maybe
/// taking it away.
class SheetActions extends StatelessWidget {
  const SheetActions({
    super.key,
    required this.main,
    this.onRemove,
    this.other,
  });
  final Widget main;
  final VoidCallback? onRemove;
  final Widget? other;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 18),
    child: Row(
      spacing: 10,
      children: [
        Expanded(child: main),
        if (other != null) Expanded(child: other!),
        if (onRemove != null)
          Expanded(child: RemoveButton(onPressed: onRemove!)),
      ],
    ),
  );
}

/// Takes something away; red, with a bin.
class RemoveButton extends StatelessWidget {
  const RemoveButton({super.key, required this.onPressed, this.label});
  final VoidCallback? onPressed;
  final String? label;

  @override
  Widget build(BuildContext context) => OutlinedButton.icon(
    onPressed: onPressed,
    style: OutlinedButton.styleFrom(
      foregroundColor: context.frisk.danger,
      iconColor: context.frisk.danger,
    ),
    icon: const Icon(Ic.trash),
    label: Text(label ?? context.l10n.remove),
  );
}

Future<bool> confirm(
  BuildContext context,
  String title, {
  String? help,
  String? yes,
}) async =>
    await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(title),
        content: help == null ? null : Text(help),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: Text(context.l10n.cancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: Text(yes ?? context.l10n.remove),
          ),
        ],
      ),
    ) ??
    false;

/// Asks for one line of text (a list's name).
Future<String?> askText(
  BuildContext context,
  String title, {
  required String label,
  String initial = '',
}) => showAppSheet<String>(
  context,
  (_) => _AskText(label: label, initial: initial),
  title: title,
  width: 380,
);

class _AskText extends StatefulWidget {
  const _AskText({required this.label, required this.initial});
  final String label, initial;

  @override
  State<_AskText> createState() => _AskTextState();
}

class _AskTextState extends State<_AskText> {
  late final _c = TextEditingController(text: widget.initial);

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  void _done() {
    if (_c.text.trim().isNotEmpty) Navigator.pop(context, _c.text.trim());
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      TextBox(
        controller: _c,
        autofocus: true,
        label: widget.label,
        onSubmitted: (_) => _done(),
      ),
      const SizedBox(height: 16),
      FilledButton(onPressed: _done, child: Text(context.l10n.save)),
    ],
  );
}

/// The small i after something: what it is or how it is worked out, in a small window.
/// Never the way to do anything: that is an arrow or a button.
class Info extends StatelessWidget {
  const Info(this.title, this.text, {super.key, this.more, this.low = false});
  final String title, text;

  /// No higher than a line of a heading.
  final bool low;

  /// Under the words: a picture, or a link to all of it.
  final Widget? more;

  @override
  Widget build(BuildContext context) => IconButton(
    icon: const Icon(Ic.info),
    iconSize: 17,
    color: context.frisk.muted,
    padding: EdgeInsets.zero,
    visualDensity: VisualDensity.compact,
    constraints: BoxConstraints.tightFor(width: 40, height: low ? 27 : 40),
    style: low
        ? IconButton.styleFrom(tapTargetSize: MaterialTapTargetSize.shrinkWrap)
        : null,
    tooltip: context.l10n.aboutThis(title.toLowerCase()),
    onPressed: () => showInfo(context, title, text, more: more),
  );
}

/// What an `Info` opens.
Future<void> showInfo(
  BuildContext context,
  String title,
  String text, {
  Widget? more,
}) => showAppSheet<void>(
  context,
  (_) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 14,
    children: [Text(text), ?more],
  ),
  title: title,
  width: 440,
);

/// What something is for in a line, and the rest behind a small i.
class Why extends StatelessWidget {
  const Why(this.short, {super.key, this.title, this.more});
  final String short;

  /// The window's, when there is more.
  final String? title, more;

  @override
  Widget build(BuildContext context) => Row(
    children: [
      Flexible(child: Text(short, style: context.small)),
      if (more != null) Info(title ?? context.l10n.howItWorks, more!),
    ],
  );
}

/// Closes the windows, and then goes somewhere from the page under them.
void leaveFor(BuildContext context, void Function(BuildContext page) go) {
  Navigator.of(context, rootNavigator: true).popUntil((r) => r is! PopupRoute);
  go(Frame.instance.navigator.currentContext!);
}

/// How a `Fold` looks: `large` for a page's main groups, `medium` for groups in a card or
/// a sheet, `small` for "more of this" in the middle of something.
enum FoldSize { small, medium, large }

/// Something that folds out, with an optional value and bar on its row. The chevron
/// points down when shut and up when open; a + always means adding.
class Fold extends StatefulWidget {
  const Fold({
    super.key,
    this.title = '',
    required this.child,
    this.trailing,
    this.head,
    this.size = FoldSize.medium,
    this.open = false,
    this.onToggle,
    this.edge = 4,
  });

  final String title;
  final String? trailing;

  /// The room at each end of a large one's row.
  final double edge;

  /// In place of the title and the value.
  final Widget? head;
  final Widget child;
  final FoldSize size;

  /// How it is at first; with `onToggle`, how it is.
  final bool open;
  final ValueChanged<bool>? onToggle;

  @override
  State<Fold> createState() => _FoldState();
}

class _FoldState extends State<Fold> {
  late bool _open = widget.open;

  @override
  void didUpdateWidget(Fold old) {
    super.didUpdateWidget(old);
    if (old.open != widget.open) _open = widget.open;
  }

  void _toggle() {
    setState(() => _open = !_open);
    widget.onToggle?.call(_open);
  }

  @override
  Widget build(BuildContext context) {
    final small = widget.size == FoldSize.small;
    final large = widget.size == FoldSize.large;
    final style = switch (widget.size) {
      FoldSize.small => context.text.labelMedium!.copyWith(
        fontWeight: const FontWeight(650),
        color: context.colors.primary,
      ),
      FoldSize.medium => context.text.titleSmall!.copyWith(
        fontWeight: const FontWeight(650),
      ),
      FoldSize.large => context.text.titleSmall!.copyWith(
        fontSize: 17,
        color: _open ? context.colors.primary : null,
      ),
    };
    final row = Row(
      mainAxisSize: small ? MainAxisSize.min : MainAxisSize.max,
      children: [
        if (widget.head != null)
          Expanded(child: widget.head!)
        else if (small)
          Flexible(child: Text(widget.title, style: style))
        else
          Expanded(child: Text(widget.title, style: style)),
        if (widget.trailing != null) ...[
          const SizedBox(width: 10),
          Text(
            widget.trailing!,
            style: context.even(
              context.small.copyWith(fontWeight: FontWeight.w600),
            ),
          ),
        ],
        SizedBox(width: small ? 4 : 10),
        AnimatedRotation(
          turns: _open ? 0.5 : 0,
          duration: const Duration(milliseconds: 150),
          child: Icon(
            Ic.chevronDown,
            size: small ? 16 : 19,
            color: small ? context.colors.primary : context.frisk.muted,
          ),
        ),
      ],
    );
    final head = Semantics(
      button: true,
      expanded: _open,
      child: InkWell(
        borderRadius: BorderRadius.circular(8),
        onTap: _toggle,
        child: Container(
          constraints: BoxConstraints(
            minHeight: large
                ? 56
                : small
                ? 36
                : 44,
          ),
          padding: EdgeInsets.symmetric(horizontal: large ? widget.edge : 0),
          child: row,
        ),
      ),
    );
    final body = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (small)
          Align(alignment: Alignment.centerLeft, child: head)
        else
          head,
        if (_open)
          Padding(
            padding: EdgeInsets.only(bottom: large ? 14 : 8, top: 2),
            child: widget.child,
          ),
      ],
    );
    return large
        ? DecoratedBox(
            decoration: BoxDecoration(
              border: Border(bottom: BorderSide(color: context.frisk.line)),
            ),
            child: body,
          )
        : body;
  }
}
