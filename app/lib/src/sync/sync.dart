import 'dart:async';
import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/services.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// Apple's systems let an app back into a folder only with a bookmark
/// (`PickedFolder` in the AppDelegates).
const _channel = MethodChannel('frisk/folder');
bool get _apple => Platform.isIOS || Platform.isMacOS;

/// Android gives no folder that can be used as one; it needs a way of its own.
bool get canSync => !Platform.isAndroid;

/// Keeps this device in step with the others through the folder chosen: when the app
/// opens and closes, soon after something changes, and now and then meanwhile.
class Syncing extends ChangeNotifier {
  Syncing._();
  static final instance = Syncing._();

  bool busy = false;
  Object? problem;
  SyncReport? last;

  Timer? _soon;
  bool _again = false;
  bool _taking = false;

  void begin() {
    Changes.instance.addListener(() {
      if (_taking) return; // what came from the others is not news to them
      _soon?.cancel();
      _soon = Timer(const Duration(seconds: 4), run);
    });
    Timer.periodic(const Duration(minutes: 1), (_) => run());
    run();
  }

  /// Where the folder is now; null when none was chosen.
  static Future<String?> folder() async {
    final f = await core.syncFolder();
    if (f == null || !_apple) return f?.path;
    final open = await _channel.invokeMapMethod<String, String>(
      'open',
      f.bookmark,
    );
    return open?['path'] ?? f.path; // not there: the core says so
  }

  /// What other devices call this one.
  static String get name => switch (Platform.operatingSystem) {
    'ios' => 'iPhone/iPad',
    'macos' => 'Mac',
    'windows' => 'Windows (${Platform.localHostname})',
    _ => 'Linux (${Platform.localHostname})',
  };

  Future<void> run() async {
    if (!canSync) return;
    if (busy) {
      _again = true;
      return;
    }
    busy = true;
    try {
      final dir = await folder();
      if (dir == null) return;
      notifyListeners();
      final r = last = await core.sync_(dir: dir, name: name);
      problem = null;
      if (r.changes > 0 || r.photos > 0) {
        _taking = true;
        Changes.instance.bump();
        _taking = false;
      }
    } catch (e) {
      problem = e;
    } finally {
      busy = false;
      notifyListeners();
    }
    if (_again) {
      _again = false;
      await run();
    }
  }

  /// Asks for a folder and starts. Tests give their own `dir`.
  Future<void> choose(BuildContext context, {String? dir}) async {
    final l = context.l10n;
    String? bookmark;
    if (dir == null && _apple) {
      final f = await _channel.invokeMapMethod<String, String>('pick');
      (dir, bookmark) = (f?['path'], f?['bookmark']);
    } else {
      dir ??= await getDirectoryPath();
    }
    if (dir == null || !context.mounted) return;
    if (!await confirm(
          context,
          l.syncSure,
          help: '$dir\n\n${l.syncSureHelp}',
          yes: l.syncYes,
        ) ||
        !context.mounted) {
      return;
    }
    if (await change(
      context,
      () => core.startSync(dir: dir!, bookmark: bookmark),
    )) {
      last = null;
      await run();
    }
  }

  Future<void> stop(BuildContext context) async {
    final l = context.l10n;
    if (await confirm(
          context,
          l.syncStopSure,
          help: l.syncStopHelp,
          yes: l.syncStop,
        ) &&
        context.mounted) {
      await change(context, core.stopSync);
      problem = null;
      last = null;
      notifyListeners();
    }
  }
}

/// "2026-12-23 14:05:00" (UTC) as here and now: "idag 15:05".
String whenText(L10n l, String utc) {
  final t = DateTime.parse('${utc.replaceFirst(' ', 'T')}Z').toLocal();
  return '${dayName(l, dayText(t)).toLowerCase()} ${DateFormat('HH:mm').format(t)}';
}

/// In Profil: choosing the folder, and how it goes.
class SyncSection extends StatelessWidget {
  const SyncSection({super.key});

  Future<SyncView?> _load() async {
    final dir = await Syncing.folder();
    return dir == null ? null : core.syncView(dir: dir);
  }

  @override
  Widget build(BuildContext context) {
    if (!canSync) return const SizedBox.shrink();
    final l = context.l10n;
    final s = Syncing.instance;
    return ListenableBuilder(
      listenable: s,
      builder: (context, _) => Loader<SyncView?>(
        watch: (s.busy, s.last),
        load: _load,
        builder: (context, v) => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Heading(l.syncFolderTitle),
            if (v == null) ...[
              Text(l.syncHelp, style: context.small),
              const SizedBox(height: 10),
              Align(
                alignment: Alignment.centerLeft,
                child: OutlinedButton.icon(
                  onPressed: () => s.choose(context),
                  icon: const Icon(Icons.sync),
                  label: Text(l.syncStart),
                ),
              ),
            ] else ...[
              if (s.problem != null)
                Text(
                  problem(l, s.problem!),
                  style: TextStyle(color: context.colors.error),
                )
              else
                Text(
                  v.at == null
                      ? (s.busy ? l.syncing : l.syncNever)
                      : l.syncAt(whenText(l, v.at!)),
                ),
              if (s.last?.newer ?? false)
                Text(l.syncNewer, style: TextStyle(color: context.frisk.copper))
              else if (s.last?.waiting ?? false)
                Text(l.syncWaiting, style: context.small),
              // where Apple keeps it says nothing to anyone
              if (!Platform.isIOS)
                Text(l.syncIn(v.folder), style: context.small),
              if (v.devices.isNotEmpty) ...[
                const SizedBox(height: 10),
                Text(l.syncDevices, style: context.text.labelLarge),
                for (final d in v.devices)
                  Padding(
                    padding: const EdgeInsets.only(top: 6),
                    child: Row(
                      children: [
                        Expanded(child: Text(d.name)),
                        Text(
                          d.here ? l.syncHere : whenText(l, d.at),
                          style: context.small,
                        ),
                      ],
                    ),
                  ),
              ],
              const SizedBox(height: 12),
              Wrap(
                spacing: 10,
                runSpacing: 10,
                children: [
                  OutlinedButton.icon(
                    onPressed: s.busy ? null : s.run,
                    icon: const Icon(Icons.sync),
                    label: Text(l.syncNow),
                  ),
                  TextButton(
                    onPressed: () => s.stop(context),
                    child: Text(l.syncStop),
                  ),
                ],
              ),
            ],
          ],
        ),
      ),
    );
  }
}
