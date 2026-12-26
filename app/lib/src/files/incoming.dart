import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/api/training.dart' as training;
import '../rust/third_party/frisk_core/app/view.dart';
import '../training/shared_workout.dart';
import '../ui/widgets.dart';

/// Files opened with Frisk: tapped in a message, in Files, or double-clicked. The
/// platform's side copies them to somewhere of ours and says where.
const _channel = MethodChannel('frisk/files');

/// A file named when the app was started (Linux and Windows: `frisk recept.frisk`).
String? openedAtStart;

Future<void> listenForFiles(BuildContext context) async {
  Future<void> open(String? path) async {
    if (path != null && context.mounted) await openFrisk(context, path);
  }

  if (Platform.isLinux || Platform.isWindows) {
    final path = openedAtStart;
    openedAtStart = null;
    return open(path);
  }
  _channel.setMethodCallHandler((call) async {
    // not waited for: the platform has no use for when it is closed again
    if (call.method == 'open') open(call.arguments as String?);
  });
  // what came before anyone listened
  try {
    await open(await _channel.invokeMethod<String>('first'));
  } on MissingPluginException {
    // nobody to ask (tests)
  }
}

/// Lets one pick a Frisk file on the device.
Future<String?> pickFrisk() async {
  final f = await openFile(
    acceptedTypeGroups: [
      Platform.isAndroid || Platform.isIOS
          // phones don't know the file type: any file may be picked, and the core says no
          ? const XTypeGroup(
              label: 'Frisk',
              mimeTypes: ['*/*'],
              uniformTypeIdentifiers: ['public.data'],
            )
          : const XTypeGroup(label: 'Frisk', extensions: ['frisk']),
    ],
  );
  return f?.path;
}

/// Picks a file someone sent, and shows what is in it.
Future<void> openRecipeFile(BuildContext context) async {
  final path = await pickFrisk();
  if (path != null && context.mounted) await openFrisk(context, path);
}

/// Shows what is in a Frisk file: a recipe or a workout to add, or everything someone has, which
/// is merged only if they say so.
Future<void> openFrisk(BuildContext context, String path) async {
  final l = context.l10n;
  final messenger = ScaffoldMessenger.of(context);
  try {
    final w = await training.lookAtWorkout(path: path);
    if (!context.mounted) return;
    if (w != null) return await showSharedWorkout(context, path, w);
    final r = await core.lookAt(path: path);
    if (!context.mounted) return;
    if (r != null) return await showShared(context, path, r);
    final yes = await confirm(
      context,
      l.mergeSure,
      help: l.mergeSureHelp,
      yes: l.mergeYes,
    );
    if (yes) say(messenger, await mergeFile(l, path));
  } catch (e) {
    say(messenger, problem(l, e));
  }
}

/// Merges everything in a file; returns what to say about it.
Future<String> mergeFile(L10n l, String path) async {
  final r = await core.mergeBackup(path: path);
  Changes.instance.bump();
  return r.changes == 0 && r.photos == 0
      ? l.importedNone
      : l.imported(n0(r.changes), n0(r.photos));
}

/// The recipe someone sent, and what to do with it. Opens it once it is added.
Future<void> showShared(
  BuildContext context,
  String path,
  SharedRecipe r,
) async {
  final id = await showAppSheet<String>(
    context,
    (_) => _Shared(path, r),
    title: r.title,
    sub: context.l10n.sharedRecipe,
    scroll: false,
  );
  if (id != null && context.mounted) await openRecipe(context, id);
}

class _Shared extends StatefulWidget {
  const _Shared(this.path, this.recipe);
  final String path;
  final SharedRecipe recipe;

  @override
  State<_Shared> createState() => _SharedState();
}

class _SharedState extends State<_Shared> {
  bool _busy = false;
  String? _wrong;

  Future<void> _add({bool asNew = false}) async {
    final l = context.l10n;
    setState(() => _busy = true);
    try {
      final id = await core.addShared(path: widget.path, asNew: asNew);
      Changes.instance.bump();
      if (mounted) Navigator.pop(context, id);
    } catch (e) {
      if (mounted) {
        setState(() {
          _busy = false;
          _wrong = problem(l, e);
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final r = widget.recipe;
    final about = [
      if (r.minutes != null) l.minutes('${r.minutes}'),
      ?r.yieldText,
      if (r.steps > 0) l.stepsN(r.steps.toInt()),
    ].join(' · ');
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Flexible(
          child: SingleChildScrollView(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (r.photo != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 12),
                    child: ClipRRect(
                      borderRadius: radius,
                      child: SizedBox(
                        height: 180,
                        child: Photo(r.photo, pixels: 1200),
                      ),
                    ),
                  ),
                if (r.description.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 10),
                    child: Text(r.description),
                  ),
                if (about.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 6),
                    child: Text(about, style: context.small),
                  ),
                if (r.ingredients.isNotEmpty) ...[
                  Heading(l.ingredients),
                  for (final x in r.ingredients)
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 2),
                      child: Text(x),
                    ),
                ],
                if (r.others.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 12),
                    child: Text(
                      l.sharedOthers(r.others.join(', ')),
                      style: context.small,
                    ),
                  ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 14),
        if (_wrong != null)
          Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: Notice(_wrong!, error: true),
          ),
        ...switch (r.state) {
          'same' => [
            Text(l.sharedSame),
            const SizedBox(height: 10),
            FilledButton(
              onPressed: () => Navigator.pop(context, r.id),
              child: Text(l.showRecipe),
            ),
          ],
          'changed' => [
            Text(l.sharedChanged),
            const SizedBox(height: 10),
            FilledButton(
              onPressed: _busy ? null : () => _add(asNew: true),
              child: Text(l.addBeside),
            ),
            const SizedBox(height: 6),
            OutlinedButton(
              onPressed: _busy ? null : _add,
              child: Text(l.replaceMine),
            ),
          ],
          _ => [
            FilledButton(
              onPressed: _busy ? null : _add,
              child: Text(l.addShared),
            ),
          ],
        },
      ],
    );
  }
}
