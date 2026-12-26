import 'package:material_ui/material_ui.dart';

import '../library/grocery_page.dart';
import '../out/dish_editor.dart';
import '../out/dish_page.dart';
import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../products/products.dart';
import '../tips/tips.dart';
import '../training/session_form.dart';
import '../ui/widgets.dart';
import 'line_sheet.dart';
import 'body_form.dart';

const _meals = ['breakfast', 'lunch', 'dinner', 'snack'];

/// "1½ dl", or "2 portioner" for what is counted in portions.
String entryAmount(L10n l, EntryView e) => e.kind == 'grocery'
    ? e.amountText
    : e.amount == 1
    ? l.onePortion
    : l.portions(e.amountText);

/// What a day can hold.
enum Loggable { food, training, body }

/// "Lägg till i lunch": finding something to log, and how much of it. With `first` it is
/// "Logga": everything a day can hold, that first.
Future<void> openLogSearch(
  BuildContext context,
  String day,
  String meal, {
  Loggable? first,
}) async {
  final l = context.l10n;
  final messenger = ScaffoldMessenger.of(context);
  final title = ValueNotifier(
    first != null ? l.logIt : l.addTo(mealName(l, meal).toLowerCase()),
  );
  final to = await showAppSheet<String>(
    context,
    (_) => _AddSheet(day: day, meal: meal, title: title, first: first),
    live: title,
    scroll: false,
    tall: true,
    width: 560,
  );
  if (to != null) say(messenger, l.logged(mealName(l, to).toLowerCase()));
}

/// The amount sheet for something found (or a recipe from its page).
/// `picks`: alternatives and kinds picked there. Returns the meal it was logged to.
Future<String?> openAmount(
  BuildContext context, {
  required String day,
  required String meal,
  required String kind,
  required String id,
  String? picks,
}) async {
  final LogOptions o;
  try {
    o = await core.logOptions(kind: kind, id: id);
  } catch (e) {
    if (context.mounted) {
      say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
    return null;
  }
  if (!context.mounted) return null;
  final title = ValueNotifier(o.title);
  return showAppSheet<String>(
    context,
    (_) => _AmountForm(
      day: day,
      meal: meal,
      kind: kind,
      id: id,
      options: o,
      picks: picks,
      title: title,
    ),
    live: title,
  );
}

/// "Logga" on a recipe's, an ingredient's or a dish's page: to the meal of the hour, and
/// says so.
Future<void> logThis(
  BuildContext context,
  String kind,
  String id, {
  String? picks,
}) async {
  final l = context.l10n;
  final messenger = ScaffoldMessenger.of(context);
  final meal = await openAmount(
    context,
    day: today(),
    meal: core.mealAt(hour: DateTime.now().hour),
    kind: kind,
    id: id,
    picks: picks,
  );
  if (meal != null) say(messenger, l.logged(mealName(l, meal).toLowerCase()));
}

/// Changing something logged.
Future<void> openEntry(BuildContext context, String day, EntryView e) async {
  if (e.kind == 'quick' || e.of == null) {
    await showAppSheet<String>(
      context,
      (_) => _QuickForm(day: day, meal: e.meal, entry: e),
      title: e.title,
    );
    return;
  }
  // what it is may be gone since: then only its amount can change
  LogOptions? o;
  try {
    o = await core.logOptions(kind: e.kind, id: e.of!);
  } catch (_) {}
  if (!context.mounted) return;
  await showAppSheet<String>(
    context,
    (_) => _AmountForm(
      day: day,
      meal: e.meal,
      kind: e.kind,
      id: e.of!,
      options:
          o ??
          LogOptions(
            title: e.title,
            amount: e.amount ?? 1,
            unit: e.unit,
            units: const [],
            hasValues: true,
            hasLines: false,
            family: const [],
          ),
      picks: e.picks,
      entry: e,
      gone: o == null,
    ),
    title: e.title,
  );
}

/// What the sheet shows: the search, the places to eat at, or what was chosen.
sealed class _Step {}

class _Search extends _Step {}

class _Out extends _Step {
  _Out([this.place]);
  final PlaceView? place;
}

class _Amount extends _Step {
  _Amount(this.kind, this.id, this.options, {this.amount, this.unit});
  final String kind, id;
  final LogOptions options;
  final double? amount;
  final String? unit;
}

class _Quick extends _Step {
  _Quick({this.like, this.title = ''});
  final LogHit? like;
  final String title;
}

class _AddSheet extends StatefulWidget {
  const _AddSheet({
    required this.day,
    required this.meal,
    required this.title,
    required this.first,
  });
  final Loggable? first;
  final String day, meal;
  final ValueNotifier<String> title;

  @override
  State<_AddSheet> createState() => _AddSheetState();
}

class _AddSheetState extends State<_AddSheet> {
  final _q = TextEditingController();
  final List<_Step> _steps = [_Search()];

  /// Food, training, or the weight and measurements.
  late Loggable _what = widget.first ?? Loggable.food;

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  String _titleOf(_Step s) {
    final l = context.l10n;
    return switch (s) {
      _Search() =>
        widget.first != null
            ? l.logIt
            : l.addTo(mealName(l, widget.meal).toLowerCase()),
      _Out(:final place) => place?.name ?? l.eatingOut,
      _Amount(:final options) => options.title,
      _Quick() => l.quickAdd,
    };
  }

  void _to(_Step s) {
    // what was typed is for the step it was typed in
    if (s is _Out) _q.clear();
    setState(() => _steps.add(s));
    widget.title.value = _titleOf(s);
  }

  void _back() {
    if (_steps.last is _Out) _q.clear();
    setState(_steps.removeLast);
    widget.title.value = _titleOf(_steps.last);
  }

  Future<void> _choose(
    String kind,
    String id, {
    double? amount,
    String? unit,
  }) async {
    try {
      final o = await core.logOptions(kind: kind, id: id);
      if (mounted) _to(_Amount(kind, id, o, amount: amount, unit: unit));
    } catch (e) {
      if (mounted) say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
  }

  /// A product scanned or found in the shops goes straight to its amount. Asked from
  /// the sheet and not from the button, which may be gone when the camera closes.
  Future<void> _product(Future<String?> found) async {
    final id = await found;
    if (id != null && mounted) await _choose('grocery', id);
  }

  void _scan() => _product(scanProduct(context));
  void _shops(String q) => _product(searchProducts(context, q));

  Future<void> _newDish([String? place]) async {
    final id = await openDishEditor(context, place: place);
    if (id != null && mounted) await _choose('dish', id);
  }

  void _pick(LogHit h) => h.kind == 'quick' || h.id == null
      ? _to(_Quick(like: h))
      : _choose(h.kind, h.id!, amount: h.amount, unit: h.unit);

  @override
  Widget build(BuildContext context) {
    final step = _steps.last;
    return PopScope(
      canPop: _steps.length == 1,
      onPopInvokedWithResult: (done, _) {
        if (!done) _back();
      },
      child: switch (step) {
        _Search() when widget.first == null => _search(context),
        _Search() => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Align(
              alignment: Alignment.centerLeft,
              child: Segmented<Loggable>(
                value: _what,
                options: [
                  (Loggable.food, context.l10n.navFood),
                  (Loggable.training, context.l10n.navTraining),
                  (Loggable.body, context.l10n.bodyTab),
                ],
                onChanged: (v) => setState(() => _what = v),
              ),
            ),
            const SizedBox(height: 14),
            Expanded(
              child: switch (_what) {
                Loggable.food => _search(context),
                Loggable.training => SingleChildScrollView(
                  child: SessionFields(day: widget.day),
                ),
                Loggable.body => SingleChildScrollView(
                  child: BodyFields(widget.day),
                ),
              },
            ),
          ],
        ),
        _Out(place: null) => _places(context),
        _Out(:final place!) => _dishes(context, place),
        _Amount() => SingleChildScrollView(
          child: _AmountForm(
            day: widget.day,
            meal: widget.meal,
            kind: step.kind,
            id: step.id,
            options: step.options,
            amount: step.amount,
            unit: step.unit,
            title: widget.title,
            onBack: _back,
          ),
        ),
        _Quick() => SingleChildScrollView(
          child: _QuickForm(
            day: widget.day,
            meal: widget.meal,
            like: step.like,
            title: step.title,
            onBack: _back,
          ),
        ),
      },
    );
  }

  /// A search field, and what it finds under it.
  Widget _list(
    String hint,
    List<Widget> children, {
    bool autofocus = false,
    bool scan = false,
  }) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      SearchField(
        controller: _q,
        hint: hint,
        autofocus: autofocus,
        onChanged: (_) => setState(() {}),
        trailing: scan
            ? IconButton(
                icon: const Icon(Ic.barcode),
                color: context.frisk.muted,
                tooltip: context.l10n.scan,
                onPressed: _scan,
              )
            : null,
      ),
      const SizedBox(height: 12),
      Expanded(
        child: ListView(
          keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
          children: children,
        ),
      ),
    ],
  );

  Widget _hit(LogHit h) {
    final l = context.l10n;
    return Hit(
      title: h.title,
      detail: h.detail,
      value: h.kcal == null
          ? ''
          : switch (h.per) {
              'portion' => l.perPortion(n0(h.kcal!)),
              '100g' => l.per100(n0(h.kcal!)),
              _ => l.kcalValue(n0(h.kcal!)),
            },
      onTap: () => _pick(h),
    );
  }

  Widget _search(BuildContext context) {
    final l = context.l10n;
    final q = _q.text.trim();
    Widget button(IconData icon, String text, VoidCallback onTap) =>
        OutlinedButton.icon(
          style: OutlinedButton.styleFrom(
            padding: const EdgeInsets.symmetric(horizontal: 10),
          ),
          onPressed: onTap,
          icon: Icon(icon),
          label: FittedBox(fit: BoxFit.scaleDown, child: Text(text)),
        );
    return Loader<List<LogHit>>(
      watch: q,
      load: () => core.searchLog(q: q),
      builder: (context, hits) => _list(
        l.logSearch,
        // a phone keeps its keyboard down: the latest are what is wanted most
        autofocus: !context.narrow,
        scan: true,
        q.isEmpty
            ? [
                Row(
                  spacing: 8,
                  children: [
                    Expanded(
                      child: button(Ic.edit, l.quickAdd, () => _to(_Quick())),
                    ),
                    Expanded(
                      child: button(Ic.pin, l.eatOut, () => _to(_Out())),
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                LogSuggestions(
                  day: widget.day,
                  onRecipe: (id) => _choose('recipe', id),
                  onFood: (id) => _choose('grocery', id),
                ),
                const SizedBox(height: 6),
                Text(
                  hits.isEmpty ? l.nothingLogged : l.latest,
                  style: context.small,
                ),
                for (final h in hits) _hit(h),
              ]
            : [
                for (final (kind, name) in [
                  ('recipe', l.sectionRecipes),
                  ('grocery', l.sectionIngredients),
                  ('dish', l.eatOut),
                ])
                  if (hits.any((h) => h.kind == kind)) ...[
                    Text(name, style: context.small),
                    for (final h in hits.where((h) => h.kind == kind)) _hit(h),
                    const SizedBox(height: 14),
                  ],
                Hit(
                  icon: Ic.cart,
                  accent: true,
                  title: l.prodSearchFor(q),
                  onTap: () => _shops(q),
                ),
                Hit(
                  icon: Ic.edit,
                  accent: true,
                  title: l.quickNamed(q),
                  onTap: () => _to(_Quick(title: q)),
                ),
              ],
      ),
    );
  }

  Widget _place(PlaceRow p) => Hit(
    icon: Ic.pin,
    title: p.name,
    value: '${p.dishes}',
    onTap: () async {
      try {
        final v = await core.place(id: p.id, q: '');
        if (mounted) _to(_Out(v));
      } catch (e) {
        if (mounted) {
          say(ScaffoldMessenger.of(context), problem(context.l10n, e));
        }
      }
    },
  );

  Widget _dish(DishRow d, {bool place = false}) => Hit(
    title: d.name,
    detail: place ? d.place : '',
    value: d.kcal == null ? '' : context.l10n.kcalValue(n0(d.kcal!)),
    onTap: () => _choose('dish', d.id),
  );

  /// Eating out: the places, those visited lately first.
  Widget _places(BuildContext context) {
    final l = context.l10n;
    final q = _q.text.trim();
    return Loader<OutView>(
      watch: q,
      load: () => core.out(q: q),
      builder: (context, v) => _withBack(
        _list(l.outSearch, [
          for (final d in v.dishes) _dish(d, place: true),
          if (q.isEmpty)
            Hit(icon: Ic.plus, accent: true, title: l.newDish, onTap: _newDish),
          if (v.lately.isNotEmpty) ...[
            const SizedBox(height: 12),
            Text(l.latest, style: context.small),
            for (final p in v.lately) _place(p),
            const SizedBox(height: 12),
            Text(l.allPlaces, style: context.small),
          ],
          for (final p in v.places) _place(p),
          if (q.isNotEmpty)
            Hit(icon: Ic.plus, accent: true, title: l.newDish, onTap: _newDish),
          if (q.isEmpty && v.places.isEmpty)
            Padding(
              padding: const EdgeInsets.only(top: 14),
              child: Text(l.noPlacesHelp, style: context.small),
            ),
        ]),
      ),
    );
  }

  Widget _dishes(BuildContext context, PlaceView p) {
    final l = context.l10n;
    return Loader<PlaceView>(
      watch: p.id,
      load: () => core.place(id: p.id, q: ''),
      builder: (context, p) => _withBack(
        ListView(
          children: [
            for (final d in p.dishes) _dish(d),
            Hit(
              icon: Ic.plus,
              accent: true,
              title: l.newDishAt(p.name),
              onTap: () => _newDish(p.id),
            ),
          ],
        ),
      ),
    );
  }

  Widget _withBack(Widget child) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Expanded(child: child),
      const SizedBox(height: 10),
      OutlinedButton(onPressed: _back, child: Text('← ${context.l10n.back}')),
    ],
  );
}

class _MealPicker extends StatelessWidget {
  const _MealPicker({required this.meal, required this.onChanged});
  final String meal;
  final ValueChanged<String> onChanged;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      const SizedBox(height: 16),
      Text(context.l10n.meal, style: context.small),
      const SizedBox(height: 8),
      Chips(
        children: [
          for (final m in _meals)
            Pick(
              mealName(context.l10n, m),
              on: m == meal,
              onTap: () => onChanged(m),
            ),
        ],
      ),
    ],
  );
}

void _remove(BuildContext context, String id) =>
    takeAway(context, 'entry', id, context.l10n.entryRemoved, leave: true);

class _AmountForm extends StatefulWidget {
  const _AmountForm({
    required this.day,
    required this.meal,
    required this.kind,
    required this.id,
    required this.options,
    this.amount,
    this.unit,
    this.picks,
    this.entry,
    this.gone = false,
    this.title,
    this.onBack,
  });

  final String day, meal, kind, id;
  final LogOptions options;

  /// As it was logged last; none: what it starts with.
  final double? amount;
  final String? unit;
  final String? picks;

  /// Set when changing something already logged.
  final EntryView? entry;

  /// What was logged is no longer there.
  final bool gone;

  /// The sheet's, when another kind can be chosen.
  final ValueNotifier<String>? title;
  final VoidCallback? onBack;

  @override
  State<_AmountForm> createState() => _AmountFormState();
}

class _AmountFormState extends State<_AmountForm> {
  late String _id = widget.id;
  late LogOptions _o = widget.options;
  late final _amount = TextEditingController(
    text: numText(widget.entry?.amount ?? widget.amount ?? _o.amount),
  );
  late String? _unit = widget.entry != null
      ? widget.entry!.unit
      : widget.amount != null
      ? widget.unit
      : _o.unit;
  late String _meal = widget.meal;
  late String? _picks = widget.picks;
  EntryPreview? _preview;
  int _turn = 0;

  @override
  void initState() {
    super.initState();
    _count();
  }

  @override
  void dispose() {
    _amount.dispose();
    super.dispose();
  }

  double? get _n {
    final n = core.readNumber(text: _amount.text);
    return n != null && n > 0 ? n : null;
  }

  /// Portions by the half, grams by 25.
  double get _by => switch (_unit) {
    'g' => 25,
    'dl' => 0.5,
    null => 0.5,
    _ => 1,
  };

  void _step(int dir) {
    final by = _by;
    final next = (((_n ?? 0) + dir * by) / by).roundToDouble() * by;
    _amount.text = numText(next < by ? by : next);
    _count();
  }

  NewEntry _entry(double amount) => NewEntry(
    kind: widget.kind,
    id: _id,
    amount: amount,
    unit: _unit,
    title: '',
    picks: _picks,
  );

  /// What it gives now. Something already logged keeps its own (frozen) values:
  /// for the same unit they are scaled when saved, so the preview scales them too.
  Future<void> _count() async {
    final n = _n;
    final turn = ++_turn;
    final e = widget.entry;
    EntryPreview? p;
    if (n != null && _o.hasValues) {
      if (e != null &&
          e.unit == _unit &&
          e.picks == _picks &&
          (e.amount ?? 0) > 0) {
        final f = n / e.amount!;
        p = EntryPreview(
          kcal: e.kcal == null ? null : e.kcal! * f,
          protein: (e.protein ?? 0) * f,
          carbs: (e.carbs ?? 0) * f,
          fat: (e.fat ?? 0) * f,
          complete: e.complete,
        );
      } else {
        try {
          p = await core.previewEntry(entry: _entry(n));
        } catch (_) {}
      }
    }
    if (mounted && turn == _turn) setState(() => _preview = p);
  }

  /// Another kind of the same (Lättmjölk for Mjölk): the amount stays.
  Future<void> _kind(LinkView k) async {
    try {
      final o = await core.logOptions(kind: 'grocery', id: k.id);
      if (!mounted) return;
      setState(() {
        _id = k.id;
        _o = o;
        if (!o.units.contains(_unit)) {
          _unit = o.unit;
          _amount.text = numText(o.amount);
        }
      });
      widget.title?.value = o.title;
      await _count();
    } catch (e) {
      if (mounted) say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
  }

  /// The ingredients, one step in: they are many, and "Logga" stays where it is.
  Future<void> _lines() => showAppSheet<void>(
    context,
    (_) => StatefulBuilder(
      builder: (context, again) => EntryLinesList(
        made: (kind: widget.kind, id: _id),
        eaten: _n ?? _o.amount,
        picks: _picks,
        onPicks: (p) {
          again(() {});
          setState(() => _picks = p);
          _count();
        },
      ),
    ),
    title: context.l10n.changeIngredients,
    width: 560,
  );

  Future<void> _save() async {
    final n = _n;
    if (n == null) return;
    final e = widget.entry;
    final ok = await change(
      context,
      () => e == null
          ? core.addEntry(day: widget.day, meal: _meal, entry: _entry(n))
          : core.updateEntry(id: e.id, meal: _meal, entry: _entry(n)),
    );
    if (ok && mounted) Navigator.pop(context, _meal);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final p = _preview;
    final e = widget.entry;
    final units = {..._o.units, ?_unit};
    final back = widget.onBack;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (e == null && _o.family.length > 1) ...[
          Text(l.chooseKind, style: context.small),
          const SizedBox(height: 8),
          Chips(
            children: [
              for (final k in _o.family)
                Pick(k.title, on: k.id == _id, onTap: () => _kind(k)),
            ],
          ),
          const SizedBox(height: 16),
        ],
        if (!_o.hasValues)
          Notice(
            l.errNoValues,
            action: TextButton(
              onPressed: () {
                Navigator.of(context).popUntil((r) => r is! PopupRoute);
                openGrocery(Frame.instance.navigator.currentContext!, _id);
              },
              child: Text(l.fixValues),
            ),
          )
        else ...[
          AmountRow(
            controller: _amount,
            label: _unit == null ? l.portionsLabel : l.amount,
            onChanged: _count,
            onStep: _step,
            unit: _unit,
            units: [
              if (_unit != null)
                for (final u in units) (u, core.unitName(unit: u)),
            ],
            onUnit: (u) {
              setState(() => _unit = u);
              _count();
            },
          ),
          if (widget.picks != null && e == null)
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Text(l.withPicks, style: context.small),
            ),
          const SizedBox(height: 16),
          const Divider(height: 1),
          const SizedBox(height: 16),
          Semantics(
            liveRegion: true,
            child: Text(
              p == null
                  ? ' '
                  : '${p.kcal == null ? '–' : l.kcalValue(n0(p.kcal!))}${p.complete ? '' : ' *'}',
              style: context.text.titleSmall!.copyWith(fontSize: 19),
            ),
          ),
          Text(
            p == null
                ? ' '
                : '${l.protein} ${n0(p.protein)} g · ${l.fat} ${n0(p.fat)} g · ${l.carbs} ${n0(p.carbs)} g',
            style: context.small,
          ),
          if (_o.hasLines)
            Hit(
              accent: true,
              goes: true,
              title: l.changeIngredients,
              value:
                  _picks != null && _picks != widget.picks ||
                      (e?.changed ?? false) && _picks != null
                  ? l.lineChanged
                  : '',
              onTap: _lines,
            ),
          if (e != null && e.kind != 'quick' && !widget.gone)
            Align(
              alignment: Alignment.centerLeft,
              child: TextButton(
                style: TextButton.styleFrom(padding: EdgeInsets.zero),
                onPressed: () {
                  Navigator.pop(context);
                  final at = Frame.instance.navigator.currentContext!;
                  switch (e.kind) {
                    case 'recipe':
                      openRecipe(at, _id);
                    case 'dish':
                      openDish(at, _id);
                    default:
                      openGrocery(at, _id);
                  }
                },
                child: Text('${l.openNamed(e.title)} →'),
              ),
            ),
          _MealPicker(meal: _meal, onChanged: (m) => setState(() => _meal = m)),
        ],
        SheetActions(
          main: FilledButton(
            onPressed: _n == null || !_o.hasValues ? null : _save,
            child: Text(e == null ? l.log : l.save),
          ),
          other: back == null
              ? null
              : OutlinedButton(onPressed: back, child: Text('← ${l.back}')),
          onRemove: e == null ? null : () => _remove(context, e.id),
        ),
      ],
    );
  }
}

class _QuickForm extends StatefulWidget {
  const _QuickForm({
    required this.day,
    required this.meal,
    this.entry,
    this.like,
    this.title = '',
    this.onBack,
  });

  final String day, meal, title;
  final EntryView? entry;

  /// Something logged before, to log again.
  final LogHit? like;
  final VoidCallback? onBack;

  @override
  State<_QuickForm> createState() => _QuickFormState();
}

class _QuickFormState extends State<_QuickForm> {
  late final _title = TextEditingController(
    text: widget.entry?.title ?? widget.like?.title ?? widget.title,
  );
  late final _kcal = _field(widget.entry?.kcal ?? widget.like?.kcal);
  late final _protein = _field(widget.entry?.protein ?? widget.like?.protein);
  late final _carbs = _field(widget.entry?.carbs ?? widget.like?.carbs);
  late final _fat = _field(widget.entry?.fat ?? widget.like?.fat);
  late String _meal = widget.meal;
  String? _tag;

  static TextEditingController _field(double? v) =>
      TextEditingController(text: numText(v));

  @override
  void dispose() {
    for (final c in [_title, _kcal, _protein, _carbs, _fat]) {
      c.dispose();
    }
    super.dispose();
  }

  double? _read(TextEditingController c) => core.readNumber(text: c.text);

  Future<void> _save() async {
    final e = NewEntry(
      kind: 'quick',
      amount: 0,
      title: _title.text,
      kcal: _read(_kcal),
      protein: _read(_protein),
      carbs: _read(_carbs),
      fat: _read(_fat),
      tag: _tag,
    );
    final old = widget.entry;
    final ok = await change(
      context,
      () => old == null
          ? core.addEntry(day: widget.day, meal: _meal, entry: e)
          : core.updateEntry(id: old.id, meal: _meal, entry: e),
    );
    if (ok && mounted) Navigator.pop(context, _meal);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final back = widget.onBack;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (widget.entry == null) ...[
          Text(l.quickHelp, style: context.small),
          const SizedBox(height: 14),
        ],
        TextBox(
          controller: _title,
          label: l.whatWasIt,
          autofocus: _title.text.isEmpty,
        ),
        const SizedBox(height: 14),
        FieldGrid(
          children: [
            NumberField(controller: _kcal, label: l.kcal),
            NumberField(
              controller: _protein,
              label: '${l.protein} (g)',
              dot: context.frisk.protein,
            ),
            NumberField(
              controller: _fat,
              label: '${l.fat} (g)',
              dot: context.frisk.fat,
            ),
            NumberField(
              controller: _carbs,
              label: '${l.carbs} (g)',
              dot: context.frisk.carbs,
            ),
          ],
        ),
        if (widget.entry == null) ...[
          const SizedBox(height: 16),
          Chips(
            children: [
              for (final (key, name) in [
                ('home', l.tagHome),
                ('out', l.tagOut),
                ('sweet', l.tagSweet),
              ])
                Pick(
                  name,
                  on: _tag == key,
                  onTap: () => setState(() => _tag = _tag == key ? null : key),
                ),
            ],
          ),
        ],
        _MealPicker(meal: _meal, onChanged: (m) => setState(() => _meal = m)),
        ListenableBuilder(
          listenable: Listenable.merge([_title, _kcal]),
          builder: (context, _) => SheetActions(
            main: FilledButton(
              onPressed: _title.text.trim().isEmpty || _read(_kcal) == null
                  ? null
                  : _save,
              child: Text(widget.entry == null ? l.log : l.save),
            ),
            other: back == null
                ? null
                : OutlinedButton(onPressed: back, child: Text('← ${l.back}')),
            onRemove: widget.entry == null
                ? null
                : () => _remove(context, widget.entry!.id),
          ),
        ),
      ],
    );
  }
}
