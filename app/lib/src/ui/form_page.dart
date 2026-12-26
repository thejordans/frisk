import 'package:material_ui/material_ui.dart';

import 'widgets.dart';

/// Opens a page to fill in: inside the frame, or over a window it is asked from, which is
/// still there afterwards.
Future<T?> openForm<T>(BuildContext context, WidgetBuilder builder) {
  final inside = Frame.instance.navigator.currentState;
  if (inside != null && Navigator.of(context) == inside) {
    return pushPage<T>(context, builder);
  }
  return pushFull<T>(context, (context) => Scaffold(body: builder(context)));
}

/// A long form: a page of its own, with "Spara" at the bottom however far down one is.
/// Leaving it with changes asks first, by the menu too.
class FormPage extends StatefulWidget {
  const FormPage({
    super.key,
    required this.part,
    this.food,
    this.training,
    required this.back,
    required this.title,
    this.sub,
    required this.state,
    required this.onSave,
    required this.children,
    this.maxWidth = 640,
  });
  final Part part;
  final Food? food;
  final Training? training;
  final String back, title;
  final Widget? sub;

  /// What is filled in, as text: another than at first means there are changes.
  final String Function() state;

  /// None while it is being saved, or when it can't be.
  final VoidCallback? onSave;
  final List<Widget> children;
  final double maxWidth;

  @override
  State<FormPage> createState() => _FormPageState();
}

class _FormPageState extends State<FormPage> {
  late final String _before = widget.state();

  @override
  void initState() {
    super.initState();
    _before;
    Frame.instance.guard = _mayLeave;
  }

  @override
  void dispose() {
    if (Frame.instance.guard == _mayLeave) Frame.instance.guard = null;
    super.dispose();
  }

  Future<bool> _mayLeave() async {
    final l = context.l10n;
    return widget.state() == _before ||
        await confirm(context, l.discard, yes: l.discardYes);
  }

  Future<void> _leave() async {
    final navigator = Navigator.of(context);
    if (await _mayLeave()) navigator.pop();
  }

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: false,
    onPopInvokedWithResult: (done, _) {
      if (!done) _leave();
    },
    child: AppPage(
      part: widget.part,
      food: widget.food,
      training: widget.training,
      back: widget.back,
      onBack: _leave,
      title: widget.title,
      sub: widget.sub,
      maxWidth: widget.maxWidth,
      bottom: FilledButton(
        key: const ValueKey('save'),
        onPressed: widget.onSave,
        child: Text(context.l10n.save),
      ),
      // all of it is there however far it is scrolled: a field not built has no state
      head: widget.children,
    ),
  );
}

/// The name of a part of a form.
class FormHead extends StatelessWidget {
  const FormHead(this.text, {super.key});
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 28, bottom: 12),
    child: Semantics(
      header: true,
      child: Text(text, style: context.text.titleLarge!.copyWith(fontSize: 22)),
    ),
  );
}
