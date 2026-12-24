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
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 12,
          children: [
            OutlinedButton.icon(
              onPressed: () => Navigator.pop(context, true),
              icon: const Icon(Ic.camera),
              label: Text(l.takePhoto),
            ),
            OutlinedButton.icon(
              onPressed: () => Navigator.pop(context, false),
              icon: const Icon(Ic.folder),
              label: Text(l.choosePhotos),
            ),
          ],
        ),
        title: l.addPhoto,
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

  Future<void> _crop(int i) async {
    final p = widget.photos[i];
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

  List<DraftPhoto> _without(int i) => [...widget.photos]..removeAt(i);

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    Widget link(String text, VoidCallback onTap, {bool danger = false}) =>
        TextButton(
          style: TextButton.styleFrom(
            padding: const EdgeInsets.symmetric(horizontal: 4),
            minimumSize: const Size(0, 32),
            foregroundColor: danger ? context.frisk.danger : null,
            textStyle: context.small.copyWith(fontWeight: FontWeight.w600),
          ),
          onPressed: onTap,
          child: Text(text),
        );
    return LayoutBuilder(
      builder: (context, box) {
        final n = (box.maxWidth / 190).floor().clamp(2, 4);
        final w = (box.maxWidth - 12 * (n - 1)) / n;
        return Wrap(
          spacing: 12,
          runSpacing: 14,
          children: [
            for (final (i, p) in widget.photos.indexed)
              SizedBox(
                width: w,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 6,
                  children: [
                    Semantics(
                      image: true,
                      label: i == 0 ? l.coverPhoto : l.photoN('${i + 1}'),
                      child: ClipRRect(
                        borderRadius: radius,
                        child: SizedBox(
                          width: w,
                          height: w * 0.75,
                          child: Photo(
                            p.path == null
                                ? null
                                : PhotoView(
                                    path: p.path!,
                                    quarterTurns: p.quarterTurns,
                                    crop: p.crop,
                                  ),
                            pixels: 500,
                          ),
                        ),
                      ),
                    ),
                    Wrap(
                      spacing: 6,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        if (i == 0)
                          Tag(l.coverPhoto)
                        else
                          link(
                            l.makeCover,
                            () => widget.onChanged([p, ..._without(i)]),
                          ),
                        if (p.path != null) link(l.editPhoto, () => _crop(i)),
                        link(
                          l.remove,
                          () => widget.onChanged(_without(i)),
                          danger: true,
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            Semantics(
              button: true,
              label: l.addPhoto,
              excludeSemantics: true,
              onTap: _busy ? null : _add,
              child: Material(
                color: context.frisk.soft,
                shape: RoundedRectangleBorder(
                  borderRadius: radius,
                  side: BorderSide(color: context.frisk.line, width: 1.5),
                ),
                clipBehavior: Clip.antiAlias,
                child: InkWell(
                  onTap: _busy ? null : _add,
                  child: SizedBox(
                    width: w,
                    height: w * 0.75,
                    child: Center(
                      child: _busy
                          ? const CircularProgressIndicator()
                          : Column(
                              mainAxisSize: MainAxisSize.min,
                              spacing: 6,
                              children: [
                                Icon(Ic.camera, color: context.colors.primary),
                                Text(l.addPhoto, style: context.small),
                              ],
                            ),
                    ),
                  ),
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}
