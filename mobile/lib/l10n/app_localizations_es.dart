// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for Spanish Castilian (`es`).
class LEs extends L {
  LEs([String locale = 'es']) : super(locale);

  @override
  String get navMixer => 'Mezclador';

  @override
  String get navMic => 'Mic';

  @override
  String get navEq => 'EQ';

  @override
  String get navStreamer => 'Streamer';

  @override
  String get navApps => 'Apps';

  @override
  String get channelGame => 'Juego';

  @override
  String get channelChat => 'Chat';

  @override
  String get channelMedia => 'Media';

  @override
  String get channelAux => 'Aux';

  @override
  String get channelMic => 'Micrófono';

  @override
  String get master => 'Master';

  @override
  String get pcPaused =>
      'Rust Sonar está en pausa: SteelSeries GG está usando los dispositivos.';

  @override
  String get statusConnecting => 'Conectando con la PC…';

  @override
  String get statusReconnecting => 'Sin conexión con la PC. Reintentando…';

  @override
  String get statusSearching =>
      'La PC no responde en su IP de siempre: buscándola en la red…';

  @override
  String get statusUnauthorized =>
      'La PC ya no acepta este celular (se regeneró el token). Volvé a emparejar.';

  @override
  String get statusStopped => 'Desconectado.';

  @override
  String get reconnect => 'Reconectar';

  @override
  String get repair => 'Emparejar';

  @override
  String get mute => 'Silenciar';

  @override
  String get unmute => 'Activar sonido';

  @override
  String get actionFailed =>
      'No se pudo aplicar el cambio. ¿Sigue conectada la PC?';

  @override
  String get chatmix => 'ChatMix';

  @override
  String get chatmixBalanced => 'Equilibrado';

  @override
  String get micDisabled =>
      'El micrófono está apagado en Rust Sonar (actívalo en la PC).';

  @override
  String get micMuted => 'Micro silenciado';

  @override
  String get micLive => 'Micro abierto';

  @override
  String get micTapToMute => 'Tocá el botón para silenciar o activar';

  @override
  String get micLevel => 'Nivel del micro';

  @override
  String get noiseSuppression => 'Supresión de ruido (IA)';

  @override
  String get noiseSuppressionHint =>
      'Quita teclado, ventilador y ruido de fondo';

  @override
  String get eqHint =>
      'Elegí un preset por canal. Los tuyos (guardados en la PC) aparecen al final.';

  @override
  String presetModified(String name) {
    return '«$name» con cambios';
  }

  @override
  String get personal => 'Personal';

  @override
  String get stream => 'Stream';

  @override
  String get streamerEnabled => 'Modo streamer';

  @override
  String get streamerHint =>
      'Una segunda mezcla para tu público, con su propio volumen por canal';

  @override
  String get streamerUnavailable =>
      'Elegí la salida de retransmisión en la PC para usarlo';

  @override
  String get streamMix => 'Mezcla de retransmisión';

  @override
  String get micToStream => 'Micrófono';

  @override
  String get appsEmpty => 'Ninguna app está sonando en la PC ahora mismo.';

  @override
  String get appError => 'Windows no dejó capturar o enrutar esta app';

  @override
  String get errNotRustSonar => 'Ese QR no es de Rust Sonar.';

  @override
  String get errVersion =>
      'Ese QR es de una versión más nueva de Rust Sonar: actualizá la app.';

  @override
  String get errHost => 'La dirección no es válida.';

  @override
  String get errPort => 'El puerto tiene que ser un número entre 1 y 65535.';

  @override
  String get errToken =>
      'El token no es válido (copialo de Ajustes → Control remoto).';

  @override
  String get pairTitle => 'Emparejar con la PC';

  @override
  String get pairSubtitle =>
      'En la PC: Rust Sonar → Ajustes → Control remoto → «Permitir control desde el celular» y «Mostrar QR». El celular tiene que estar en la misma WiFi.';

  @override
  String get scanQr => 'Escanear QR';

  @override
  String get manualEntry => 'Ingresar a mano';

  @override
  String get savedPcs => 'PCs guardadas';

  @override
  String get foundOnNetwork => 'En esta red';

  @override
  String get searching => 'Buscando PCs con Rust Sonar…';

  @override
  String get noneFound =>
      'No encontré ninguna. Usá el QR o la IP que muestra Ajustes.';

  @override
  String get needsToken => 'falta el token';

  @override
  String get host => 'IP de la PC';

  @override
  String get port => 'Puerto';

  @override
  String get token => 'Token';

  @override
  String get tokenHelp => 'Es la clave que va en el QR';

  @override
  String get connect => 'Conectar';

  @override
  String get scanTitle => 'Escanear QR';

  @override
  String get scanHint => 'Apuntá al QR de Ajustes → Control remoto';

  @override
  String get cameraError =>
      'No se puede usar la cámara. Revisá el permiso o ingresá los datos a mano.';

  @override
  String get settingsTitle => 'Ajustes';

  @override
  String connectedTo(String address) {
    return 'Conectado a $address';
  }

  @override
  String get changePc => 'Cambiar de PC';

  @override
  String get forget => 'Olvidar esta PC';

  @override
  String forgetConfirm(String name) {
    return 'Se borra «$name» y su token de este celular.';
  }

  @override
  String get cancel => 'Cancelar';

  @override
  String get language => 'Idioma';

  @override
  String get languageSystem => 'El del sistema';

  @override
  String get keepScreenOn => 'Mantener la pantalla encendida';

  @override
  String get keepScreenOnHint => 'Útil con el celular apoyado junto al teclado';

  @override
  String get haptics => 'Vibrar al silenciar';

  @override
  String get hapticsHint => 'Una vibración corta al tocar un mute';

  @override
  String get securityNote =>
      'La conexión va sin cifrar dentro de tu WiFi: usala solo en redes de confianza. Desde el celular no se puede cerrar Rust Sonar ni tocar dispositivos.';
}
