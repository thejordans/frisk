import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';

import '../files/incoming.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'copies.dart';

/// Everything in one file: saving a copy, and merging one in (or adding a recipe
/// someone sent).
class DataSection extends StatefulWidget {
  const DataSection({super.key});

  @override
  State<DataSection> createState() => _DataSectionState();
}

class _DataSectionState extends State<DataSection> {
  bool _busy = false;

  static const _type = XTypeGroup(
    label: 'Frisk',
    extensions: ['frisk'],
    // phones don't know the file type: any file may be picked, and the core says no
    mimeTypes: ['*/*'],
    uniformTypeIdentifiers: ['public.data'],
  );

  Future<void> _run(Future<String?> Function(L10n l) work) async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    setState(() => _busy = true);
    String? said;
    try {
      said = await work(l);
    } catch (e) {
      said = problem(l, e);
    }
    if (mounted) setState(() => _busy = false);
    if (said != null) say(messenger, said);
  }

  Future<String?> _import(L10n l) async {
    final f = await openFile(
      acceptedTypeGroups: Platform.isAndroid || Platform.isIOS
          ? const [_type]
          : const [
              XTypeGroup(label: 'Frisk', extensions: ['frisk']),
            ],
    );
    if (f == null) return null;
    final recipe = await core.lookAt(path: f.path);
    if (recipe == null) return mergeFile(l, f.path);
    if (mounted) await showShared(context, f.path, recipe);
    return null;
  }

  Future<String?> _export(L10n l) async =>
      await saveCopy(context) ? l.exported : null;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Heading(l.data),
        Text(l.dataHelp, style: context.small),
        Loader<DataCounts>(
          load: core.counts,
          builder: (context, c) => Padding(
            padding: const EdgeInsets.symmetric(vertical: 8),
            child: Text(
              l.dataCounts(n0(c.recipes), n0(c.groceries), n0(c.logEntries)),
            ),
          ),
        ),
        Wrap(
          spacing: 10,
          runSpacing: 10,
          children: [
            OutlinedButton.icon(
              onPressed: _busy ? null : () => _run(_import),
              icon: const Icon(Icons.file_open_outlined),
              label: Text(l.importFile),
            ),
            OutlinedButton.icon(
              onPressed: _busy ? null : () => _run(_export),
              icon: const Icon(Icons.save_alt),
              label: Text(l.exportFile),
            ),
          ],
        ),
        Padding(
          padding: const EdgeInsets.only(top: 8),
          child: _busy
              ? const LinearProgressIndicator()
              : Text(l.importHelp, style: context.small),
        ),
      ],
    );
  }
}
