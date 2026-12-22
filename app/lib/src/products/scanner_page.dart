import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// Reads a barcode with the camera, or from digits typed (which is also what a USB
/// scanner does). Returns the code and what it leads to. The picture never leaves
/// the device.
class ScannerPage extends StatefulWidget {
  const ScannerPage({super.key});

  @override
  State<ScannerPage> createState() => _ScannerPageState();
}

class _ScannerPageState extends State<ScannerPage> {
  static final _hasCamera =
      Platform.isIOS || Platform.isAndroid || Platform.isMacOS;

  final _digits = TextEditingController();
  late final _camera = _hasCamera
      ? MobileScannerController(
          // what is printed on food; fewer kinds read faster and surer
          formats: const [
            BarcodeFormat.ean13,
            BarcodeFormat.ean8,
            BarcodeFormat.upcA,
            BarcodeFormat.upcE,
            BarcodeFormat.itf14,
          ],
        )
      : null;

  /// What was wrong with the digits typed.
  String? _error;

  /// One code is enough: the camera goes on seeing it while the page closes.
  bool _done = false;

  @override
  void dispose() {
    _digits.dispose();
    _camera?.dispose();
    super.dispose();
  }

  Future<void> _seen(BarcodeCapture c) async {
    for (final b in c.barcodes) {
      final text = b.rawValue;
      if (_done || text == null) continue;
      // a half-read code has a wrong check digit: wait for a good reading
      try {
        await _found(text);
      } catch (_) {}
    }
  }

  Future<void> _found(String text) async {
    final hit = await core.findBarcode(typed: text);
    if (_done || !mounted) return;
    _done = true;
    HapticFeedback.mediumImpact();
    Navigator.pop<BarcodeHit>(context, hit);
  }

  Future<void> _typed() async {
    try {
      await _found(_digits.text);
    } catch (e) {
      if (mounted) setState(() => _error = problem(context.l10n, e));
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final camera = _camera;
    return Scaffold(
      appBar: AppBar(
        title: Text(l.scan),
        actions: [
          if (camera != null)
            ValueListenableBuilder(
              valueListenable: camera,
              builder: (context, s, _) => s.torchState == TorchState.unavailable
                  ? const SizedBox.shrink()
                  : IconButton(
                      icon: Icon(
                        s.torchState == TorchState.on
                            ? Icons.flashlight_off_outlined
                            : Icons.flashlight_on_outlined,
                      ),
                      tooltip: l.torch,
                      onPressed: camera.toggleTorch,
                    ),
            ),
        ],
      ),
      body: SafeArea(
        child: Column(
          children: [
            if (camera != null)
              Expanded(
                child: MobileScanner(
                  controller: camera,
                  onDetect: _seen,
                  errorBuilder: (context, e) => Center(
                    child: Empty(
                      icon: Icons.no_photography_outlined,
                      title:
                          e.errorCode == MobileScannerErrorCode.permissionDenied
                          ? l.scanCameraDenied
                          : l.scanNoCamera,
                    ),
                  ),
                  overlayBuilder: (context, box) => Center(
                    child: Container(
                      width: (box.maxWidth * 0.8).clamp(0, 420),
                      height: 150,
                      decoration: BoxDecoration(
                        border: Border.all(color: Colors.white, width: 3),
                        borderRadius: BorderRadius.circular(16),
                      ),
                    ),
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
                    if (camera != null) ...[
                      Text(l.scanHelp, textAlign: TextAlign.center),
                      const SizedBox(height: 12),
                    ],
                    TextField(
                      controller: _digits,
                      autofocus: camera == null,
                      keyboardType: TextInputType.number,
                      textInputAction: TextInputAction.search,
                      onSubmitted: (_) => _typed(),
                      onChanged: (_) {
                        if (_error != null) setState(() => _error = null);
                      },
                      decoration: InputDecoration(
                        labelText: l.scanType,
                        errorText: _error,
                        errorMaxLines: 2,
                        suffixIcon: IconButton(
                          icon: const Icon(Icons.arrow_forward),
                          tooltip: l.lookUp,
                          onPressed: _typed,
                        ),
                      ),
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
