import 'package:material_ui/material_ui.dart';

import '../language.dart';
import '../rust/api/about.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../sync/peers.dart';
import '../sync/sync.dart';
import '../ui/widgets.dart';
import 'copies.dart';
import 'data_files.dart';
import 'targets_page.dart';

/// Profil: goals, body, how to track, and the data on this device.
class ProfilePage extends StatelessWidget {
  const ProfilePage({super.key, required this.about});
  final About about;

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: Text(context.l10n.navProfile)),
    body: Loader<ProfileView>(
      load: () => core.profile(day: today()),
      builder: (context, p) => PageList(
        maxWidth: 560,
        // all of it at once: sections that load anew when scrolled back to would make
        // the page jump
        children: [
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              _Form(p),
              const DataSection(),
              const PeersSection(),
              const SyncSection(),
              const CopiesSection(),
              const _LanguageChoice(),
              const SizedBox(height: 24),
              Text(
                '${context.l10n.version(about.coreVersion)} · SQLite ${about.sqliteVersion}',
                style: context.small,
              ),
            ],
          ),
        ],
      ),
    ),
  );
}

class _LanguageChoice extends StatelessWidget {
  const _LanguageChoice();

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Heading(l.language),
        Chips(
          children: [
            for (final (key, name) in [
              (null, l.languageDevice),
              ('sv', 'Svenska'),
              ('en', 'English'),
            ])
              ChoiceChip(
                label: Text(name),
                selected: Language.choice.value == key,
                showCheckmark: false,
                onSelected: (_) => Language.choose(key),
              ),
          ],
        ),
      ],
    );
  }
}

class _Form extends StatefulWidget {
  const _Form(this.p);
  final ProfileView p;

  @override
  State<_Form> createState() => _FormState();
}

class _FormState extends State<_Form> {
  late ProfileView _p = widget.p;
  final _height = TextEditingController();
  final _goalWeight = TextEditingController();
  final _kcal = TextEditingController();
  final _protein = TextEditingController();
  final _carbs = TextEditingController();
  final _fat = TextEditingController();
  late final _all = [_height, _goalWeight, _kcal, _protein, _carbs, _fat];

  @override
  void initState() {
    super.initState();
    _fill(null);
  }

  @override
  void didUpdateWidget(_Form old) {
    super.didUpdateWidget(old);
    if (old.p == widget.p) return;
    _p = widget.p;
    _fill(old.p);
  }

  /// Puts the profile's numbers in the fields, but not over one being typed in.
  void _fill(ProfileView? was) {
    void set(TextEditingController c, double? now, double? before) {
      if (was == null || c.text == numText(before)) c.text = numText(now);
    }

    final p = widget.p;
    set(_height, p.height, was?.height);
    set(_goalWeight, p.goalWeight, was?.goalWeight);
    set(_kcal, p.kcal, was?.kcal);
    set(_protein, p.protein, was?.protein);
    set(_carbs, p.carbs, was?.carbs);
    set(_fat, p.fat, was?.fat);
  }

  @override
  void dispose() {
    for (final c in _all) {
      c.dispose();
    }
    super.dispose();
  }

  /// Choices are saved as they are made; typed numbers when leaving the field.
  Future<void> _save({
    String? sex,
    String? birthDate,
    String? activity,
    double? pace,
    bool? auto,
    bool? adaptive,
    String? tracking,
    bool? showKcal,
  }) async {
    double? n(TextEditingController c, double? was) =>
        c.text == numText(was) ? was : core.readNumber(text: c.text);
    final p = ProfileView(
      sex: sex ?? _p.sex,
      height: n(_height, _p.height),
      birthDate: birthDate ?? _p.birthDate,
      activity: activity ?? _p.activity,
      pace: pace ?? _p.pace,
      proteinPerKg: _p.proteinPerKg,
      fatPct: _p.fatPct,
      auto: auto ?? _p.auto,
      adaptive: adaptive ?? _p.adaptive,
      tracking: tracking ?? _p.tracking,
      showKcal: showKcal ?? _p.showKcal,
      kcal: n(_kcal, _p.kcal),
      protein: n(_protein, _p.protein),
      carbs: n(_carbs, _p.carbs),
      fat: n(_fat, _p.fat),
      goalWeight: n(_goalWeight, _p.goalWeight),
      missing: _p.missing,
      floored: _p.floored,
    );
    await change(context, () => core.saveProfile(profile: p));
  }

  Widget _number(TextEditingController c, String label) => Focus(
    skipTraversal: true,
    canRequestFocus: false,
    onFocusChange: (on) {
      if (!on && mounted) _save();
    },
    child: NumberField(controller: c, label: label),
  );

  Future<void> _birthDate() async {
    final d = await showDatePicker(
      context: context,
      initialDate: _p.birthDate == null ? DateTime(1990) : dayOf(_p.birthDate!),
      firstDate: DateTime(1900),
      lastDate: DateTime.now(),
      initialEntryMode: DatePickerEntryMode.input,
    );
    if (d != null) await _save(birthDate: dayText(d));
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final paces = {
      -0.75: l.paceLose(numText(0.75)),
      -0.5: l.paceLose(numText(0.5)),
      -0.25: l.paceLose(numText(0.25)),
      0.0: l.paceKeep,
      0.25: l.paceGain(numText(0.25)),
    };
    final activities = {
      'sedentary': l.actSedentary,
      'light': l.actLight,
      'moderate': l.actModerate,
      'active': l.actActive,
      'very': l.actVery,
    };
    final missing = [
      for (final m in _p.missing)
        switch (m) {
          'sex' => l.missSex,
          'height' => l.missHeight,
          'birth_date' => l.missBirth,
          _ => l.missWeight,
        },
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Heading(l.goals),
        SwitchListTile(
          contentPadding: EdgeInsets.zero,
          title: Text(l.goalsAuto),
          subtitle: Text(l.goalsAutoHelp, style: context.small),
          value: _p.auto,
          onChanged: (on) => _save(auto: on),
        ),
        if (_p.auto && missing.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: Text(
              l.missing(missing.join(', ')),
              style: TextStyle(color: context.frisk.copper),
            ),
          ),
        if (_p.auto && missing.isEmpty)
          Panel(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  l.kcalValue(n0(_p.kcal ?? 0)),
                  style: context.text.headlineMedium,
                ),
                Text(
                  '${l.protein} ${n0(_p.protein ?? 0)} g · ${l.carbs} ${n0(_p.carbs ?? 0)} g · ${l.fat} ${n0(_p.fat ?? 0)} g',
                ),
                const SizedBox(height: 8),
                Text(l.burn(n0(_p.burn ?? 0)), style: context.small),
                if (_p.measuredBurn != null)
                  Text(
                    l.burnMeasured(n0(_p.measuredBurn!)),
                    style: context.small,
                  ),
                if (_p.floored) Text(l.floored, style: context.small),
              ],
            ),
          )
        else
          FieldGrid(
            children: [
              _number(_kcal, l.kcal),
              _number(_protein, '${l.protein} (g)'),
              _number(_carbs, '${l.carbs} (g)'),
              _number(_fat, '${l.fat} (g)'),
            ],
          ),
        if (_p.auto) ...[
          const SizedBox(height: 12),
          DropdownButtonFormField<double>(
            key: ValueKey(('pace', _p.pace)),
            initialValue: paces.containsKey(_p.pace) ? _p.pace : null,
            isExpanded: true,
            decoration: InputDecoration(labelText: l.pace),
            items: [
              for (final e in paces.entries)
                DropdownMenuItem(value: e.key, child: Text(e.value)),
            ],
            onChanged: (v) => _save(pace: v),
          ),
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            title: Text(l.adaptive),
            subtitle: Text(l.adaptiveHelp, style: context.small),
            value: _p.adaptive,
            onChanged: (on) => _save(adaptive: on),
          ),
        ],
        Heading(l.tracking),
        SegmentedButton<String>(
          showSelectedIcon: false,
          segments: [
            ButtonSegment(value: 'kcal', label: Text(l.trackKcal)),
            ButtonSegment(value: 'points', label: Text(l.trackPoints)),
            ButtonSegment(value: 'balance', label: Text(l.trackBalance)),
          ],
          selected: {_p.tracking},
          onSelectionChanged: (s) => _save(tracking: s.first),
        ),
        if (_p.tracking != 'kcal')
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            title: Text(l.showKcal),
            value: _p.showKcal,
            onChanged: (on) => _save(showKcal: on),
          ),
        TargetsTile(tracking: _p.tracking),
        Heading(l.body),
        SegmentedButton<String>(
          showSelectedIcon: false,
          emptySelectionAllowed: true,
          segments: [
            ButtonSegment(value: 'female', label: Text(l.female)),
            ButtonSegment(value: 'male', label: Text(l.male)),
          ],
          selected: {?_p.sex},
          onSelectionChanged: (s) => _save(sex: s.firstOrNull),
        ),
        const SizedBox(height: 12),
        FieldGrid(
          children: [
            _number(_height, l.height),
            _number(_goalWeight, l.goalWeight),
          ],
        ),
        ListTile(
          contentPadding: EdgeInsets.zero,
          title: Text(l.birthDate),
          trailing: Text(_p.birthDate ?? l.notSet),
          onTap: _birthDate,
        ),
        DropdownButtonFormField<String>(
          key: ValueKey(('activity', _p.activity)),
          initialValue: activities.containsKey(_p.activity)
              ? _p.activity
              : null,
          isExpanded: true,
          decoration: InputDecoration(labelText: l.activity),
          items: [
            for (final e in activities.entries)
              DropdownMenuItem(value: e.key, child: Text(e.value)),
          ],
          onChanged: (v) => _save(activity: v),
        ),
      ],
    );
  }
}
