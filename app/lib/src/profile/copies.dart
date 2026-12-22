import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';
import 'package:share_plus/share_plus.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// Where the copies go: a folder picked on a computer, else one of our own. Tests set
/// `testFolder`.
String? testFolder;

/// Picking a folder outside the app's own only holds until it is closed on Apple's
/// systems, and Android wants its own way: there the app's folder is used.
bool get canPickFolder => Platform.isLinux || Platform.isWindows;

Future<({String dir, bool chosen})> copyFolder() async {
  final own = testFolder ?? Platform.environment['FRISK_DIR'];
  if (own != null) return (dir: '$own/Kopior', chosen: false);
  final picked = canPickFolder ? await core.copyFolder() : null;
  if (picked != null) return (dir: picked, chosen: true);
  final docs = (await getApplicationDocumentsDirectory()).path;
  // on a computer that is the person's own Documents
  return (dir: canPickFolder ? '$docs/Frisk' : '$docs/Kopior', chosen: false);
}

/// Why today's copy couldn't be made, if it couldn't.
final copyProblem = ValueNotifier<Object?>(null);

/// Makes today's copy if one is due. Run when the app opens and when it comes back.
Future<void> makeCopy() async {
  try {
    final made = await core.autoCopy(
      dir: (await copyFolder()).dir,
      today: today(),
    );
    copyProblem.value = null;
    if (made) Changes.instance.bump();
  } catch (e) {
    debugPrint('no copy made: $e');
    copyProblem.value = e;
  }
}

Future<CopiesView> _copies() async {
  final f = await copyFolder();
  return core.copies(dir: f.dir, today: today(), chosen: f.chosen);
}

/// Everything in one file, photos too, to keep somewhere else: shared from a phone,
/// saved on a computer. False when it was called off.
Future<bool> saveCopy(BuildContext context) async {
  final name = 'Frisk ${today()}.frisk';
  // iPads point the share sheet at the button
  final box = context.findRenderObject() as RenderBox?;
  final from = box == null ? null : box.localToGlobal(Offset.zero) & box.size;
  if (Platform.isIOS || Platform.isAndroid) {
    final path = '${(await getTemporaryDirectory()).path}/$name';
    await core.writeBackup(path: path);
    final r = await SharePlus.instance.share(
      ShareParams(files: [XFile(path)], sharePositionOrigin: from),
    );
    if (r.status != ShareResultStatus.success) return false;
  } else {
    final to = await getSaveLocation(suggestedName: name);
    if (to == null) return false;
    await core.writeBackup(path: to.path);
  }
  await core.exported(today: today());
  Changes.instance.bump();
  return true;
}

/// On the log's first page when everything has been only here for too long.
class CopyReminder extends StatefulWidget {
  const CopyReminder({super.key});

  @override
  State<CopyReminder> createState() => _CopyReminderState();
}

class _CopyReminderState extends State<CopyReminder> {
  bool _busy = false;

  Future<void> _save() async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    setState(() => _busy = true);
    try {
      if (await saveCopy(context)) say(messenger, l.exported);
    } catch (e) {
      say(messenger, problem(l, e));
    }
    if (mounted) setState(() => _busy = false);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<bool>(
      // the log is never in the way of its own reminder
      load: () => _copies().then((c) => c.remind, onError: (_) => false),
      loading: const SizedBox.shrink(),
      builder: (context, due) => !due
          ? const SizedBox.shrink()
          : Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: Panel(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(l.remindTitle, style: context.text.titleMedium),
                    const SizedBox(height: 4),
                    Text(l.remindHelp, style: context.small),
                    const SizedBox(height: 10),
                    Wrap(
                      spacing: 8,
                      runSpacing: 4,
                      children: [
                        FilledButton(
                          onPressed: _busy ? null : _save,
                          child: Text(l.exportFile),
                        ),
                        TextButton(
                          onPressed: () => change(
                            context,
                            () => core.remindLater(today: today()),
                          ),
                          child: Text(l.notNow),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ),
    );
  }
}

/// The copies in Profil: when, where, and going back to one.
class CopiesSection extends StatelessWidget {
  const CopiesSection({super.key});

  Future<void> _pickFolder(BuildContext context) async {
    final dir = await getDirectoryPath();
    if (dir == null || !context.mounted) return;
    await change(context, () => core.setCopyFolder(dir: dir));
    await makeCopy();
  }

  String _name(L10n l, CopyView c) =>
      c.day == null ? l.copyBefore : dayName(l, c.day!);

  Future<void> _goBack(BuildContext context, CopiesView all) async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    final c = await showAppSheet<CopyView>(
      context,
      (context) => SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(l.goBack, style: context.text.titleLarge),
            const SizedBox(height: 4),
            Text(l.goBackHelp, style: context.small),
            for (final c in all.copies)
              ListTile(
                contentPadding: EdgeInsets.zero,
                leading: const Icon(Icons.history),
                title: Text(_name(l, c)),
                onTap: () => Navigator.pop(context, c),
              ),
          ],
        ),
      ),
    );
    if (c == null || !context.mounted) return;
    final yes = await confirm(
      context,
      c.day == null
          ? l.goForwardSure
          : l.goBackSure(_name(l, c).toLowerCase().replaceAll('.', '')),
      help: l.goBackSureHelp,
      yes: l.goBackYes,
    );
    if (!yes || !context.mounted) return;
    final dir = (await copyFolder()).dir;
    if (!context.mounted) return;
    if (await change(context, () => core.goBack(dir: dir, file: c.file))) {
      say(messenger, l.wentBack);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<(CopiesView, String)>(
      load: () async => (await _copies(), (await copyFolder()).dir),
      builder: (context, v) {
        final (c, dir) = v;
        final last = c.copies.where((c) => c.day != null).firstOrNull;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Heading(l.autoCopies),
            Text(l.autoCopiesHelp, style: context.small),
            const SizedBox(height: 8),
            ValueListenableBuilder(
              valueListenable: copyProblem,
              builder: (context, failed, _) => failed == null
                  ? Text(
                      last == null
                          ? l.noCopyYet
                          : l.lastCopy(dayName(l, last.day!).toLowerCase()),
                    )
                  : Text(
                      l.copyFailed,
                      style: TextStyle(color: context.colors.error),
                    ),
            ),
            if (last != null || canPickFolder)
              Text(
                Platform.isIOS ? l.copiesInFiles : l.copiesIn(dir),
                style: context.small,
              ),
            const SizedBox(height: 10),
            Wrap(
              spacing: 10,
              runSpacing: 10,
              children: [
                if (c.copies.isNotEmpty)
                  OutlinedButton.icon(
                    onPressed: () => _goBack(context, c),
                    icon: const Icon(Icons.history),
                    label: Text(l.goBack),
                  ),
                if (canPickFolder)
                  OutlinedButton.icon(
                    onPressed: () => _pickFolder(context),
                    icon: const Icon(Icons.folder_open),
                    label: Text(l.pickFolder),
                  ),
              ],
            ),
          ],
        );
      },
    );
  }
}
