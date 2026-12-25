import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

import '../rust/api/app.dart' as core;
import '../rust/api/peers.dart' as net;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'sync.dart';

/// Talking directly to one's own devices, and to other people's about shared lists. The
/// core does it by itself; here it is told of changes, and tells of those that came.
class Peers extends ChangeNotifier {
  Peers._();
  static final instance = Peers._();

  Timer? _soon;
  bool _taking = false;

  Future<void> begin() async {
    net.peerNews().listen((changed) {
      if (changed) {
        // not to be told back
        _taking = true;
        Changes.instance.bump();
        _taking = false;
      }
      notifyListeners();
    });
    Changes.instance.addListener(() {
      if (_taking) return;
      _soon?.cancel();
      _soon = Timer(const Duration(milliseconds: 700), net.nudgePeers);
    });
    try {
      await net.startPeers(name: Syncing.name);
    } catch (e) {
      debugPrint('no network: $e');
    }
    notifyListeners();
  }

  void tell() => notifyListeners();
}

/// Shows an invitation, for one of my devices (`own`) or someone else. True when it was
/// accepted.
Future<bool> invite(BuildContext context, {required bool own}) async {
  final l = context.l10n;
  if (!own) {
    // what they will see
    final now = (await net.peers()).view.myName;
    if (!context.mounted) return false;
    if (now.isEmpty) {
      final name = await askText(context, l.peerYourName, label: l.name);
      if (name == null || !context.mounted) return false;
      if (!await change(context, () => core.setMyName(name: name)) ||
          !context.mounted) {
        return false;
      }
    }
  }
  return await showAppSheet<bool>(
        context,
        (_) => _Invite(own: own),
        title: own ? l.peerOwn : l.peerFriend,
        width: 440,
      ) ??
      false;
}

int _known(net.PeersNow p) =>
    p.view.devices.length + p.view.friends.fold(0, (n, _) => n + 1);

class _Invite extends StatefulWidget {
  const _Invite({required this.own});
  final bool own;

  @override
  State<_Invite> createState() => _InviteState();
}

class _InviteState extends State<_Invite> {
  late final Future<net.Invitation> _code = _make();
  int _before = 0;
  bool _done = false;

  Future<net.Invitation> _make() async {
    _before = _known(await net.peers());
    return net.invite(own: widget.own, name: Syncing.name);
  }

  @override
  void initState() {
    super.initState();
    Peers.instance.addListener(_look);
  }

  @override
  void dispose() {
    Peers.instance.removeListener(_look);
    super.dispose();
  }

  /// Someone new: the invitation was read.
  Future<void> _look() async {
    await _code;
    final now = _known(await net.peers());
    if (_done || !mounted || now <= _before) return;
    _done = true;
    say(ScaffoldMessenger.of(context), context.l10n.peerDone);
    Navigator.pop(context, true);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return FutureBuilder(
      future: _code,
      builder: (context, s) {
        if (s.hasError) {
          return Empty(
            icon: Ic.offline,
            title: l.errorTitle,
            help: problem(l, s.error!),
          );
        }
        final code = s.data;
        if (code == null) {
          return const SizedBox(
            height: 240,
            child: Center(child: CircularProgressIndicator()),
          );
        }
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(widget.own ? l.peerOwnHelp : l.peerFriendHelp),
            const SizedBox(height: 16),
            Semantics(
              image: true,
              label: l.peerCode,
              child: AspectRatio(
                aspectRatio: 1,
                child: ClipRRect(
                  borderRadius: radius,
                  child: CustomPaint(painter: _Square(code.size, code.dots)),
                ),
              ),
            ),
            const SizedBox(height: 16),
            Text(l.peerHow, style: context.small),
            const SizedBox(height: 10),
            OutlinedButton.icon(
              onPressed: () async {
                final messenger = ScaffoldMessenger.of(context);
                await Clipboard.setData(ClipboardData(text: code.code));
                say(messenger, l.peerCopied);
              },
              icon: const Icon(Ic.copy),
              label: Text(l.peerCopy),
            ),
          ],
        );
      },
    );
  }
}

/// Dark on white whatever the theme, with room around: cameras want it so.
class _Square extends CustomPainter {
  _Square(this.size, this.dots);
  final int size;
  final Uint8List dots;

  @override
  void paint(Canvas canvas, Size box) {
    canvas.drawRect(Offset.zero & box, Paint()..color = Colors.white);
    const room = 4;
    final d = box.width / (size + 2 * room);
    final dark = Paint()
      ..color = Colors.black
      ..isAntiAlias = false;
    for (var i = 0; i < dots.length; i++) {
      if (dots[i] == 0) continue;
      final (x, y) = (i % size + room, i ~/ size + room);
      canvas.drawRect(
        Rect.fromLTRB(x * d, y * d, (x + 1) * d, (y + 1) * d),
        dark,
      );
    }
  }

  @override
  bool shouldRepaint(_Square old) => old.dots != dots;
}

/// Reads another device's invitation, with the camera or as text, and accepts it.
Future<void> readInvitation(BuildContext context) =>
    pushFull<void>(context, (_) => const ReadCode());

class ReadCode extends StatefulWidget {
  const ReadCode({super.key});

  @override
  State<ReadCode> createState() => _ReadCodeState();
}

class _ReadCodeState extends State<ReadCode> {
  final _text = TextEditingController();
  final _camera = Platform.isIOS || Platform.isAndroid || Platform.isMacOS
      ? MobileScannerController(formats: const [BarcodeFormat.qrCode])
      : null;
  String? _wrong;
  bool _busy = false;

  @override
  void dispose() {
    _text.dispose();
    _camera?.dispose();
    super.dispose();
  }

  Future<void> _read(String code) async {
    if (_busy) return;
    final l = context.l10n;
    setState(() {
      _busy = true;
      _wrong = null;
    });
    try {
      final by = await net.lookAtInvitation(code: code);
      if (!mounted) return;
      final yes = await confirm(
        context,
        by.own ? l.peerJoinOwn(by.who) : l.peerJoinFriend(by.who),
        help: by.own ? l.peerJoinOwnHelp : l.peerJoinFriendHelp,
        yes: l.peerJoin,
      );
      if (!yes || !mounted) return;
      if (!by.own && (await net.peers()).view.myName.isEmpty) {
        if (!mounted) return;
        final name = await askText(context, l.peerYourName, label: l.name);
        if (name == null) return;
        await core.setMyName(name: name);
      }
      await net.acceptInvitation(code: code, name: Syncing.name);
      Changes.instance.bump();
      Peers.instance.tell();
      if (!mounted) return;
      say(ScaffoldMessenger.of(context), l.peerDone);
      Navigator.pop(context);
    } catch (e) {
      if (mounted) setState(() => _wrong = problem(l, e));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(title: Text(l.peerRead)),
      body: SafeArea(
        child: Column(
          children: [
            if (_camera != null)
              Expanded(
                child: MobileScanner(
                  controller: _camera,
                  onDetect: (c) {
                    final code = c.barcodes.firstOrNull?.rawValue;
                    // after a refusal it isn't tried again until it is another one
                    if (code != null && _wrong == null) _read(code);
                  },
                  errorBuilder: (context, e) => Center(
                    child: Empty(icon: Ic.noPhoto, title: l.peerNoCamera),
                  ),
                ),
              ),
            Padding(
              padding: const EdgeInsets.all(16),
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 480),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Text(l.peerReadHelp),
                    const SizedBox(height: 12),
                    TextField(
                      controller: _text,
                      autofocus: _camera == null,
                      onChanged: (_) => setState(() => _wrong = null),
                      onSubmitted: _read,
                      decoration: InputDecoration(
                        labelText: l.peerCode,
                        errorText: _wrong,
                        errorMaxLines: 3,
                      ),
                    ),
                    const SizedBox(height: 12),
                    FilledButton(
                      onPressed: _busy || _text.text.trim().isEmpty
                          ? null
                          : () => _read(_text.text),
                      child: Text(_busy ? l.peerJoining : l.peerJoin),
                    ),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Those there are, by name; or what the page is for.
Future<String> peersLine(L10n l) async {
  final v = (await net.peers()).view;
  final all = [
    for (final d in v.devices) d.name,
    for (final f in v.friends) f.name,
  ];
  return all.isEmpty ? l.devicesAndPeopleHelp : all.join(', ');
}

/// In Profil: my devices and the people I share lists with.
class PeersSection extends StatelessWidget {
  const PeersSection({super.key});

  Widget _row(
    BuildContext context, {
    required IconData icon,
    required String name,
    required String detail,
    required bool near,
    required List<PopupMenuItem<void>> menu,
  }) => Container(
    constraints: const BoxConstraints(minHeight: 58),
    decoration: BoxDecoration(
      border: Border(bottom: BorderSide(color: context.frisk.line)),
    ),
    child: Row(
      spacing: 12,
      children: [
        Icon(icon, color: near ? context.colors.primary : context.frisk.muted),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(name, style: context.text.labelLarge),
              Text(detail, style: context.small),
            ],
          ),
        ),
        PopupMenuButton<void>(
          icon: const Icon(Ic.more),
          itemBuilder: (_) => menu,
        ),
      ],
    ),
  );

  String _met(L10n l, bool near, String? met) => near
      ? l.peerNear
      : met == null
      ? l.peerNotMet
      : l.peerMet(whenUtc(l, met));

  Future<void> _rename(BuildContext context, FriendView f) async {
    final name = await askText(
      context,
      context.l10n.renameList,
      label: context.l10n.name,
      initial: f.name,
    );
    if (name != null && context.mounted) {
      await change(context, () => core.renameFriend(id: f.id, name: name));
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return ListenableBuilder(
      listenable: Peers.instance,
      builder: (context, _) => Loader<net.PeersNow>(
        // asked again each time there is news
        watch: Object(),
        load: net.peers,
        builder: (context, p) {
          final v = p.view;
          bool near(String node) => p.reached.contains(node);
          Future<void> sure(
            String title,
            String help,
            Future<void> Function() run,
          ) async {
            if (await confirm(context, title, help: help) && context.mounted) {
              await change(context, run);
            }
          }

          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Heading(l.syncTitle, top: 0),
              Text(
                v.removed ? l.peerRemoved : l.peersHelp,
                style: v.removed
                    ? TextStyle(color: context.frisk.copper)
                    : context.small,
              ),
              for (final d in v.devices)
                _row(
                  context,
                  icon: Ic.devices,
                  name: d.name,
                  detail: _met(l, near(d.node), d.met),
                  near: near(d.node),
                  menu: [
                    PopupMenuItem(
                      onTap: () => sure(
                        l.removePlace(d.name),
                        l.peerRemoveHelp,
                        () => core.removeDevice(node: d.node),
                      ),
                      child: Text(l.remove),
                    ),
                  ],
                ),
              const SizedBox(height: 10),
              Wrap(
                spacing: 10,
                runSpacing: 10,
                children: [
                  OutlinedButton.icon(
                    onPressed: () => invite(context, own: true),
                    icon: const Icon(Ic.devices),
                    label: Text(l.peerOwn),
                  ),
                  OutlinedButton.icon(
                    onPressed: () => readInvitation(context),
                    icon: const Icon(Ic.qr),
                    label: Text(l.peerRead),
                  ),
                  if (v.devices.isNotEmpty)
                    TextButton(
                      onPressed: () =>
                          sure(l.peerLeave, l.syncStopHelp, net.leaveDevices),
                      child: Text(l.syncStop),
                    ),
                ],
              ),
              Heading(l.peerPeople),
              Text(l.peerPeopleHelp, style: context.small),
              for (final f in v.friends)
                _row(
                  context,
                  icon: Ic.user,
                  name: f.name,
                  detail: f.shares.isEmpty
                      ? _met(l, false, f.met)
                      : l.peerShares(f.shares.join(', ')),
                  near: false,
                  menu: [
                    PopupMenuItem(
                      onTap: () => _rename(context, f),
                      child: Text(l.renameList),
                    ),
                    PopupMenuItem(
                      onTap: () => sure(
                        l.removePlace(f.name),
                        l.peerRemoveFriendHelp,
                        () => core.removeFriend(id: f.id),
                      ),
                      child: Text(l.remove),
                    ),
                  ],
                ),
              const SizedBox(height: 10),
              Align(
                alignment: Alignment.centerLeft,
                child: OutlinedButton.icon(
                  onPressed: () => invite(context, own: false),
                  icon: const Icon(Ic.personAdd),
                  label: Text(l.peerFriend),
                ),
              ),
            ],
          );
        },
      ),
    );
  }
}

/// "Dela": whom a shopping list, or else a collection, is shared with. Said at once,
/// not with the rest of the settings around it.
class ShareWith extends StatelessWidget {
  const ShareWith(this.id, {super.key, this.collection = false});
  final String id;
  final bool collection;

  Future<List<LinkView>> _shared() async => collection
      ? (await core.collectionView(id: id, today: today())).shared
      : (await core.listView(id: id)).shared;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Field(
      l.shareTitle,
      child: Loader<(net.PeersNow, List<LinkView>)>(
        load: () async => (await net.peers(), await _shared()),
        loading: const SizedBox(height: 60),
        builder: (context, v) {
          final friends = v.$1.view.friends;
          final with_ = v.$2.map((f) => f.id).toSet();
          return Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              for (final f in friends)
                CheckRow(
                  f.name,
                  on: with_.contains(f.id),
                  onChanged: (on) => change(
                    context,
                    () => core.shareWith(
                      list: !collection,
                      id: id,
                      friend: f.id,
                      on_: on,
                    ),
                  ),
                ),
              Text(
                friends.isEmpty
                    ? l.shareNobody
                    : collection
                    ? l.shareCollectionHelp
                    : l.shareCan,
                style: context.small,
              ),
              TextButton.icon(
                style: TextButton.styleFrom(padding: EdgeInsets.zero),
                onPressed: () => invite(context, own: false),
                icon: const Icon(Ic.personAdd),
                label: Text(l.peerFriend),
              ),
            ],
          );
        },
      ),
    );
  }
}
