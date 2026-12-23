import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/widgets.dart';
import 'package:path_provider/path_provider.dart';
import 'package:share_plus/share_plus.dart';

/// Makes a file with `write` and gives it away: through the share sheet on a phone,
/// saved where one likes on a computer. False when it was called off.
Future<bool> deliver(
  BuildContext context,
  String name,
  Future<void> Function(String path) write,
) async {
  // iPads point the share sheet at the button
  final box = context.findRenderObject() as RenderBox?;
  final from = box == null ? null : box.localToGlobal(Offset.zero) & box.size;
  if (Platform.isIOS || Platform.isAndroid) {
    final path = '${(await getTemporaryDirectory()).path}/$name';
    await write(path);
    final r = await SharePlus.instance.share(
      ShareParams(
        // the type Android knows an unknown ending by, and we ask to be offered for
        files: [XFile(path, mimeType: 'application/octet-stream')],
        sharePositionOrigin: from,
      ),
    );
    return r.status == ShareResultStatus.success;
  }
  final to = await getSaveLocation(suggestedName: name);
  if (to == null) return false;
  await write(to.path);
  return true;
}
