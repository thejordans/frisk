import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'photo_editor.dart';
import 'pick.dart';

/// A recipe's photos in the editor, the cover first. Nothing is kept until the
/// recipe is saved.
class PhotosField extends StatefulWidget {
  const PhotosField({super.key, required this.photos, required this.onChanged});
  final List<DraftPhoto> photos;
  final ValueChanged<List<DraftPhoto>> onChanged;

  @override
  State<PhotosField> createState() => _PhotosFieldState();
}

class _PhotosFieldState extends State<PhotosField> {
  bool _busy = false;

  Future<void> _add() async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    var camera = false;
    if (Platform.isIOS || Platform.isAndroid) {
      final what = await showAppSheet<bool>(
        context,
        (context) => Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            ListTile(
              leading: const Icon(Icons.photo_camera_outlined),
              title: Text(l.takePhoto),
              onTap: () => Navigator.pop(context, true),
            ),
            ListTile(
              leading: const Icon(Icons.photo_library_outlined),
              title: Text(l.choosePhotos),
              onTap: () => Navigator.pop(context, false),
            ),
          ],
        ),
      );
      if (what == null || !mounted) return;
      camera = what;
    }
    setState(() => _busy = true);
    // one that can't be read doesn't stop the others
    final added = <DraftPhoto>[];
    var failed = false;
    try {
      for (final file in await pickPhotos(camera: camera)) {
        try {
          added.add(await preparePhoto(file));
        } catch (_) {
          failed = true;
        }
      }
    } catch (_) {
      failed = true;
    }
    if (!mounted) return;
    setState(() => _busy = false);
    if (failed) say(messenger, l.errPhoto);
    if (added.isNotEmpty) widget.onChanged([...widget.photos, ...added]);
  }

  Future<void> _open(int i) async {
    final l = context.l10n;
    final p = widget.photos[i];
    final rest = [...widget.photos]..removeAt(i);
    final what = await showAppSheet<String>(
      context,
      (context) => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final (key, icon, name) in [
            if (p.path != null) ('crop', Icons.crop_rotate, l.cropPhoto),
            if (i > 0) ('cover', Icons.star_outline, l.makeCover),
            ('remove', Icons.delete_outline, l.removePhoto),
          ])
            ListTile(
              leading: Icon(icon),
              title: Text(name),
              onTap: () => Navigator.pop(context, key),
            ),
        ],
      ),
    );
    if (!mounted) return;
    switch (what) {
      case 'cover':
        widget.onChanged([p, ...rest]);
      case 'remove':
        widget.onChanged(rest);
      case 'crop':
        final e = await editPhoto(context, p);
        if (e == null || !mounted) return;
        widget.onChanged([
          ...widget.photos.take(i),
          DraftPhoto(
            id: p.id,
            blob: p.blob,
            path: p.path,
            quarterTurns: e.turns,
            crop: e.crop,
          ),
          ...widget.photos.skip(i + 1),
        ]);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    Widget tile({required String name, VoidCallback? onTap, Widget? child}) =>
        Semantics(
          container: true,
          button: true,
          label: name,
          child: SizedBox(
            width: 132,
            height: 99,
            child: Material(
              color: context.colors.primaryContainer,
              borderRadius: BorderRadius.circular(12),
              clipBehavior: Clip.antiAlias,
              child: Stack(
                fit: StackFit.expand,
                children: [
                  ExcludeSemantics(child: child),
                  Material(
                    type: MaterialType.transparency,
                    child: InkWell(onTap: onTap),
                  ),
                ],
              ),
            ),
          ),
        );
    return Wrap(
      spacing: 10,
      runSpacing: 10,
      children: [
        for (final (i, p) in widget.photos.indexed)
          tile(
            name: i == 0 ? l.coverPhoto : l.photoN('${i + 1}'),
            onTap: () => _open(i),
            child: Stack(
              fit: StackFit.expand,
              children: [
                Photo(
                  p.path == null
                      ? null
                      : PhotoView(
                          path: p.path!,
                          quarterTurns: p.quarterTurns,
                          crop: p.crop,
                        ),
                  pixels: 400,
                ),
                if (i == 0 && widget.photos.length > 1)
                  Align(
                    alignment: Alignment.bottomLeft,
                    child: Container(
                      margin: const EdgeInsets.all(6),
                      padding: const EdgeInsets.symmetric(
                        horizontal: 8,
                        vertical: 2,
                      ),
                      decoration: BoxDecoration(
                        color: Colors.black.withValues(alpha: 0.6),
                        borderRadius: BorderRadius.circular(8),
                      ),
                      child: Text(
                        l.coverPhoto,
                        style: context.small.copyWith(color: Colors.white),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        tile(
          name: l.addPhoto,
          onTap: _busy ? null : _add,
          child: Center(
            child: _busy
                ? const CircularProgressIndicator()
                : Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(
                        Icons.add_a_photo_outlined,
                        color: context.colors.primary,
                      ),
                      const SizedBox(height: 4),
                      Text(l.addPhoto, style: context.small),
                    ],
                  ),
          ),
        ),
      ],
    );
  }
}
