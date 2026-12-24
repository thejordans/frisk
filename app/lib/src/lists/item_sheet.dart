import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/hints.dart';
import '../ui/widgets.dart';

/// Something on a shopping list: what it is, how much, and taking it away.
Future<void> openItem(BuildContext context, String id) async {
  final ListItemDraft d;
  try {
    d = await core.listItem(id: id);
  } catch (e) {
    if (context.mounted) {
      say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
    return;
  }
  if (!context.mounted) return;
  final title = ValueNotifier(d.name);
  await showAppSheet<void>(context, (_) => _ItemForm(d, title), live: title);
}

/// What something is, chosen: its name and where it belongs, with a way to change it.
class Picked extends StatelessWidget {
  const Picked({
    super.key,
    required this.title,
    required this.detail,
    required this.onChange,
    this.icon = Ic.leaf,
    this.onOpen,
  });
  final String title, detail;
  final IconData icon;
  final VoidCallback? onChange;
  final VoidCallback? onOpen;

  @override
  Widget build(BuildContext context) => Material(
    color: context.colors.primaryContainer,
    borderRadius: radius,
    child: InkWell(
      borderRadius: radius,
      onTap: onOpen,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 12, 12, 12),
        child: Row(
          spacing: 12,
          children: [
            Icon(icon, color: context.colors.primary),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    title,
                    style: context.text.titleSmall!.copyWith(fontSize: 16),
                  ),
                  if (detail.isNotEmpty) Text(detail, style: context.small),
                ],
              ),
            ),
            if (onChange != null)
              FilledButton(
                style: FilledButton.styleFrom(
                  backgroundColor: context.frisk.surface,
                  foregroundColor: context.colors.onSurface,
                  minimumSize: const Size(0, 38),
                ),
                onPressed: onChange,
                child: Text(context.l10n.swapShort),
              ),
          ],
        ),
      ),
    ),
  );
}

class _ItemForm extends StatefulWidget {
  const _ItemForm(this.d, this.title);
  final ListItemDraft d;
  final ValueNotifier<String> title;

  @override
  State<_ItemForm> createState() => _ItemFormState();
}

class _ItemFormState extends State<_ItemForm> {
  late ListItemDraft _d = widget.d;
  late final _name = TextEditingController(text: _d.name);
  late final _amount = TextEditingController(text: _d.amount);
  final _focus = FocusNode();
  List<LineHint> _hints = const [];

  @override
  void dispose() {
    _name.dispose();
    _amount.dispose();
    _focus.dispose();
    super.dispose();
  }

  ListItemDraft get _now => ListItemDraft(
    id: _d.id,
    name: _d.groceryId == null ? _name.text : _d.name,
    groceryId: _d.groceryId,
    path: _d.path,
    amount: _amount.text,
    unit: _d.unit,
    section: _d.section,
    family: _d.family,
  );

  Future<void> _as(String? grocery) async {
    try {
      final d = await core.listItemAs(item: _now, grocery: grocery);
      if (!mounted) return;
      setState(() {
        _d = d;
        _hints = const [];
        _name.text = d.name;
      });
      widget.title.value = d.name;
      if (grocery == null) {
        // the old name selected: typing replaces it
        _focus.requestFocus();
        _name.selection = TextSelection(
          baseOffset: 0,
          extentOffset: _name.text.length,
        );
      }
    } catch (e) {
      if (mounted) say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
  }

  Future<void> _typed(String q) async {
    final hints = await core.itemHints(typed: q);
    if (mounted && _name.text == q) setState(() => _hints = hints);
  }

  Future<void> _save() async {
    final ok = await change(context, () => core.saveListItem(item: _now));
    if (ok && mounted) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final units = core.unitChoices();
    final own = _d.groceryId == null;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (own) ...[
          HintBox(
            hints: [
              for (final h in _hints)
                Hint(h.name, () => _as(h.id), detail: h.detail),
            ],
            child: TextBox(
              controller: _name,
              focusNode: _focus,
              label: l.nameField,
              onChanged: _typed,
            ),
          ),
          const SizedBox(height: 16),
          Text(l.shopSection, style: context.small),
          const SizedBox(height: 8),
          Chips(
            children: [
              for (final s in core.shopSections())
                Pick(
                  s.title,
                  on: _d.section == s.id,
                  onTap: () => setState(
                    () => _d = ListItemDraft(
                      id: _d.id,
                      name: _d.name,
                      path: _d.path,
                      amount: _d.amount,
                      unit: _d.unit,
                      section: s.id,
                      family: _d.family,
                    ),
                  ),
                ),
            ],
          ),
        ] else
          Picked(title: _d.name, detail: _d.path, onChange: () => _as(null)),
        if (_d.family.length > 1) ...[
          const SizedBox(height: 16),
          Text(l.chooseKind, style: context.small),
          const SizedBox(height: 8),
          Chips(
            children: [
              for (final k in _d.family)
                Pick(k.title, on: k.id == _d.groceryId, onTap: () => _as(k.id)),
            ],
          ),
        ],
        const SizedBox(height: 20),
        AmountRow(
          controller: _amount,
          clearable: true,
          onChanged: () => setState(() {}),
          onStep: (dir) => setState(
            () => _amount.text = core.stepAmount(
              text: _amount.text,
              unit: _d.unit,
              dir: dir,
            ),
          ),
          unit: _d.unit,
          units: [(null, l.noUnit), for (final u in units) (u.id, u.title)],
          onUnit: (u) => setState(() {
            _amount.text = core.changeUnit(
              text: _amount.text,
              from: _d.unit,
              to: u,
            );
            _d = ListItemDraft(
              id: _d.id,
              name: _d.name,
              groceryId: _d.groceryId,
              path: _d.path,
              amount: _d.amount,
              unit: u,
              section: _d.section,
              family: _d.family,
            );
          }),
        ),
        SheetActions(
          main: FilledButton(onPressed: _save, child: Text(l.save)),
          onRemove: () async {
            final navigator = Navigator.of(context);
            await removeItem(context, _d.id, widget.title.value);
            navigator.pop();
          },
        ),
      ],
    );
  }
}

/// Takes something off its list, with a way back.
Future<void> removeItem(BuildContext context, String id, String name) async {
  final l = context.l10n;
  final messenger = ScaffoldMessenger.of(context);
  if (!await change(context, () => core.removeListItem(id: id))) return;
  say(
    messenger,
    l.removedDish(name),
    action: SnackBarAction(
      label: l.undo,
      onPressed: () async {
        await core.restoreListItem(id: id);
        Changes.instance.bump();
      },
    ),
  );
}
