import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// "Infoga": ticks what to put in the method, all at once or one by one. Gives the text,
/// in the recipe's order.
Future<InsertText?> openInsert(
  BuildContext context, {
  required List<DraftLine> lines,
  required List<DraftTool> tools,
}) => showAppSheet<InsertText>(
  context,
  (_) => _Insert(lines, tools),
  title: context.l10n.insertTitle,
);

class _Insert extends StatefulWidget {
  const _Insert(this.lines, this.tools);
  final List<DraftLine> lines;
  final List<DraftTool> tools;

  @override
  State<_Insert> createState() => _InsertState();
}

class _InsertState extends State<_Insert> {
  /// The lines, then the tools.
  final _on = <int>{};
  final _heads = <String>{};

  late final _names = <String>{for (final x in widget.lines) ?x.section}
      .toList();

  List<int> _under(String? heading) => [
    for (final (i, x) in widget.lines.indexed)
      if (x.section == heading) i,
  ];

  void _set(Iterable<int> at, bool on, {String? head}) => setState(() {
    on ? _on.addAll(at) : _on.removeAll(at);
    if (head != null) on ? _heads.add(head) : _heads.remove(head);
  });

  Widget _row(int i) {
    final n = widget.lines.length;
    final x = i < n ? widget.lines[i] : null;
    final amount = x?.shownAmount ?? '';
    return CheckRow(
      [
        if (amount.isNotEmpty) amount,
        x?.shownName ?? widget.tools[i - n].name,
        if (x?.alternative ?? false) '(${context.l10n.orAlt})',
      ].join(' '),
      on: _on.contains(i),
      onChanged: (on) => _set([i], on),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final n = widget.lines.length;
    final all = [for (var i = 0; i < n + widget.tools.length; i++) i];
    final count = _on.length + _heads.length;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        CheckRow(
          l.insertAll,
          on: _on.length == all.length && _heads.length == _names.length,
          onChanged: (on) => setState(() {
            _on.clear();
            _heads.clear();
            if (on) {
              _on.addAll(all);
              _heads.addAll(_names);
            }
          }),
        ),
        const Divider(),
        for (final i in _under(null)) _row(i),
        for (final h in _names)
          Fold(
            title: h,
            trailing: '${_under(h).length}',
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                CheckRow(
                  l.insertGroup(h),
                  on: _heads.contains(h) && _under(h).every(_on.contains),
                  onChanged: (on) => _set(_under(h), on, head: h),
                ),
                CheckRow(
                  '## $h',
                  on: _heads.contains(h),
                  onChanged: (on) => _set(const [], on, head: h),
                ),
                for (final i in _under(h)) _row(i),
              ],
            ),
          ),
        if (widget.tools.isNotEmpty)
          Fold(
            title: l.tools,
            trailing: '${widget.tools.length}',
            child: Column(children: [for (final i in all.skip(n)) _row(i)]),
          ),
        SheetActions(
          main: FilledButton(
            onPressed: count == 0
                ? null
                : () => Navigator.pop(
                    context,
                    core.insertText(
                      lines: widget.lines,
                      tools: widget.tools,
                      picked: Int32List.fromList(_on.toList()..sort()),
                      heads: _heads.toList(),
                    ),
                  ),
            child: Text(l.insertGo(count)),
          ),
        ),
      ],
    );
  }
}
