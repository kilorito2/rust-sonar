import 'package:material_ui/material_ui.dart';

import '../../l10n/app_localizations.dart';
import '../theme.dart';
import 'fader.dart';

/// ChatMix: -1 todo juego … 0 equilibrado … 1 todo chat. Usa el mismo [Fader] horizontal (con su
/// throttle) mapeando -1…1 ↔ 0…1.
class ChatMixBar extends StatelessWidget {
  const ChatMixBar({super.key, required this.value, required this.enabled, required this.onSend, required this.onToggle});
  final double value;
  final bool enabled;
  final void Function(double value) onSend;
  final void Function(bool enabled) onToggle;

  @override
  Widget build(BuildContext context) {
    final l = L.of(context);
    final game = SonarColors.channel('game'), chat = SonarColors.channel('chat');
    final pct = (value.abs() * 100).round();
    final readout = value.abs() < 0.02 ? l.chatmixBalanced : (value < 0 ? '${l.channelGame} $pct%' : '${l.channelChat} $pct%');
    return Card(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 8, 8, 8),
        child: Row(children: [
          Icon(channelIcon('game'), color: game, size: 20),
          const SizedBox(width: 8),
          Expanded(
            child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
              Row(children: [
                Text(l.chatmix, style: const TextStyle(fontWeight: FontWeight.w600)),
                const Spacer(),
                Text(readout, style: const TextStyle(color: SonarColors.text2, fontSize: 12)),
              ]),
              SizedBox(
                height: 40,
                child: Fader(
                  value: (value + 1) / 2,
                  color: value < 0 ? game : chat,
                  vertical: false,
                  dimmed: !enabled,
                  onSend: (f) => onSend((f * 2 - 1).clamp(-1.0, 1.0)),
                ),
              ),
            ]),
          ),
          const SizedBox(width: 8),
          Icon(channelIcon('chat'), color: chat, size: 20),
          Switch(value: enabled, onChanged: onToggle),
        ]),
      ),
    );
  }
}
