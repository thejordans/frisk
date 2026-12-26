import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../rust/third_party/frisk_core/app/view.dart';

/// The sounds and buzzes of a workout, and what the phone says when it is locked or another
/// app shows. The phones have a small part of their own for it (`frisk/training`: Swift in
/// `AppDelegate`, Kotlin in `Signals`); a computer beeps as it does.
class Signals {
  Signals._();
  static const _channel = MethodChannel('frisk/training');
  static final _phone = Platform.isIOS || Platform.isAndroid;
  static final _plays = _phone || Platform.isMacOS;

  /// Tones as (Hz, seconds), one after another.
  static final _tones = <String, Uint8List>{
    'tick': _wav(const [(660, 0.09)]),
    'go': _wav(const [(990, 0.34)]),
    'mark': _wav(const [(880, 0.12), (0, 0.05), (880, 0.12)]),
    'stop': _wav(const [(880, 0.14), (660, 0.3)]),
    'end': _wav(const [(660, 0.13), (880, 0.13), (990, 0.42)]),
  };

  /// go | mark | stop | end, and tick for the last seconds before.
  static Future<void> give(String kind, {required bool sound}) async {
    if (_phone) {
      kind == 'tick'
          ? HapticFeedback.lightImpact()
          : HapticFeedback.heavyImpact();
      if (kind != 'tick') HapticFeedback.vibrate();
    }
    if (!sound) return;
    if (_plays) {
      await _ask('sound', _tones[kind]);
    } else if (kind != 'tick') {
      await SystemSound.play(SystemSoundType.alert);
    }
  }

  /// Asks for leave to say something when the phone is locked; the phone asks only once.
  static Future<void> allow() => _phone ? _ask('allow') : Future.value();

  /// What the phone is to say by itself, in place of what it was told before.
  static Future<void> plan(List<AlarmView> alarms, {required bool sound}) =>
      !_phone
      ? Future.value()
      : _ask('alarms', {
          'sound': sound,
          'alarms': [
            for (final a in alarms)
              {'at': a.at, 'title': a.title, 'body': a.body},
          ],
        });

  /// What the phone is to say when one hasn't trained for a while; without a time, nothing.
  static Future<void> remind(DateTime? at, String title, String body) => !_phone
      ? Future.value()
      : _ask('remind', {
          'at': at?.millisecondsSinceEpoch,
          'title': title,
          'body': body,
        });

  /// Never stands in the way of the workout.
  static Future<void> _ask(String method, [Object? with_]) async {
    try {
      await _channel.invokeMethod<void>(method, with_);
    } catch (e) {
      debugPrint('signals: $e');
    }
  }
}

/// Tones as a sound file: 16 bits, 22 050 Hz, soft at the edges so they don't click.
Uint8List _wav(List<(double, double)> tones) {
  const rate = 22050;
  final samples = <int>[];
  for (final (hz, seconds) in tones) {
    final n = (rate * seconds).round();
    for (var i = 0; i < n; i++) {
      final edge = math.min(1.0, math.min(i, n - i) / (rate * 0.012));
      samples.add(
        (math.sin(2 * math.pi * hz * i / rate) * 0.55 * edge * 32767).round(),
      );
    }
  }
  final data = ByteData(44 + samples.length * 2);
  void text(int at, String s) {
    for (final (i, c) in s.codeUnits.indexed) {
      data.setUint8(at + i, c);
    }
  }

  void n32(int at, int v) => data.setUint32(at, v, Endian.little);
  void n16(int at, int v) => data.setUint16(at, v, Endian.little);
  text(0, 'RIFF');
  n32(4, 36 + samples.length * 2);
  text(8, 'WAVEfmt ');
  n32(16, 16);
  n16(20, 1);
  n16(22, 1);
  n32(24, rate);
  n32(28, rate * 2);
  n16(32, 2);
  n16(34, 16);
  text(36, 'data');
  n32(40, samples.length * 2);
  for (final (i, s) in samples.indexed) {
    data.setInt16(44 + i * 2, s, Endian.little);
  }
  return data.buffer.asUint8List();
}
