import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../../l10n/l10n.dart';
import 'theme.dart';

export '../../l10n/l10n.dart';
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
        icon: Icons.error_outline,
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

/// A page's scrolling content, no wider than is comfortable to read.
class PageList extends StatelessWidget {
  const PageList({super.key, required this.children, this.maxWidth = 720});

  final List<Widget> children;
  final double maxWidth;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final side = ((box.maxWidth - maxWidth) / 2).clamp(16.0, double.infinity);
      return ListView(
        padding: EdgeInsets.fromLTRB(side, 8, side, 96),
        children: children,
      );
    },
  );
}

class Panel extends StatelessWidget {
  const Panel({
    super.key,
    required this.child,
    this.padding = const EdgeInsets.all(16),
  });

  final Widget child;
  final EdgeInsets padding;

  @override
  Widget build(BuildContext context) => Container(
    width: double.infinity,
    padding: padding,
    decoration: BoxDecoration(
      color: context.frisk.soft,
      borderRadius: BorderRadius.circular(14),
    ),
    child: child,
  );
}

class Heading extends StatelessWidget {
  const Heading(this.text, {super.key, this.trailing});

  final String text;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 24, bottom: 8),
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
    padding: const EdgeInsets.symmetric(vertical: 56, horizontal: 24),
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
          Text(help!, style: context.small, textAlign: TextAlign.center),
        ],
        if (action != null) ...[const SizedBox(height: 16), action!],
      ],
    ),
  );
}

/// A thin bar, 0–1; copper when over.
class Meter extends StatelessWidget {
  const Meter(this.share, {super.key, this.color, this.over = false});

  final double share;
  final Color? color;
  final bool over;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: ClipRRect(
      borderRadius: BorderRadius.circular(4),
      child: LinearProgressIndicator(
        value: share.isFinite ? share.clamp(0, 1) : 0,
        minHeight: 6,
        backgroundColor: context.frisk.line,
        color: over ? context.frisk.copper : color ?? context.colors.primary,
      ),
    ),
  );
}

class SearchField extends StatelessWidget {
  const SearchField({
    super.key,
    required this.controller,
    required this.hint,
    required this.onChanged,
    this.autofocus = false,
  });

  final TextEditingController controller;
  final String hint;
  final ValueChanged<String> onChanged;
  final bool autofocus;

  @override
  Widget build(BuildContext context) => TextField(
    controller: controller,
    autofocus: autofocus,
    onChanged: onChanged,
    textInputAction: TextInputAction.search,
    decoration: InputDecoration(
      hintText: hint,
      prefixIcon: const Icon(Icons.search),
      suffixIcon: ValueListenableBuilder(
        valueListenable: controller,
        builder: (context, v, _) => v.text.isEmpty
            ? const SizedBox.shrink()
            : IconButton(
                icon: const Icon(Icons.close),
                tooltip: context.l10n.close,
                onPressed: () {
                  controller.clear();
                  onChanged('');
                },
              ),
      ),
    ),
  );
}

class NumberField extends StatelessWidget {
  const NumberField({
    super.key,
    required this.controller,
    required this.label,
    this.autofocus = false,
    this.onChanged,
  });

  final TextEditingController controller;
  final String label;
  final bool autofocus;
  final ValueChanged<String>? onChanged;

  @override
  Widget build(BuildContext context) => TextField(
    controller: controller,
    autofocus: autofocus,
    onChanged: onChanged,
    keyboardType: const TextInputType.numberWithOptions(decimal: true),
    decoration: InputDecoration(labelText: label),
  );
}

/// Small fields side by side, as many as there is room for.
class FieldGrid extends StatelessWidget {
  const FieldGrid({super.key, required this.children, this.minWidth = 150});

  final List<Widget> children;
  final double minWidth;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      const gap = 10.0;
      final n = ((box.maxWidth + gap) / (minWidth + gap)).floor().clamp(1, 4);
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
  Widget build(BuildContext context) => Wrap(
    spacing: 8,
    // for a finger each has room around it already, for a mouse it doesn't
    runSpacing:
        Theme.of(context).materialTapTargetSize == MaterialTapTargetSize.padded
        ? 0
        : 8,
    children: children,
  );
}

/// The keyboard's height. iOS lets it swing a little below nothing as it goes away.
double keyboardOf(BuildContext context) =>
    MediaQuery.viewInsetsOf(context).bottom.clamp(0, double.infinity);

/// A sheet from the bottom that makes room for the keyboard.
Future<T?> showAppSheet<T>(BuildContext context, WidgetBuilder builder) =>
    showModalBottomSheet<T>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      builder: (context) => Padding(
        padding: EdgeInsets.only(
          left: 20,
          right: 20,
          bottom: 20 + keyboardOf(context),
        ),
        child: builder(context),
      ),
    );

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
}) => showDialog<String>(
  context: context,
  builder: (context) => _AskText(title: title, label: label, initial: initial),
);

class _AskText extends StatefulWidget {
  const _AskText({
    required this.title,
    required this.label,
    required this.initial,
  });
  final String title, label, initial;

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
  Widget build(BuildContext context) => AlertDialog(
    title: Text(widget.title),
    content: TextField(
      controller: _c,
      autofocus: true,
      decoration: InputDecoration(labelText: widget.label),
      onSubmitted: (_) => _done(),
    ),
    actions: [
      TextButton(
        onPressed: () => Navigator.pop(context),
        child: Text(context.l10n.cancel),
      ),
      FilledButton(onPressed: _done, child: Text(context.l10n.save)),
    ],
  );
}

/// Something that folds out, with an optional value and bar on its row.
class Fold extends StatefulWidget {
  const Fold({
    super.key,
    required this.title,
    required this.child,
    this.trailing,
    this.share,
  });

  final String title;
  final String? trailing;
  final double? share;
  final Widget child;

  @override
  State<Fold> createState() => _FoldState();
}

class _FoldState extends State<Fold> {
  bool _open = false;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Semantics(
        button: true,
        expanded: _open,
        child: InkWell(
          borderRadius: BorderRadius.circular(8),
          onTap: () => setState(() => _open = !_open),
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 12),
            child: Row(
              children: [
                Expanded(
                  flex: 2,
                  child: Text(widget.title, style: context.text.labelLarge),
                ),
                if (widget.share != null)
                  Expanded(flex: 3, child: Meter(widget.share!)),
                if (widget.trailing != null)
                  SizedBox(
                    width: 76,
                    child: Text(
                      widget.trailing!,
                      style: context.small,
                      textAlign: TextAlign.end,
                    ),
                  ),
                Icon(_open ? Icons.expand_less : Icons.expand_more),
              ],
            ),
          ),
        ),
      ),
      if (_open) widget.child,
    ],
  );
}
