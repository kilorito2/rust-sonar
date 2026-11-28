import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:intl/intl.dart' as intl;

import 'app_localizations_en.dart';
import 'app_localizations_es.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of L
/// returned by `L.of(context)`.
///
/// Applications need to include `L.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'l10n/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: L.localizationsDelegates,
///   supportedLocales: L.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the L.supportedLocales
/// property.
abstract class L {
  L(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static L of(BuildContext context) {
    return Localizations.of<L>(context, L)!;
  }

  static const LocalizationsDelegate<L> delegate = _LDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegate, GlobalCupertinoLocalizations.delegate,
  /// and GlobalWidgetsLocalizations.delegate.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[
    Locale('en'),
    Locale('es'),
  ];

  /// No description provided for @navMixer.
  ///
  /// In es, this message translates to:
  /// **'Mezclador'**
  String get navMixer;

  /// No description provided for @navMic.
  ///
  /// In es, this message translates to:
  /// **'Mic'**
  String get navMic;

  /// No description provided for @navEq.
  ///
  /// In es, this message translates to:
  /// **'EQ'**
  String get navEq;

  /// No description provided for @navStreamer.
  ///
  /// In es, this message translates to:
  /// **'Streamer'**
  String get navStreamer;

  /// No description provided for @navApps.
  ///
  /// In es, this message translates to:
  /// **'Apps'**
  String get navApps;

  /// No description provided for @channelGame.
  ///
  /// In es, this message translates to:
  /// **'Juego'**
  String get channelGame;

  /// No description provided for @channelChat.
  ///
  /// In es, this message translates to:
  /// **'Chat'**
  String get channelChat;

  /// No description provided for @channelMedia.
  ///
  /// In es, this message translates to:
  /// **'Media'**
  String get channelMedia;

  /// No description provided for @channelAux.
  ///
  /// In es, this message translates to:
  /// **'Aux'**
  String get channelAux;

  /// No description provided for @channelMic.
  ///
  /// In es, this message translates to:
  /// **'Micrófono'**
  String get channelMic;

  /// No description provided for @master.
  ///
  /// In es, this message translates to:
  /// **'Master'**
  String get master;

  /// No description provided for @pcPaused.
  ///
  /// In es, this message translates to:
  /// **'Rust Sonar está en pausa: SteelSeries GG está usando los dispositivos.'**
  String get pcPaused;

  /// No description provided for @statusConnecting.
  ///
  /// In es, this message translates to:
  /// **'Conectando con la PC…'**
  String get statusConnecting;

  /// No description provided for @statusReconnecting.
  ///
  /// In es, this message translates to:
  /// **'Sin conexión con la PC. Reintentando…'**
  String get statusReconnecting;

  /// No description provided for @statusSearching.
  ///
  /// In es, this message translates to:
  /// **'La PC no responde en su IP de siempre: buscándola en la red…'**
  String get statusSearching;

  /// No description provided for @statusUnauthorized.
  ///
  /// In es, this message translates to:
  /// **'La PC ya no acepta este celular (se regeneró el token). Volvé a emparejar.'**
  String get statusUnauthorized;

  /// No description provided for @statusStopped.
  ///
  /// In es, this message translates to:
  /// **'Desconectado.'**
  String get statusStopped;

  /// No description provided for @reconnect.
  ///
  /// In es, this message translates to:
  /// **'Reconectar'**
  String get reconnect;

  /// No description provided for @repair.
  ///
  /// In es, this message translates to:
  /// **'Emparejar'**
  String get repair;

  /// No description provided for @mute.
  ///
  /// In es, this message translates to:
  /// **'Silenciar'**
  String get mute;

  /// No description provided for @unmute.
  ///
  /// In es, this message translates to:
  /// **'Activar sonido'**
  String get unmute;

  /// No description provided for @actionFailed.
  ///
  /// In es, this message translates to:
  /// **'No se pudo aplicar el cambio. ¿Sigue conectada la PC?'**
  String get actionFailed;

  /// No description provided for @chatmix.
  ///
  /// In es, this message translates to:
  /// **'ChatMix'**
  String get chatmix;

  /// No description provided for @chatmixBalanced.
  ///
  /// In es, this message translates to:
  /// **'Equilibrado'**
  String get chatmixBalanced;

  /// No description provided for @micDisabled.
  ///
  /// In es, this message translates to:
  /// **'El micrófono está apagado en Rust Sonar (actívalo en la PC).'**
  String get micDisabled;

  /// No description provided for @micMuted.
  ///
  /// In es, this message translates to:
  /// **'Micro silenciado'**
  String get micMuted;

  /// No description provided for @micLive.
  ///
  /// In es, this message translates to:
  /// **'Micro abierto'**
  String get micLive;

  /// No description provided for @micTapToMute.
  ///
  /// In es, this message translates to:
  /// **'Tocá el botón para silenciar o activar'**
  String get micTapToMute;

  /// No description provided for @micLevel.
  ///
  /// In es, this message translates to:
  /// **'Nivel del micro'**
  String get micLevel;

  /// No description provided for @noiseSuppression.
  ///
  /// In es, this message translates to:
  /// **'Supresión de ruido (IA)'**
  String get noiseSuppression;

  /// No description provided for @noiseSuppressionHint.
  ///
  /// In es, this message translates to:
  /// **'Quita teclado, ventilador y ruido de fondo'**
  String get noiseSuppressionHint;

  /// No description provided for @eqHint.
  ///
  /// In es, this message translates to:
  /// **'Elegí un preset por canal. Los tuyos (guardados en la PC) aparecen al final.'**
  String get eqHint;

  /// No description provided for @presetModified.
  ///
  /// In es, this message translates to:
  /// **'«{name}» con cambios'**
  String presetModified(String name);

  /// No description provided for @personal.
  ///
  /// In es, this message translates to:
  /// **'Personal'**
  String get personal;

  /// No description provided for @stream.
  ///
  /// In es, this message translates to:
  /// **'Stream'**
  String get stream;

  /// No description provided for @streamerEnabled.
  ///
  /// In es, this message translates to:
  /// **'Modo streamer'**
  String get streamerEnabled;

  /// No description provided for @streamerHint.
  ///
  /// In es, this message translates to:
  /// **'Una segunda mezcla para tu público, con su propio volumen por canal'**
  String get streamerHint;

  /// No description provided for @streamerUnavailable.
  ///
  /// In es, this message translates to:
  /// **'Elegí la salida de retransmisión en la PC para usarlo'**
  String get streamerUnavailable;

  /// No description provided for @streamMix.
  ///
  /// In es, this message translates to:
  /// **'Mezcla de retransmisión'**
  String get streamMix;

  /// No description provided for @micToStream.
  ///
  /// In es, this message translates to:
  /// **'Micrófono'**
  String get micToStream;

  /// No description provided for @appsEmpty.
  ///
  /// In es, this message translates to:
  /// **'Ninguna app está sonando en la PC ahora mismo.'**
  String get appsEmpty;

  /// No description provided for @appError.
  ///
  /// In es, this message translates to:
  /// **'Windows no dejó capturar o enrutar esta app'**
  String get appError;

  /// No description provided for @errNotRustSonar.
  ///
  /// In es, this message translates to:
  /// **'Ese QR no es de Rust Sonar.'**
  String get errNotRustSonar;

  /// No description provided for @errVersion.
  ///
  /// In es, this message translates to:
  /// **'Ese QR es de una versión más nueva de Rust Sonar: actualizá la app.'**
  String get errVersion;

  /// No description provided for @errHost.
  ///
  /// In es, this message translates to:
  /// **'La dirección no es válida.'**
  String get errHost;

  /// No description provided for @errPort.
  ///
  /// In es, this message translates to:
  /// **'El puerto tiene que ser un número entre 1 y 65535.'**
  String get errPort;

  /// No description provided for @errToken.
  ///
  /// In es, this message translates to:
  /// **'El token no es válido (copialo de Ajustes → Control remoto).'**
  String get errToken;

  /// No description provided for @pairTitle.
  ///
  /// In es, this message translates to:
  /// **'Emparejar con la PC'**
  String get pairTitle;

  /// No description provided for @pairSubtitle.
  ///
  /// In es, this message translates to:
  /// **'En la PC: Rust Sonar → Ajustes → Control remoto → «Permitir control desde el celular» y «Mostrar QR». El celular tiene que estar en la misma WiFi.'**
  String get pairSubtitle;

  /// No description provided for @scanQr.
  ///
  /// In es, this message translates to:
  /// **'Escanear QR'**
  String get scanQr;

  /// No description provided for @manualEntry.
  ///
  /// In es, this message translates to:
  /// **'Ingresar a mano'**
  String get manualEntry;

  /// No description provided for @savedPcs.
  ///
  /// In es, this message translates to:
  /// **'PCs guardadas'**
  String get savedPcs;

  /// No description provided for @foundOnNetwork.
  ///
  /// In es, this message translates to:
  /// **'En esta red'**
  String get foundOnNetwork;

  /// No description provided for @searching.
  ///
  /// In es, this message translates to:
  /// **'Buscando PCs con Rust Sonar…'**
  String get searching;

  /// No description provided for @noneFound.
  ///
  /// In es, this message translates to:
  /// **'No encontré ninguna. Usá el QR o la IP que muestra Ajustes.'**
  String get noneFound;

  /// No description provided for @needsToken.
  ///
  /// In es, this message translates to:
  /// **'falta el token'**
  String get needsToken;

  /// No description provided for @host.
  ///
  /// In es, this message translates to:
  /// **'IP de la PC'**
  String get host;

  /// No description provided for @port.
  ///
  /// In es, this message translates to:
  /// **'Puerto'**
  String get port;

  /// No description provided for @token.
  ///
  /// In es, this message translates to:
  /// **'Token'**
  String get token;

  /// No description provided for @tokenHelp.
  ///
  /// In es, this message translates to:
  /// **'Es la clave que va en el QR'**
  String get tokenHelp;

  /// No description provided for @connect.
  ///
  /// In es, this message translates to:
  /// **'Conectar'**
  String get connect;

  /// No description provided for @scanTitle.
  ///
  /// In es, this message translates to:
  /// **'Escanear QR'**
  String get scanTitle;

  /// No description provided for @scanHint.
  ///
  /// In es, this message translates to:
  /// **'Apuntá al QR de Ajustes → Control remoto'**
  String get scanHint;

  /// No description provided for @cameraError.
  ///
  /// In es, this message translates to:
  /// **'No se puede usar la cámara. Revisá el permiso o ingresá los datos a mano.'**
  String get cameraError;

  /// No description provided for @settingsTitle.
  ///
  /// In es, this message translates to:
  /// **'Ajustes'**
  String get settingsTitle;

  /// No description provided for @connectedTo.
  ///
  /// In es, this message translates to:
  /// **'Conectado a {address}'**
  String connectedTo(String address);

  /// No description provided for @changePc.
  ///
  /// In es, this message translates to:
  /// **'Cambiar de PC'**
  String get changePc;

  /// No description provided for @forget.
  ///
  /// In es, this message translates to:
  /// **'Olvidar esta PC'**
  String get forget;

  /// No description provided for @forgetConfirm.
  ///
  /// In es, this message translates to:
  /// **'Se borra «{name}» y su token de este celular.'**
  String forgetConfirm(String name);

  /// No description provided for @cancel.
  ///
  /// In es, this message translates to:
  /// **'Cancelar'**
  String get cancel;

  /// No description provided for @language.
  ///
  /// In es, this message translates to:
  /// **'Idioma'**
  String get language;

  /// No description provided for @languageSystem.
  ///
  /// In es, this message translates to:
  /// **'El del sistema'**
  String get languageSystem;

  /// No description provided for @keepScreenOn.
  ///
  /// In es, this message translates to:
  /// **'Mantener la pantalla encendida'**
  String get keepScreenOn;

  /// No description provided for @keepScreenOnHint.
  ///
  /// In es, this message translates to:
  /// **'Útil con el celular apoyado junto al teclado'**
  String get keepScreenOnHint;

  /// No description provided for @haptics.
  ///
  /// In es, this message translates to:
  /// **'Vibrar al silenciar'**
  String get haptics;

  /// No description provided for @hapticsHint.
  ///
  /// In es, this message translates to:
  /// **'Una vibración corta al tocar un mute'**
  String get hapticsHint;

  /// No description provided for @securityNote.
  ///
  /// In es, this message translates to:
  /// **'La conexión va sin cifrar dentro de tu WiFi: usala solo en redes de confianza. Desde el celular no se puede cerrar Rust Sonar ni tocar dispositivos.'**
  String get securityNote;
}

class _LDelegate extends LocalizationsDelegate<L> {
  const _LDelegate();

  @override
  Future<L> load(Locale locale) {
    return SynchronousFuture<L>(lookupL(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['en', 'es'].contains(locale.languageCode);

  @override
  bool shouldReload(_LDelegate old) => false;
}

L lookupL(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'en':
      return LEn();
    case 'es':
      return LEs();
  }

  throw FlutterError(
    'L.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
